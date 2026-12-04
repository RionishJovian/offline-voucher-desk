mod backup;
mod db;
mod legacy_import;
mod plans;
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
            export_batch_rsc
        ])
        .run(tauri::generate_context!())
        .expect("error while running Offline Voucher Desk");
}
