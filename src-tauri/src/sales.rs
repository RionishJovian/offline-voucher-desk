use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSaleInput {
    pub voucher_codes: Vec<String>,
    pub unit_price: i64,
    pub payment_method: String,
    pub note: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleSummary {
    pub sale_id: String,
    pub sold_at: String,
    pub voucher_count: i64,
    pub total_amount: i64,
    pub payment_method: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesOverview {
    pub today_count: i64,
    pub today_total: i64,
    pub recent_sales: Vec<SaleSummary>,
}
pub fn create_sale(path: &Path, input: CreateSaleInput) -> rusqlite::Result<SaleSummary> {
    let mut codes: Vec<String> = input.voucher_codes.into_iter().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()).collect();
    codes.sort();
    let original_count = codes.len();
    codes.dedup();
    if codes.len() != original_count {
        return Err(rusqlite::Error::InvalidParameterName("duplicate voucher code in sale".into()));
    }
    if codes.is_empty() || codes.len() > 500 || input.unit_price < 0 || !matches!(input.payment_method.as_str(), "cash" | "mobile" | "other") {
        return Err(rusqlite::Error::InvalidParameterName("invalid sale details".into()));
    }
    let total = input.unit_price.checked_mul(codes.len() as i64).ok_or(rusqlite::Error::InvalidParameterName("sale total overflow".into()))?;
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    let tx = conn.transaction()?;
    for code in &codes {
        let status: String = tx.query_row("SELECT status FROM vouchers WHERE code=?1", [code], |r| r.get(0))?;
        if status != "available" {
            return Err(rusqlite::Error::InvalidParameterName("every voucher must be available; refresh inventory".into()));
        }
    }
    let id = Uuid::new_v4().to_string();
    let sold_at = Utc::now().to_rfc3339();
    tx.execute("INSERT INTO sales(id,sold_at,total_amount,payment_method,note) VALUES(?1,?2,?3,?4,?5)", params![id,sold_at,total,input.payment_method,input.note])?;
    for code in &codes {
        tx.execute("INSERT INTO sale_items(id,sale_id,voucher_code,unit_price) VALUES(?1,?2,?3,?4)", params![Uuid::new_v4().to_string(),id,code,input.unit_price])?;
        tx.execute("UPDATE vouchers SET status='sold' WHERE code=?1 AND status='available'", [code])?;
        if tx.changes() != 1 {
            return Err(rusqlite::Error::InvalidParameterName("voucher changed during sale; sale cancelled".into()));
        }
        tx.execute("INSERT INTO voucher_events(id,voucher_code,previous_status,new_status,note,created_at) VALUES(?1,?2,'available','sold','Recorded in local sale',?3)", params![Uuid::new_v4().to_string(),code,sold_at])?;
    }
    tx.commit()?;
    Ok(SaleSummary { sale_id:id, sold_at, voucher_count:codes.len() as i64, total_amount:total, payment_method:input.payment_method })
}
pub fn sales_overview(path: &Path) -> rusqlite::Result<SalesOverview> {
    let conn = Connection::open(path)?;
    let (today_count,today_total) = conn.query_row("SELECT COUNT(*),COALESCE(SUM(total_amount),0) FROM sales WHERE date(sold_at,'localtime')=date('now','localtime')", [], |r| Ok((r.get(0)?,r.get(1)?)))?;
    let mut stmt = conn.prepare("SELECT s.id,s.sold_at,COUNT(i.id),s.total_amount,s.payment_method FROM sales s JOIN sale_items i ON i.sale_id=s.id GROUP BY s.id ORDER BY s.sold_at DESC LIMIT 20")?;
    let rows = stmt.query_map([], |r| Ok(SaleSummary { sale_id:r.get(0)?, sold_at:r.get(1)?, voucher_count:r.get(2)?, total_amount:r.get(3)?, payment_method:r.get(4)? }))?;
    Ok(SalesOverview { today_count, today_total, recent_sales:rows.collect::<rusqlite::Result<Vec<_>>>()? })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db,plans::{create_plan,CreatePlanInput},vouchers::create_batch};
    use uuid::Uuid;
    fn setup() -> (std::path::PathBuf,Vec<String>) {
        let path=std::env::temp_dir().join(format!("ovd-sales-{}.sqlite3",Uuid::new_v4()));
        db::initialize(&path).unwrap();
        let plan=create_plan(&path,CreatePlanInput{name:"Standard".into(),plan_type:"standard".into(),duration_days:None,download_limit_bytes:Some(2_000_000_000),upload_limit_bytes:Some(2_000_000_000),device_limit:1,throttle_kbps:None}).unwrap();
        let batch=create_batch(&path,"Sale stock".into(),plan.id,3).unwrap();
        (path,batch.vouchers.into_iter().map(|v|v.code).collect())
    }
    #[test]
    fn sale_is_atomic_and_updates_inventory() {
        let (path,codes)=setup();
        let sale=create_sale(&path,CreateSaleInput{voucher_codes:codes[..2].to_vec(),unit_price:1500,payment_method:"cash".into(),note:None}).unwrap();
        assert_eq!(sale.total_amount,3000);
        assert_eq!(sales_overview(&path).unwrap().today_count,1);
        assert_eq!(crate::vouchers::list_vouchers(&path,Some("sold".into()),None,10).unwrap().len(),2);
        assert_eq!(crate::vouchers::list_vouchers(&path,Some("available".into()),None,10).unwrap().len(),1);
        let _=std::fs::remove_file(path);
    }
    #[test]
    fn duplicate_code_is_rejected_without_creating_sale() {
        let (path,codes)=setup();
        let result=create_sale(&path,CreateSaleInput{voucher_codes:vec![codes[0].clone(),codes[0].clone()],unit_price:100,payment_method:"cash".into(),note:None});
        assert!(result.is_err());
        assert_eq!(sales_overview(&path).unwrap().today_count,0);
        let _=std::fs::remove_file(path);
    }
}