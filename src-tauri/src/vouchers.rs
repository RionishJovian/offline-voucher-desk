use chrono::Utc;
use rand::{rngs::OsRng, Rng};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct VoucherRow {
    pub code: String,
    pub batch_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct BatchResult {
    pub batch_id: String,
    pub batch_name: String,
    pub count: usize,
    pub vouchers: Vec<VoucherRow>,
}

fn unique_code(transaction: &Transaction<'_>) -> rusqlite::Result<String> {
    for _ in 0..100 {
        let code = format!("{:06}", OsRng.gen_range(0..1_000_000_u32));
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
    let batch_id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    transaction.execute(
        "INSERT INTO voucher_batches(id, name, created_at, voucher_count) VALUES(?1, ?2, ?3, ?4)",
        params![batch_id, batch_name, created_at, quantity],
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
            created_at: created_at.clone(),
        });
    }
    transaction.commit()?;

    Ok(BatchResult {
        batch_id,
        batch_name,
        count: vouchers.len(),
        vouchers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn creates_unique_six_digit_codes_and_persists_batch() {
        let path = env::temp_dir().join(format!("ovd-{}.sqlite3", Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        let result = create_batch(&path, "Unit test".into(), 100).unwrap();
        assert_eq!(result.count, 100);
        assert!(result
            .vouchers
            .iter()
            .all(|v| v.code.len() == 6 && v.code.chars().all(|c| c.is_ascii_digit())));
        let unique: std::collections::HashSet<_> =
            result.vouchers.iter().map(|v| &v.code).collect();
        assert_eq!(unique.len(), 100);
        let rows = crate::db::list_recent_vouchers(&path).unwrap();
        assert_eq!(rows.len(), 30);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_invalid_batch_input() {
        let path = env::temp_dir().join(format!("ovd-{}.sqlite3", Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        assert!(create_batch(&path, " ".into(), 1).is_err());
        assert!(create_batch(&path, "Test".into(), 0).is_err());
        assert!(create_batch(&path, "Test".into(), 501).is_err());
        let _ = std::fs::remove_file(path);
    }
}
