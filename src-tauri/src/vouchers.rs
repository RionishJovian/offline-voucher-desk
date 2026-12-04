use chrono::Utc;
use rand::{rngs::OsRng, Rng};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoucherRow {
    pub code: String,
    pub batch_name: String,
    pub plan_name: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    pub batch_id: String,
    pub batch_name: String,
    pub plan_id: String,
    pub count: usize,
    pub vouchers: Vec<VoucherRow>,
}

// No 0/O/1/I/L so printed slips are unambiguous: 31^6 (~887M) codes, not 1M.
const CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

fn unique_code(transaction: &Transaction<'_>) -> rusqlite::Result<String> {
    for _ in 0..100 {
        let code: String = (0..6)
            .map(|_| CODE_ALPHABET[OsRng.gen_range(0..CODE_ALPHABET.len())] as char)
            .collect();
        let exists: Option<String> = transaction
            .query_row(
                "SELECT code FROM vouchers WHERE code = ?1",
                [&code],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Ok(code);
        }
    }
    Err(rusqlite::Error::QueryReturnedNoRows)
}

pub fn create_batch(
    path: &Path,
    batch_name: String,
    plan_id: String,
    quantity: u16,
) -> rusqlite::Result<BatchResult> {
    let batch_name = batch_name.trim().to_owned();
    if batch_name.is_empty() || batch_name.chars().count() > 80 || !(1..=500).contains(&quantity) {
        return Err(rusqlite::Error::InvalidParameterName(
            "invalid batch name or quantity".into(),
        ));
    }
    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let transaction = connection.transaction()?;
    let plan_exists: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM voucher_plans WHERE id = ?1)",
        [&plan_id],
        |row| row.get(0),
    )?;
    if !plan_exists {
        return Err(rusqlite::Error::InvalidParameterName(
            "select an existing voucher plan".into(),
        ));
    }

    let batch_id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    transaction.execute(
        "INSERT INTO voucher_batches(id, name, created_at, voucher_count, plan_id) VALUES(?1, ?2, ?3, ?4, ?5)",
        params![batch_id, batch_name, created_at, quantity, plan_id],
    )?;

    let mut vouchers = Vec::with_capacity(quantity as usize);
    for _ in 0..quantity {
        let code = unique_code(&transaction)?;
        transaction.execute(
            "INSERT INTO vouchers(code, batch_id, created_at) VALUES(?1, ?2, ?3)",
            params![code, batch_id, created_at],
        )?;
        vouchers.push(VoucherRow {
            code,
            batch_name: batch_name.clone(),
            plan_name: None,
            status: "available".into(),
            created_at: created_at.clone(),
        });
    }
    transaction.commit()?;
    Ok(BatchResult {
        batch_id,
        batch_name,
        plan_id,
        count: vouchers.len(),
        vouchers,
    })
}

pub fn list_vouchers(
    path: &Path,
    status: Option<String>,
    search: Option<String>,
    limit: u32,
) -> rusqlite::Result<Vec<VoucherRow>> {
    let connection = Connection::open(path)?;
    let status = status.filter(|value| value != "all");
    let search = search.map(|value| format!("%{}%", value.trim()));
    let mut statement = connection.prepare(
        "SELECT v.code, b.name, p.name, v.status, v.created_at
         FROM vouchers v
         JOIN voucher_batches b ON b.id = v.batch_id
         LEFT JOIN voucher_plans p ON p.id = b.plan_id
         WHERE (?1 IS NULL OR v.status = ?1)
           AND (?2 IS NULL OR v.code LIKE ?2 OR b.name LIKE ?2 OR p.name LIKE ?2)
         ORDER BY v.created_at DESC, v.code ASC LIMIT ?3",
    )?;
    let rows = statement.query_map(params![status, search, limit.clamp(1, 5000)], |row| {
        Ok(VoucherRow {
            code: row.get(0)?,
            batch_name: row.get(1)?,
            plan_name: row.get(2)?,
            status: row.get(3)?,
            created_at: row.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn set_status(
    path: &Path,
    code: String,
    new_status: String,
    note: Option<String>,
) -> rusqlite::Result<()> {
    if !matches!(
        new_status.as_str(),
        "available" | "sold" | "active" | "expired" | "disabled"
    ) {
        return Err(rusqlite::Error::InvalidParameterName(
            "invalid voucher status".into(),
        ));
    }
    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let transaction = connection.transaction()?;
    let previous: String = transaction.query_row(
        "SELECT status FROM vouchers WHERE code = ?1",
        [&code],
        |row| row.get(0),
    )?;
    if previous != new_status {
        transaction.execute(
            "UPDATE vouchers SET status = ?1 WHERE code = ?2",
            params![new_status, code],
        )?;
        transaction.execute(
            "INSERT INTO voucher_events(id, voucher_code, previous_status, new_status, note, created_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                code,
                previous,
                new_status,
                note,
                Utc::now().to_rfc3339()
            ],
        )?;
    }
    transaction.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::{create_plan, CreatePlanInput};
    use std::env;

    fn setup() -> (std::path::PathBuf, String) {
        let path = env::temp_dir().join(format!("ovd-{}.sqlite3", Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        let plan = create_plan(
            &path,
            CreatePlanInput {
                name: "Standard".into(),
                plan_type: "standard".into(),
                duration_days: Some(7),
                download_limit_bytes: Some(2_000_000_000),
                upload_limit_bytes: Some(2_000_000_000),
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        (path, plan.id)
    }

    #[test]
    fn creates_unique_six_char_codes_linked_to_plan() {
        let (path, plan_id) = setup();
        let result = create_batch(&path, "Unit test".into(), plan_id.clone(), 100).unwrap();
        assert_eq!(result.count, 100);
        assert!(result
            .vouchers
            .iter()
            .all(|v| v.code.len() == 6 && v.code.bytes().all(|c| CODE_ALPHABET.contains(&c))));
        let unique: std::collections::HashSet<_> =
            result.vouchers.iter().map(|v| &v.code).collect();
        assert_eq!(unique.len(), 100);
        let rows = list_vouchers(&path, Some("available".into()), None, 5000).unwrap();
        assert_eq!(rows.len(), 100);
        assert_eq!(rows[0].plan_name.as_deref(), Some("Standard"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn status_change_is_audited_and_filterable() {
        let (path, plan_id) = setup();
        let result = create_batch(&path, "Test".into(), plan_id, 1).unwrap();
        let code = result.vouchers[0].code.clone();
        set_status(
            &path,
            code.clone(),
            "sold".into(),
            Some("counter sale".into()),
        )
        .unwrap();
        let sold = list_vouchers(&path, Some("sold".into()), Some(code), 10).unwrap();
        assert_eq!(sold.len(), 1);
        assert_eq!(sold[0].status, "sold");
        let connection = Connection::open(&path).unwrap();
        let events: i64 = connection
            .query_row("SELECT COUNT(*) FROM voucher_events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(events, 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_invalid_batch_input_and_missing_plan() {
        let (path, plan_id) = setup();
        assert!(create_batch(&path, " ".into(), plan_id.clone(), 1).is_err());
        assert!(create_batch(&path, "Test".into(), plan_id.clone(), 0).is_err());
        assert!(create_batch(&path, "Test".into(), "missing".into(), 1).is_err());
        let _ = std::fs::remove_file(path);
    }
}
