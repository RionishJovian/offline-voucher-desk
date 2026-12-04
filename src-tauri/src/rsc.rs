use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSummary {
    pub id: String,
    pub name: String,
    pub plan_name: Option<String>,
    pub voucher_count: i64,
    pub created_at: String,
}

pub fn list_batches(path: &Path) -> rusqlite::Result<Vec<BatchSummary>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare(
        "SELECT b.id, b.name, p.name, b.voucher_count, b.created_at
         FROM voucher_batches b LEFT JOIN voucher_plans p ON p.id = b.plan_id
         ORDER BY b.created_at DESC LIMIT 500",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(BatchSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            plan_name: row.get(2)?,
            voucher_count: row.get(3)?,
            created_at: row.get(4)?,
        })
    })?;
    rows.collect()
}

/// User-supplied text lands inside RouterOS double-quoted strings, so neutralise
/// control characters and the characters RouterOS expands inside quotes.
fn ros_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars().filter(|c| !c.is_control()) {
        if matches!(c, '\\' | '"' | '$' | '?') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn comment_text(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

type PlanRow = (
    String,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

pub struct BatchData {
    pub name: String,
    pub plan_name: Option<String>,
    pub days: Option<i64>,
    pub quota_bytes: Option<i64>,
    pub devices: Option<i64>,
    pub codes: Vec<String>,
}

pub fn load_batch(path: &Path, batch_id: &str) -> Result<BatchData, String> {
    let connection = Connection::open(path).map_err(|e| e.to_string())?;
    let (name, plan_name, days, down, up, devices): PlanRow = connection
        .query_row(
            "SELECT b.name, p.name, p.duration_days, p.download_limit_bytes, p.upload_limit_bytes, p.device_limit
             FROM voucher_batches b LEFT JOIN voucher_plans p ON p.id = b.plan_id WHERE b.id = ?1",
            params![batch_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .map_err(|_| "Batch not found.".to_string())?;
    let mut statement = connection
        .prepare("SELECT code FROM vouchers WHERE batch_id = ?1 ORDER BY code")
        .map_err(|e| e.to_string())?;
    let codes = statement
        .query_map(params![batch_id], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    if codes.is_empty() {
        return Err("This batch has no vouchers.".into());
    }
    if let Some(bad) = codes
        .iter()
        .find(|c| c.is_empty() || !c.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return Err(format!("Voucher code {bad:?} is not safe to export."));
    }
    // Combined quota: direction and post-quota throttling are not enforced (see spike plan).
    let quota_bytes = if down.is_some() || up.is_some() {
        Some(down.unwrap_or(0) + up.unwrap_or(0))
    } else {
        None
    };
    Ok(BatchData {
        name,
        plan_name,
        days,
        quota_bytes,
        devices,
        codes,
    })
}

/// Builds a RouterOS script that adds one HotSpot user per voucher (code = username = password).
pub fn export_rsc(path: &Path, batch_id: &str) -> Result<String, String> {
    let batch = load_batch(path, batch_id)?;
    let profile = ros_string(batch.plan_name.as_deref().unwrap_or("default"));
    let mut user_opts = format!(" profile=\"{profile}\"");
    if let Some(days) = batch.days {
        user_opts.push_str(&format!(" limit-uptime={days}d"));
    }
    if let Some(quota) = batch.quota_bytes {
        user_opts.push_str(&format!(" limit-bytes-total={quota}"));
    }
    user_opts.push_str(&format!(" comment=\"{}\"", ros_string(&batch.name)));

    let mut script = format!(
        "# Offline Voucher Desk - batch: {}\n# Plan: {} | Vouchers: {} | Generated: {}\n\
         # Each code is both username and password. Run only after HotSpot is configured.\n\
         # limit-uptime is cumulative connected time, NOT expiry after first login.\n\
         # limit-bytes-total = download + upload quota; direction/throttling is not enforced here.\n",
        comment_text(&batch.name),
        comment_text(batch.plan_name.as_deref().unwrap_or("none (profile \"default\")")),
        batch.codes.len(),
        Utc::now().format("%Y-%m-%d %H:%M UTC"),
    );
    if let (Some(_), Some(devices)) = (&batch.plan_name, batch.devices) {
        script.push_str(&format!(
            ":if ([:len [/ip hotspot user profile find where name=\"{profile}\"]] = 0) do={{ /ip hotspot user profile add name=\"{profile}\" shared-users={devices} }}\n"
        ));
    }
    for code in &batch.codes {
        script.push_str(&format!(
            "/ip hotspot user add name=\"{code}\" password=\"{code}\"{user_opts}\n"
        ));
    }
    Ok(script)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::{create_plan, CreatePlanInput};

    fn setup(plan_name: &str) -> (std::path::PathBuf, String) {
        let path = std::env::temp_dir().join(format!("ovd-rsc-{}.sqlite3", uuid::Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        let plan = create_plan(
            &path,
            CreatePlanInput {
                name: plan_name.into(),
                plan_type: "standard".into(),
                duration_days: Some(7),
                download_limit_bytes: Some(2_000_000_000),
                upload_limit_bytes: Some(2_000_000_000),
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        let batch = crate::vouchers::create_batch(&path, "Walk-in".into(), plan.id, 3).unwrap();
        (path, batch.batch_id)
    }

    #[test]
    fn exports_one_user_line_per_voucher_with_plan_limits() {
        let (path, batch) = setup("Standard 2GB");
        let script = export_rsc(&path, &batch).unwrap();
        let users: Vec<_> = script
            .lines()
            .filter(|l| l.starts_with("/ip hotspot user add "))
            .collect();
        assert_eq!(users.len(), 3);
        assert!(users[0].contains("limit-uptime=7d"));
        assert!(users[0].contains("limit-bytes-total=4000000000"));
        assert!(script.contains("shared-users=1"));
        assert_eq!(list_batches(&path).unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn hostile_names_cannot_break_out_of_quoted_strings() {
        let (path, batch) = setup("x\" ; /system reset-configuration ; \"\n/user remove admin $y");
        let script = export_rsc(&path, &batch).unwrap();
        for line in script.lines().filter(|l| !l.starts_with('#')) {
            // Drop escaped pairs, then the text outside quotes must hold no injected command.
            let mut unescaped = String::new();
            let mut chars = line.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else {
                    unescaped.push(c);
                }
            }
            assert_eq!(
                unescaped.matches('"').count() % 2,
                0,
                "unbalanced quotes: {line}"
            );
            for (i, part) in unescaped.split('"').enumerate() {
                if i % 2 == 0 {
                    assert!(
                        !part.contains("reset") && !part.contains("remove"),
                        "outside quotes: {line}"
                    );
                }
            }
        }
        assert!(script.contains("\\\""));
        assert!(script.contains("\\$y"));
        assert!(!script.lines().any(|l| l.starts_with("/user remove")));
        let _ = std::fs::remove_file(path);
    }
}
