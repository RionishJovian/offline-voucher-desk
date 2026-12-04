mod backup;
mod db;
mod legacy_import;
mod plans;
mod portal;
mod router;
mod rsc;
mod sales;
mod vouchers;

#[tauri::command]
fn preview_legacy_import(
    app: tauri::AppHandle,
    backup_json: String,
) -> Result<legacy_import::LegacyImportPreview, String> {
    let path = db::database_path(&app)?;
    legacy_import::preview(&path, &backup_json)
}

#[tauri::command]
fn import_legacy_backup(
    app: tauri::AppHandle,
    backup_json: String,
) -> Result<legacy_import::LegacyImportSummary, String> {
    let path = db::database_path(&app)?;
    legacy_import::import(&path, &backup_json)
}

#[tauri::command]
fn export_database_snapshot(app: tauri::AppHandle) -> Result<Vec<u8>, String> {
    let path = db::database_path(&app)?;
    backup::export_snapshot(&path)
}

#[tauri::command]
fn restore_database_snapshot(app: tauri::AppHandle, snapshot: Vec<u8>) -> Result<(), String> {
    let path = db::database_path(&app)?;
    backup::restore_snapshot(&path, &snapshot)
}

#[tauri::command]
fn list_recent_vouchers(app: tauri::AppHandle) -> Result<Vec<vouchers::VoucherRow>, String> {
    let path = db::database_path(&app)?;
    db::list_recent_vouchers(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vouchers(
    app: tauri::AppHandle,
    status: Option<String>,
    search: Option<String>,
) -> Result<Vec<vouchers::VoucherRow>, String> {
    let path = db::database_path(&app)?;
    vouchers::list_vouchers(&path, status, search, 5000).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_voucher_status(
    app: tauri::AppHandle,
    code: String,
    status: String,
    note: Option<String>,
) -> Result<(), String> {
    let path = db::database_path(&app)?;
    vouchers::set_status(&path, code, status, note).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_voucher_batch(
    app: tauri::AppHandle,
    batch_name: String,
    plan_id: String,
    quantity: u16,
) -> Result<vouchers::BatchResult, String> {
    let path = db::database_path(&app)?;
    vouchers::create_batch(&path, batch_name, plan_id, quantity).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_voucher_plans(app: tauri::AppHandle) -> Result<Vec<plans::VoucherPlan>, String> {
    let path = db::database_path(&app)?;
    plans::list_plans(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_voucher_plan(
    app: tauri::AppHandle,
    input: plans::CreatePlanInput,
) -> Result<plans::VoucherPlan, String> {
    let path = db::database_path(&app)?;
    plans::create_plan(&path, input).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_sale(
    app: tauri::AppHandle,
    input: sales::CreateSaleInput,
) -> Result<sales::SaleSummary, String> {
    let path = db::database_path(&app)?;
    sales::create_sale(&path, input).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_overview(app: tauri::AppHandle) -> Result<sales::SalesOverview, String> {
    let path = db::database_path(&app)?;
    sales::sales_overview(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_report(
    app: tauri::AppHandle,
    start_date: String,
    end_date: String,
) -> Result<sales::SalesReport, String> {
    let path = db::database_path(&app)?;
    sales::sales_report(&path, start_date, end_date)
}

#[tauri::command]
fn get_sale_receipt(app: tauri::AppHandle, sale_id: String) -> Result<sales::SaleReceipt, String> {
    let path = db::database_path(&app)?;
    sales::get_sale_receipt(&path, sale_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_batches(app: tauri::AppHandle) -> Result<Vec<rsc::BatchSummary>, String> {
    let path = db::database_path(&app)?;
    rsc::list_batches(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_batch_rsc(app: tauri::AppHandle, batch_id: String) -> Result<String, String> {
    let path = db::database_path(&app)?;
    rsc::export_rsc(&path, &batch_id)
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RouterSettings {
    host: String,
    username: String,
    fingerprint: String,
}

fn read_setting(conn: &rusqlite::Connection, key: &str) -> String {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = ?1",
        [key],
        |r| r.get(0),
    )
    .unwrap_or_default()
}

#[tauri::command]
fn get_router_settings(app: tauri::AppHandle) -> Result<RouterSettings, String> {
    let conn = rusqlite::Connection::open(db::database_path(&app)?).map_err(|e| e.to_string())?;
    Ok(RouterSettings {
        host: read_setting(&conn, "router.host"),
        username: read_setting(&conn, "router.username"),
        fingerprint: read_setting(&conn, "router.fingerprint"),
    })
}

/// Stores only non-secret connection metadata. The password is never saved.
#[tauri::command]
fn save_router_settings(app: tauri::AppHandle, settings: RouterSettings) -> Result<(), String> {
    router::rest::RestTransport::new(
        &settings.host,
        &settings.username,
        "x",
        &settings.fingerprint,
    )?;
    let conn = rusqlite::Connection::open(db::database_path(&app)?).map_err(|e| e.to_string())?;
    for (key, value) in [
        ("router.host", &settings.host),
        ("router.username", &settings.username),
        ("router.fingerprint", &settings.fingerprint),
    ] {
        conn.execute(
            "INSERT INTO app_settings(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn router_transport(
    app: &tauri::AppHandle,
    password: &str,
) -> Result<router::rest::RestTransport, String> {
    let path = db::database_path(app)?;
    let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
    router::rest::RestTransport::new(
        &read_setting(&conn, "router.host"),
        &read_setting(&conn, "router.username"),
        password,
        &read_setting(&conn, "router.fingerprint"),
    )
}

#[tauri::command]
async fn test_router_connection(app: tauri::AppHandle, password: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use router::RouterTransport;
        let transport = router_transport(&app, &password)?;
        let identity = transport
            .request("GET", "/rest/system/identity", None)
            .map_err(|e| e.to_string())?;
        let resource = transport
            .request("GET", "/rest/system/resource", None)
            .map_err(|e| e.to_string())?;
        Ok(format!(
            "Connected to {} (RouterOS {}, {})",
            identity["name"].as_str().unwrap_or("router"),
            resource["version"].as_str().unwrap_or("?"),
            resource["board-name"].as_str().unwrap_or("?")
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn push_batch_to_router(
    app: tauri::AppHandle,
    batch_id: String,
    password: String,
) -> Result<router::push::PushSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = db::database_path(&app)?;
        let transport = router_transport(&app, &password)?;
        router::push::push_batch(&transport, &path, &batch_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn router_batch_status(
    app: tauri::AppHandle,
    batch_id: String,
) -> Result<router::push::BatchRouterStatus, String> {
    router::push::batch_status(&db::database_path(&app)?, &batch_id)
}

#[tauri::command]
fn get_portal_settings(app: tauri::AppHandle) -> Result<portal::PortalSettings, String> {
    let conn = rusqlite::Connection::open(db::database_path(&app)?).map_err(|e| e.to_string())?;
    Ok(serde_json::from_str(&read_setting(&conn, "portal.settings")).unwrap_or_default())
}

#[tauri::command]
fn save_portal_settings(
    app: tauri::AppHandle,
    settings: portal::PortalSettings,
) -> Result<portal::PortalSettings, String> {
    let clean = portal::validate(&settings)?;
    let conn = rusqlite::Connection::open(db::database_path(&app)?).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO app_settings(key, value) VALUES('portal.settings', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [serde_json::to_string(&clean).map_err(|e| e.to_string())?],
    )
    .map_err(|e| e.to_string())?;
    Ok(clean)
}

/// `preview` false: login.html for the router; true: standalone design preview.
#[tauri::command]
fn export_portal_page(settings: portal::PortalSettings, preview: bool) -> Result<String, String> {
    portal::render(&settings, preview)
}

#[tauri::command]
async fn upload_portal_to_router(
    app: tauri::AppHandle,
    settings: portal::PortalSettings,
    password: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let html = portal::render(&settings, false)?;
        let transport = router_transport(&app, &password)?;
        let up = router::portal_upload::upload_login(&transport, &html)?;
        if let Some(old) = up.previous {
            let conn =
                rusqlite::Connection::open(db::database_path(&app)?).map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT INTO app_settings(key, value) VALUES('portal.router_backup', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [old],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(format!("Uploaded and verified {} on the router.", up.path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan_expired_on_router(
    app: tauri::AppHandle,
    password: String,
) -> Result<Vec<router::cleanup::Candidate>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let transport = router_transport(&app, &password)?;
        router::cleanup::scan(&transport, &db::database_path(&app)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_expired_from_router(
    app: tauri::AppHandle,
    codes: Vec<String>,
    password: String,
) -> Result<router::cleanup::CleanupSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let transport = router_transport(&app, &password)?;
        router::cleanup::delete(&transport, &db::database_path(&app)?, &codes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn plan_hotspot_setup(
    app: tauri::AppHandle,
    input: router::hotspot_setup::SetupInput,
    password: String,
) -> Result<Vec<router::hotspot_setup::Step>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        router::hotspot_setup::plan(&router_transport(&app, &password)?, &input)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn apply_hotspot_setup(
    app: tauri::AppHandle,
    input: router::hotspot_setup::SetupInput,
    password: String,
) -> Result<router::hotspot_setup::ApplyResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        router::hotspot_setup::apply(&router_transport(&app, &password)?, &input)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let path = db::database_path(app.handle()).map_err(std::io::Error::other)?;
            db::initialize(&path).map_err(std::io::Error::other)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            preview_legacy_import,
            import_legacy_backup,
            export_database_snapshot,
            restore_database_snapshot,
            list_recent_vouchers,
            list_vouchers,
            set_voucher_status,
            create_voucher_batch,
            list_voucher_plans,
            create_voucher_plan,
            create_sale,
            get_sales_overview,
            get_sales_report,
            get_sale_receipt,
            list_batches,
            export_batch_rsc,
            get_router_settings,
            save_router_settings,
            test_router_connection,
            push_batch_to_router,
            router_batch_status,
            get_portal_settings,
            save_portal_settings,
            export_portal_page,
            upload_portal_to_router,
            scan_expired_on_router,
            remove_expired_from_router,
            plan_hotspot_setup,
            apply_hotspot_setup
        ])
        .run(tauri::generate_context!())
        .expect("error while running Offline Voucher Desk");
}
