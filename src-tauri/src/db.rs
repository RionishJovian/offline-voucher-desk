use rusqlite::{Connection, Result};
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn database_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("offline-voucher-desk.sqlite3"))
}

// Versions 3 and 4 match rows already written by earlier builds. Both steps are
// idempotent, so databases (and restored backups) of any age converge on them.
const LATEST_VERSION: i64 = 6;

const BASE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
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
        );";

fn migrate_base(tx: &Connection) -> Result<()> {
    tx.execute_batch(BASE_SCHEMA)
}

fn migrate_batch_plan_id(tx: &Connection) -> Result<()> {
    let has_plan_id = tx
        .prepare("PRAGMA table_info(voucher_batches)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>>>()?
        .iter()
        .any(|name| name == "plan_id");
    if !has_plan_id {
        tx.execute(
            "ALTER TABLE voucher_batches ADD COLUMN plan_id TEXT REFERENCES voucher_plans(id) ON DELETE RESTRICT",
            [],
        )?;
    }
    Ok(())
}

// Codes must stay unique ignoring case, so case-insensitive matching is never ambiguous.
fn migrate_code_nocase_unique(tx: &Connection) -> Result<()> {
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_vouchers_code_nocase ON vouchers(code COLLATE NOCASE);",
    )
}

// Durable journal of router writes: prepared/executing/confirmed/failed/unknown per voucher.
fn migrate_router_operations(tx: &Connection) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS router_operations (
            batch_id TEXT NOT NULL REFERENCES voucher_batches(id) ON DELETE RESTRICT,
            voucher_code TEXT NOT NULL REFERENCES vouchers(code) ON DELETE RESTRICT,
            state TEXT NOT NULL CHECK(state IN ('executing','confirmed','failed','unknown')),
            detail TEXT,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (batch_id, voucher_code)
        );",
    )
}

type Migration = (i64, fn(&Connection) -> Result<()>);
const MIGRATIONS: &[Migration] = &[
    (3, migrate_base),
    (4, migrate_batch_plan_id),
    (5, migrate_code_nocase_unique),
    (6, migrate_router_operations),
];

pub fn initialize(path: &Path) -> Result<()> {
    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;
    let newest: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if newest > LATEST_VERSION {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "database schema v{newest} is newer than this app supports (v{LATEST_VERSION})"
        )));
    }
    for (version, apply) in MIGRATIONS {
        let applied: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [version],
            |row| row.get(0),
        )?;
        if applied {
            continue;
        }
        let tx = connection.transaction()?;
        apply(&tx)?;
        tx.execute(
            "INSERT OR IGNORE INTO schema_migrations(version, applied_at) VALUES(?1, datetime('now'))",
            [version],
        )?;
        tx.commit()?;
    }
    Ok(())
}

pub fn list_recent_vouchers(path: &Path) -> Result<Vec<crate::vouchers::VoucherRow>> {
    crate::vouchers::list_vouchers(path, None, None, 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_is_idempotent_and_rejects_newer_schema() {
        let path = std::env::temp_dir().join(format!("ovd-mig-{}.sqlite3", uuid::Uuid::new_v4()));
        initialize(&path).unwrap();
        initialize(&path).unwrap();
        let c = Connection::open(&path).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 4);
        c.execute_batch(
            "INSERT INTO voucher_batches(id,name,created_at,voucher_count) VALUES('b','b','t',1);
             INSERT INTO vouchers(code,batch_id,created_at) VALUES('AB2CD3','b','t');",
        )
        .unwrap();
        assert!(c
            .execute(
                "INSERT INTO vouchers(code,batch_id,created_at) VALUES('ab2cd3','b','t')",
                []
            )
            .is_err());
        c.execute("INSERT INTO schema_migrations VALUES(99, 'x')", [])
            .unwrap();
        drop(c);
        assert!(initialize(&path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
