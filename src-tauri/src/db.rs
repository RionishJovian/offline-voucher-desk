use rusqlite::{Connection, Result};
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn database_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("offline-voucher-desk.sqlite3"))
}

pub fn initialize(path: &Path) -> Result<()> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS voucher_batches (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            created_at TEXT NOT NULL,
            voucher_count INTEGER NOT NULL CHECK(voucher_count BETWEEN 1 AND 500)
        );
        CREATE TABLE IF NOT EXISTS vouchers (
            code TEXT PRIMARY KEY,
            batch_id TEXT NOT NULL REFERENCES voucher_batches(id) ON DELETE RESTRICT,
            created_at TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'available'
                CHECK(status IN ('available','sold','active','expired','disabled'))
        );
        CREATE INDEX IF NOT EXISTS idx_vouchers_created_at ON vouchers(created_at DESC);",
    )?;
    connection.execute(
        "INSERT OR IGNORE INTO schema_migrations(version, applied_at) VALUES(1, datetime('now'))",
        [],
    )?;
    Ok(())
}

pub fn list_recent_vouchers(path: &Path) -> Result<Vec<crate::vouchers::VoucherRow>> {
    let connection = Connection::open(path)?;
    let mut statement = connection.prepare(
        "SELECT v.code, b.name, v.created_at
         FROM vouchers v JOIN voucher_batches b ON b.id = v.batch_id
         ORDER BY v.created_at DESC LIMIT 30",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(crate::vouchers::VoucherRow {
            code: row.get(0)?,
            batch_name: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;
    rows.collect()
}
