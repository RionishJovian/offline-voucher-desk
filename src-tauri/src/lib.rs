mod db;
mod vouchers;

use tauri::Manager;

#[tauri::command]
fn list_recent_vouchers(app: tauri::AppHandle) -> Result<Vec<vouchers::VoucherRow>, String> {
    let path = db::database_path(&app)?;
    db::list_recent_vouchers(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_voucher_batch(
    app: tauri::AppHandle,
    batch_name: String,
    quantity: u16,
) -> Result<vouchers::BatchResult, String> {
    let path = db::database_path(&app)?;
    vouchers::create_batch(&path, batch_name, quantity).map_err(|e| e.to_string())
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
            list_recent_vouchers,
            create_voucher_batch
        ])
        .run(tauri::generate_context!())
        .expect("error while running Offline Voucher Desk");
}
