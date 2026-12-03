use chrono::Utc;
use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoucherPlan {
    pub id: String,
    pub name: String,
    pub plan_type: String,
    pub duration_days: Option<i64>,
    pub download_limit_bytes: Option<i64>,
    pub upload_limit_bytes: Option<i64>,
    pub device_limit: i64,
    pub throttle_kbps: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlanInput {
    pub name: String,
    pub plan_type: String,
    pub duration_days: Option<i64>,
    pub download_limit_bytes: Option<i64>,
    pub upload_limit_bytes: Option<i64>,
    pub device_limit: i64,
    pub throttle_kbps: Option<i64>,
}

fn validate(input: &CreatePlanInput) -> std::result::Result<(), String> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err("Plan name must contain 1–60 characters.".into());
    }
    if !matches!(input.plan_type.as_str(), "standard" | "vip" | "staff") {
        return Err("Plan type must be standard, vip, or staff.".into());
    }
    if input.duration_days == Some(0)
        || input.download_limit_bytes == Some(0)
        || input.upload_limit_bytes == Some(0)
        || input.throttle_kbps == Some(0)
        || input.device_limit == 0
    {
        return Err("Plan limits must be positive values or left unset.".into());
    }
    match input.plan_type.as_str() {
        "standard" if input.device_limit != 1 => {
            return Err("Standard plans are limited to one device.".into());
        }
        "vip" | "staff" if input.device_limit < 2 => {
            return Err("VIP and Staff plans must allow multiple devices.".into());
        }
        _ => {}
    }
    if matches!(input.plan_type.as_str(), "vip" | "staff")
        && (input.download_limit_bytes.is_some() || input.upload_limit_bytes.is_some())
    {
        return Err("VIP and Staff plans are quota-free; leave byte limits unset.".into());
    }
    Ok(())
}

pub fn create_plan(path: &Path, input: CreatePlanInput) -> Result<VoucherPlan> {
    validate(&input)
        .map_err(|_| rusqlite::Error::InvalidParameterName("invalid voucher plan".into()))?;
    let id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    let name = input.name.trim().to_owned();
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute(
        "INSERT INTO voucher_plans
         (id, name, plan_type, duration_days, download_limit_bytes, upload_limit_bytes, device_limit, throttle_kbps, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            name,
            input.plan_type,
            input.duration_days,
            input.download_limit_bytes,
            input.upload_limit_bytes,
            input.device_limit,
            input.throttle_kbps,
            created_at
        ],
    )?;
    Ok(VoucherPlan {
        id,
        name,
        plan_type: input.plan_type,
        duration_days: input.duration_days,
        download_limit_bytes: input.download_limit_bytes,
        upload_limit_bytes: input.upload_limit_bytes,
        device_limit: input.device_limit,
        throttle_kbps: input.throttle_kbps,
        created_at,
    })
}

pub fn list_plans(path: &Path) -> Result<Vec<VoucherPlan>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare(
        "SELECT id, name, plan_type, duration_days, download_limit_bytes, upload_limit_bytes, device_limit, throttle_kbps, created_at
         FROM voucher_plans ORDER BY created_at DESC",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(VoucherPlan {
            id: row.get(0)?,
            name: row.get(1)?,
            plan_type: row.get(2)?,
            duration_days: row.get(3)?,
            download_limit_bytes: row.get(4)?,
            upload_limit_bytes: row.get(5)?,
            device_limit: row.get(6)?,
            throttle_kbps: row.get(7)?,
            created_at: row.get(8)?,
        })
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn db_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ovd-plan-{}.sqlite3", Uuid::new_v4()))
    }

    #[test]
    fn standard_plan_is_single_device_and_persists() {
        let path = db_path();
        crate::db::initialize(&path).unwrap();
        let created = create_plan(
            &path,
            CreatePlanInput {
                name: "Standard 2GB".into(),
                plan_type: "standard".into(),
                duration_days: Some(7),
                download_limit_bytes: Some(2_000_000_000),
                upload_limit_bytes: Some(2_000_000_000),
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        assert_eq!(created.device_limit, 1);
        assert_eq!(list_plans(&path).unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn vip_staff_must_be_multi_device_and_quota_free() {
        let input = CreatePlanInput {
            name: "VIP".into(),
            plan_type: "vip".into(),
            duration_days: None,
            download_limit_bytes: None,
            upload_limit_bytes: None,
            device_limit: 3,
            throttle_kbps: None,
        };
        assert!(validate(&input).is_ok());
        let invalid = CreatePlanInput {
            device_limit: 1,
            ..input
        };
        assert!(validate(&invalid).is_err());
    }
}
