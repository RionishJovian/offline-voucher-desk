use chrono::DateTime;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use uuid::Uuid;

const MAX_JSON_BYTES: usize = 5_000_000;
const MAX_BATCHES: usize = 5_000;
const MAX_VOUCHERS: usize = 100_000;
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Debug, Deserialize)]
struct LegacyBackup {
    #[serde(default)]
    batches: Vec<LegacyBatch>,
    #[serde(default)]
    layout: LegacyLayout,
}

#[derive(Debug, Deserialize, Serialize, Default)]
struct LegacyLayout {
    #[serde(default)]
    business: String,
    #[serde(default)]
    wifi: String,
    #[serde(default)]
    support: String,
    #[serde(default)]
    terms: String,
}

#[derive(Debug, Deserialize)]
struct LegacyBatch {
    id: String,
    created_at: String,
    plan: String,
    count: usize,
    duration: i64,
    data: i64,
    price: i64,
    #[serde(default)]
    business: String,
    #[serde(default)]
    wifi: String,
    #[serde(default)]
    support: String,
    #[serde(default)]
    terms: String,
    vouchers: Vec<LegacyVoucher>,
}

#[derive(Debug, Deserialize)]
struct LegacyVoucher {
    code: String,
    status: String,
    created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyImportPreview {
    pub batch_count: usize,
    pub voucher_count: usize,
    pub importable_batches: usize,
    pub already_imported_batches: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyImportSummary {
    pub imported_batches: usize,
    pub imported_vouchers: usize,
    pub skipped_batches: usize,
}

fn parse_backup(json: &str) -> Result<LegacyBackup, String> {
    if json.len() > MAX_JSON_BYTES {
        return Err("Legacy backup exceeds the 5 MB file limit.".into());
    }
    let backup: LegacyBackup =
        serde_json::from_str(json).map_err(|e| format!("Invalid legacy JSON: {e}"))?;
    validate_backup(&backup)?;
    Ok(backup)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_timestamp(value: &str) -> bool {
    DateTime::parse_from_rfc3339(value).is_ok()
}

fn validate_backup(backup: &LegacyBackup) -> Result<(), String> {
    if backup.batches.is_empty() {
        return Err("The selected JSON backup contains no voucher batches.".into());
    }
    if backup.batches.len() > MAX_BATCHES {
        return Err("Legacy backup contains too many batches (5,000 maximum).".into());
    }
    if backup.layout.business.chars().count() > 100
        || backup.layout.wifi.chars().count() > 100
        || backup.layout.support.chars().count() > 120
        || backup.layout.terms.chars().count() > 300
    {
        return Err("Legacy business or print-layout details exceed the supported lengths.".into());
    }

    let mut batch_ids = HashSet::new();
    let mut voucher_codes = HashSet::new();
    let mut total_vouchers = 0usize;
    for batch in &backup.batches {
        if !valid_id(&batch.id)
            || !batch_ids.insert(batch.id.as_str())
            || batch.plan.trim().is_empty()
            || batch.plan.chars().count() > 60
            || !(1..=200).contains(&batch.count)
            || batch.vouchers.len() != batch.count
            || ![0, 60, 1_440, 10_080, 43_200].contains(&batch.duration)
            || !(0..=1_000_000).contains(&batch.data)
            || !(0..=MAX_SAFE_INTEGER).contains(&batch.price)
            || !valid_timestamp(&batch.created_at)
            || batch.business.chars().count() > 100
            || batch.wifi.chars().count() > 100
            || batch.support.chars().count() > 120
            || batch.terms.chars().count() > 300
        {
            return Err(format!("Legacy batch {} has invalid metadata.", batch.id));
        }
        total_vouchers += batch.vouchers.len();
        if total_vouchers > MAX_VOUCHERS {
            return Err("Legacy backup contains too many vouchers (100,000 maximum).".into());
        }
        for voucher in &batch.vouchers {
            if voucher.code.len() != 6
                || !voucher.code.bytes().all(|b| b.is_ascii_digit())
                || !matches!(
                    voucher.status.as_str(),
                    "not-installed" | "unused" | "handed-out" | "used"
                )
                || !valid_timestamp(&voucher.created_at)
                || !voucher_codes.insert(voucher.code.as_str())
            {
                return Err(format!(
                    "Legacy voucher {} is invalid or duplicated.",
                    voucher.code
                ));
            }
        }
    }
    Ok(())
}

fn analyze(connection: &Connection, backup: &LegacyBackup) -> Result<LegacyImportPreview, String> {
    let mut importable_batches = 0usize;
    let mut already_imported_batches = 0usize;

    for batch in &backup.batches {
        let existing: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM voucher_batches WHERE id = ?1)",
                [&batch.id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;

        if existing {
            let mut statement = connection
                .prepare("SELECT code FROM vouchers WHERE batch_id = ?1")
                .map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([&batch.id], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let existing_codes: HashSet<String> = rows
                .collect::<rusqlite::Result<HashSet<_>>>()
                .map_err(|e| e.to_string())?;
            let incoming_codes: HashSet<String> = batch
                .vouchers
                .iter()
                .map(|voucher| voucher.code.clone())
                .collect();
            if existing_codes != incoming_codes {
                return Err(format!(
                    "Batch ID {} already exists with different voucher codes.",
                    batch.id
                ));
            }
            already_imported_batches += 1;
            continue;
        }

        for voucher in &batch.vouchers {
            let exists: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM vouchers WHERE code = ?1)",
                    [&voucher.code],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())?;
            if exists {
                return Err(format!(
                    "Voucher code {} already exists in another local batch.",
                    voucher.code
                ));
            }
        }
        importable_batches += 1;
    }

    Ok(LegacyImportPreview {
        batch_count: backup.batches.len(),
        voucher_count: backup.batches.iter().map(|batch| batch.count).sum(),
        importable_batches,
        already_imported_batches,
    })
}

pub fn preview(path: &Path, json: &str) -> Result<LegacyImportPreview, String> {
    let backup = parse_backup(json)?;
    let connection = Connection::open(path).map_err(|e| e.to_string())?;
    analyze(&connection, &backup)
}

fn plan_for_batch(transaction: &Transaction<'_>, batch: &LegacyBatch) -> Result<String, String> {
    let label: String = batch.plan.chars().take(50).collect();
    let name = format!("Legacy: {label}");
    let existing: Option<String> = transaction
        .query_row(
            "SELECT id FROM voucher_plans WHERE name = ?1",
            [&name],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(id) = existing {
        return Ok(id);
    }

    let id = Uuid::new_v4().to_string();
    transaction
        .execute(
            "INSERT INTO voucher_plans
             (id, name, plan_type, duration_days, download_limit_bytes, upload_limit_bytes,
              device_limit, throttle_kbps, created_at)
             VALUES (?1, ?2, 'standard', NULL, NULL, NULL, 1, NULL, ?3)",
            params![id, name, batch.created_at],
        )
        .map_err(|e| e.to_string())?;
    Ok(id)
}

fn mapped_status(source: &str) -> &'static str {
    match source {
        "not-installed" | "unused" => "available",
        "handed-out" => "sold",
        "used" => "disabled",
        _ => "disabled",
    }
}

pub fn import(path: &Path, json: &str) -> Result<LegacyImportSummary, String> {
    let backup = parse_backup(json)?;
    let mut connection = Connection::open(path).map_err(|e| e.to_string())?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| e.to_string())?;
    let transaction = connection.transaction().map_err(|e| e.to_string())?;
    let preview = analyze(&transaction, &backup)?;

    let mut imported_batches = 0usize;
    let mut imported_vouchers = 0usize;
    for batch in &backup.batches {
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM voucher_batches WHERE id = ?1)",
                [&batch.id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists {
            continue;
        }

        let plan_id = plan_for_batch(&transaction, batch)?;
        let batch_name = format!("{} · {}", batch.plan, &batch.id[..8]);
        transaction
            .execute(
                "INSERT INTO voucher_batches(id, name, created_at, voucher_count, plan_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![batch.id, batch_name, batch.created_at, batch.count, plan_id],
            )
            .map_err(|e| e.to_string())?;

        let metadata = serde_json::json!({
            "durationMinutes": batch.duration,
            "dataLimitMb": batch.data,
            "priceMmk": batch.price,
            "business": batch.business,
            "wifi": batch.wifi,
            "support": batch.support,
            "terms": batch.terms
        });
        transaction
            .execute(
                "INSERT INTO legacy_batch_metadata(batch_id, metadata_json) VALUES (?1, ?2)",
                params![
                    batch.id,
                    serde_json::to_string(&metadata).map_err(|e| e.to_string())?
                ],
            )
            .map_err(|e| e.to_string())?;

        for voucher in &batch.vouchers {
            let status = mapped_status(&voucher.status);
            transaction
                .execute(
                    "INSERT INTO vouchers(code, batch_id, created_at, status)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![voucher.code, batch.id, voucher.created_at, status],
                )
                .map_err(|e| e.to_string())?;
            transaction
                .execute(
                    "INSERT INTO voucher_events
                     (id, voucher_code, previous_status, new_status, note, created_at)
                     VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
                    params![
                        Uuid::new_v4().to_string(),
                        voucher.code,
                        status,
                        format!(
                            "Imported from legacy JSON; source status: {}. Router state not verified.",
                            voucher.status
                        ),
                        voucher.created_at
                    ],
                )
                .map_err(|e| e.to_string())?;
            imported_vouchers += 1;
        }
        imported_batches += 1;
    }

    let layout = serde_json::to_string(&backup.layout).map_err(|e| e.to_string())?;
    transaction
        .execute(
            "INSERT INTO app_settings(key, value) VALUES ('legacy_layout', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [&layout],
        )
        .map_err(|e| e.to_string())?;
    transaction.commit().map_err(|e| e.to_string())?;

    Ok(LegacyImportSummary {
        imported_batches,
        imported_vouchers,
        skipped_batches: preview.already_imported_batches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn path() -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ovd-legacy-{stamp}.sqlite3"))
    }

    fn fixture(batch_id: &str, codes: &[&str]) -> String {
        let vouchers: Vec<_> = codes
            .iter()
            .enumerate()
            .map(|(index, code)| {
                serde_json::json!({
                    "code": code,
                    "status": if index == 0 { "not-installed" } else { "used" },
                    "created_at": "2026-12-01T12:00:00.000Z"
                })
            })
            .collect();
        serde_json::json!({
            "batches": [{
                "id": batch_id,
                "created_at": "2026-12-01T12:00:00.000Z",
                "plan": "1 day",
                "count": codes.len(),
                "duration": 1440,
                "data": 1024,
                "price": 1500,
                "business": "Shop",
                "wifi": "Guest",
                "support": "09-123",
                "terms": "Valid from first login.",
                "vouchers": vouchers
            }],
            "layout": {
                "business": "Shop",
                "wifi": "Guest",
                "support": "09-123",
                "terms": "Thanks"
            }
        })
        .to_string()
    }

    #[test]
    fn imports_six_digit_codes_and_preserves_legacy_metadata() {
        let database = path();
        db::initialize(&database).unwrap();
        let json = fixture("legacy-batch-01", &["001234", "009876"]);
        let preview = preview(&database, &json).unwrap();
        assert_eq!(preview.importable_batches, 1);
        assert_eq!(preview.voucher_count, 2);

        let result = import(&database, &json).unwrap();
        assert_eq!(result.imported_batches, 1);
        assert_eq!(result.imported_vouchers, 2);

        let connection = Connection::open(&database).unwrap();
        let status: String = connection
            .query_row(
                "SELECT status FROM vouchers WHERE code='009876'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "disabled");
        let metadata: String = connection
            .query_row(
                "SELECT metadata_json FROM legacy_batch_metadata WHERE batch_id='legacy-batch-01'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(metadata.contains("1024"));
        let layout: String = connection
            .query_row(
                "SELECT value FROM app_settings WHERE key='legacy_layout'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(layout.contains("Shop"));
        let _ = fs::remove_file(database);
    }

    #[test]
    fn repeated_batch_import_is_idempotent() {
        let database = path();
        db::initialize(&database).unwrap();
        let json = fixture("legacy-batch-02", &["000111"]);
        import(&database, &json).unwrap();
        let second = import(&database, &json).unwrap();
        assert_eq!(second.imported_batches, 0);
        assert_eq!(second.skipped_batches, 1);
        let _ = fs::remove_file(database);
    }

    #[test]
    fn rejects_code_collisions_without_partial_import() {
        let database = path();
        db::initialize(&database).unwrap();
        let first = fixture("legacy-batch-03", &["000222"]);
        import(&database, &first).unwrap();
        let conflict = fixture("legacy-batch-04", &["000222"]);
        assert!(import(&database, &conflict).is_err());
        let connection = Connection::open(&database).unwrap();
        let batches: i64 = connection
            .query_row("SELECT COUNT(*) FROM voucher_batches", [], |row| row.get(0))
            .unwrap();
        assert_eq!(batches, 1);
        let _ = fs::remove_file(database);
    }
}
