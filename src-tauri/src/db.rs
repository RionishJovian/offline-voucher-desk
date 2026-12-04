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
        CREATE TABLE IF NOT EXISTS voucher_plans (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            plan_type TEXT NOT NULL CHECK(plan_type IN ('standard','vip','staff')),
            duration_days INTEGER CHECK(duration_days IS NULL OR duration_days > 0),
            download_limit_bytes INTEGER CHECK(download_limit_bytes IS NULL OR download_limit_bytes > 0),
            upload_limit_bytes INTEGER CHECK(upload_limit_bytes IS NULL OR upload_limit_bytes > 0),
            device_limit INTEGER NOT NULL CHECK(device_limit >= 1),
            throttle_kbps INTEGER CHECK(throttle_kbps IS NULL OR throttle_kbps > 0),
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_voucher_plans_type ON voucher_plans(plan_type);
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
        CREATE INDEX IF NOT EXISTS idx_vouchers_created_at ON vouchers(created_at DESC);
        CREATE INDEX IF NOT EXISTS idx_vouchers_status ON vouchers(status);
        CREATE TABLE IF NOT EXISTS sales (
            id TEXT PRIMARY KEY,
            sold_at TEXT NOT NULL,
            total_amount INTEGER NOT NULL CHECK(total_amount >= 0),
            payment_method TEXT NOT NULL CHECK(payment_method IN ('cash','mobile','other')),
            note TEXT
        );
        CREATE TABLE IF NOT EXISTS sale_items (
            id TEXT PRIMARY KEY,
            sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE RESTRICT,
            voucher_code TEXT NOT NULL UNIQUE REFERENCES vouchers(code) ON DELETE RESTRICT,
            unit_price INTEGER NOT NULL CHECK(unit_price >= 0)
        );
        CREATE INDEX IF NOT EXISTS idx_sales_sold_at ON sales(sold_at DESC);
        CREATE TABLE IF NOT EXISTS voucher_events (
            id TEXT PRIMARY KEY,
            voucher_code TEXT NOT NULL REFERENCES vouchers(code) ON DELETE RESTRICT,
            previous_status TEXT,
            new_status TEXT NOT NULL,
            note TEXT,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS legacy_batch_metadata (
            batch_id TEXT PRIMARY KEY REFERENCES voucher_batches(id) ON DELETE RESTRICT,
            metadata_json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );",
    )?;

    let has_plan_id: bool = {
        let mut statement = connection.prepare("PRAGMA table_info(voucher_batches)")?;
        let columns = statement.query_map([], |row| row.get::<_, String>(1))?;
        columns
            .collect::<Result<Vec<_>>>()?
            .iter()
            .any(|name| name == "plan_id")
    };
    if !has_plan_id {
        connection.execute(
            "ALTER TABLE voucher_batches ADD COLUMN plan_id TEXT REFERENCES voucher_plans(id) ON DELETE RESTRICT",
            [],
        )?;
    }
    connection.execute(
        "INSERT OR IGNORE INTO schema_migrations(version, applied_at) VALUES(3, datetime('now'))",
        [],
    )?;
    connection.execute(
        "INSERT OR IGNORE INTO schema_migrations(version, applied_at) VALUES(4, datetime('now'))",
        [],
    )?;
    Ok(())
}

pub fn list_recent_vouchers(path: &Path) -> Result<Vec<crate::vouchers::VoucherRow>> {
    crate::vouchers::list_vouchers(path, None, None, 30)
}
