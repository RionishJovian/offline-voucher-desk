use rusqlite::Connection;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const MAX_BACKUP_BYTES: usize = 512 * 1024 * 1024;
const REQUIRED_TABLES: &[&str] = &[
    "schema_migrations",
    "voucher_plans",
    "voucher_batches",
    "vouchers",
    "sales",
    "sale_items",
    "voucher_events",
];

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn checkpoint(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("The local database does not exist yet.".into());
    }
    let connection = Connection::open(path).map_err(|e| e.to_string())?;
    connection
        .pragma_update(None, "wal_checkpoint", "TRUNCATE")
        .or_else(|_| {
            connection
                .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map(|_| ())
        })
        .map_err(|e| format!("Could not checkpoint the database: {e}"))?;
    drop(connection);
    Ok(())
}

fn validate_database(path: &Path) -> Result<(), String> {
    let connection = Connection::open(path)
        .map_err(|e| format!("Backup is not a valid SQLite database: {e}"))?;
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if integrity != "ok" {
        return Err(format!("Database integrity check failed: {integrity}"));
    }
    for table in REQUIRED_TABLES {
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !exists {
            return Err(format!("Backup is missing required table: {table}"));
        }
    }
    let mut statement = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(|e| e.to_string())?;
    let mut rows = statement.query([]).map_err(|e| e.to_string())?;
    if rows.next().map_err(|e| e.to_string())?.is_some() {
        return Err("Backup contains broken foreign-key references.".into());
    }
    Ok(())
}

pub fn export_snapshot(path: &Path) -> Result<Vec<u8>, String> {
    checkpoint(path)?;
    let bytes = fs::read(path).map_err(|e| format!("Could not read the local database: {e}"))?;
    if bytes.len() > MAX_BACKUP_BYTES {
        return Err("Database is too large for this backup operation (512 MB maximum).".into());
    }
    validate_bytes(&bytes)?;
    Ok(bytes)
}

fn validate_bytes(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 100
        || bytes.len() > MAX_BACKUP_BYTES
        || !bytes.starts_with(b"SQLite format 3\0")
    {
        return Err("The selected backup does not contain a supported SQLite database.".into());
    }
    let path = std::env::temp_dir().join(format!("ovd-verify-{}.sqlite3", Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        validate_database(&path)
    })();
    let _ = fs::remove_file(&path);
    result
}

pub fn restore_snapshot(path: &Path, bytes: &[u8]) -> Result<(), String> {
    validate_bytes(bytes)?;
    if path.exists() {
        checkpoint(path)?;
    }
    let parent = path
        .parent()
        .ok_or_else(|| "Database directory is unavailable.".to_string())?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;

    let id = Uuid::new_v4();
    let temporary = parent.join(format!(".restore-{id}.sqlite3"));
    let previous = parent.join(format!(".previous-{id}.sqlite3"));

    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Could not stage the restored database: {error}"));
    }
    // Bring older backups up to the current schema before they replace the live DB.
    if let Err(error) = crate::db::initialize(&temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Could not upgrade the restored database: {error}"));
    }

    if path.exists() {
        if let Err(error) = fs::rename(path, &previous) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "Could not protect the current database before restore: {error}"
            ));
        }
    }

    if let Err(error) = fs::rename(&temporary, path) {
        if previous.exists() {
            let _ = fs::rename(&previous, path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Restore could not be activated; the previous database was preserved: {error}"
        ));
    }

    let _ = fs::remove_file(sidecar(path, "-wal"));
    let _ = fs::remove_file(sidecar(path, "-shm"));
    let _ = fs::remove_file(previous);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ovd-{label}-{stamp}.sqlite3"))
    }

    #[test]
    fn exports_and_restores_a_valid_database() {
        let source = temp_path("source");
        let destination = temp_path("destination");
        db::initialize(&source).unwrap();
        let snapshot = export_snapshot(&source).unwrap();
        restore_snapshot(&destination, &snapshot).unwrap();
        validate_database(&destination).unwrap();
        let _ = fs::remove_file(source);
        let _ = fs::remove_file(destination);
    }

    #[test]
    fn rejects_corrupt_or_unrelated_files_without_touching_live_database() {
        let live = temp_path("live");
        db::initialize(&live).unwrap();
        let original_len = fs::metadata(&live).unwrap().len();
        assert!(restore_snapshot(&live, b"not a database").is_err());
        assert_eq!(fs::metadata(&live).unwrap().len(), original_len);
        validate_database(&live).unwrap();
        let _ = fs::remove_file(live);
    }

    #[test]
    fn restored_pre_plan_id_backup_is_migrated() {
        let old = temp_path("old");
        let live = temp_path("live2");
        {
            let c = Connection::open(&old).unwrap();
            c.execute_batch(
                "CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
                 CREATE TABLE voucher_plans(id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, plan_type TEXT NOT NULL, duration_days INTEGER, download_limit_bytes INTEGER, upload_limit_bytes INTEGER, device_limit INTEGER NOT NULL, throttle_kbps INTEGER, created_at TEXT NOT NULL);
                 CREATE TABLE voucher_batches(id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at TEXT NOT NULL, voucher_count INTEGER NOT NULL);
                 CREATE TABLE vouchers(code TEXT PRIMARY KEY, batch_id TEXT NOT NULL REFERENCES voucher_batches(id), created_at TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'available');
                 CREATE TABLE sales(id TEXT PRIMARY KEY, sold_at TEXT NOT NULL, total_amount INTEGER NOT NULL, payment_method TEXT NOT NULL, note TEXT);
                 CREATE TABLE sale_items(id TEXT PRIMARY KEY, sale_id TEXT NOT NULL REFERENCES sales(id), voucher_code TEXT NOT NULL UNIQUE REFERENCES vouchers(code), unit_price INTEGER NOT NULL);
                 CREATE TABLE voucher_events(id TEXT PRIMARY KEY, voucher_code TEXT NOT NULL REFERENCES vouchers(code), previous_status TEXT, new_status TEXT NOT NULL, note TEXT, created_at TEXT NOT NULL);",
            )
            .unwrap();
        }
        let bytes = fs::read(&old).unwrap();
        restore_snapshot(&live, &bytes).unwrap();
        crate::vouchers::list_vouchers(&live, None, None, 10).unwrap();
        for p in [old, live] {
            let _ = fs::remove_file(p);
        }
    }
}
