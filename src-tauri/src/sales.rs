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
    let mut codes: Vec<String> = input
        .voucher_codes
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect();
    codes.sort();
    let original_count = codes.len();
    codes.dedup();

    if codes.len() != original_count {
        return Err(rusqlite::Error::InvalidParameterName(
            "duplicate voucher code in sale".into(),
        ));
    }
    if codes.is_empty()
        || codes.len() > 500
        || input.unit_price < 0
        || !matches!(input.payment_method.as_str(), "cash" | "mobile" | "other")
    {
        return Err(rusqlite::Error::InvalidParameterName(
            "invalid sale details".into(),
        ));
    }

    let total = input.unit_price.checked_mul(codes.len() as i64).ok_or(
        rusqlite::Error::InvalidParameterName("sale total overflow".into()),
    )?;

    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    let transaction = connection.transaction()?;

    for code in &codes {
        let status: String = transaction.query_row(
            "SELECT status FROM vouchers WHERE code = ?1",
            [code],
            |row| row.get(0),
        )?;
        if status != "available" {
            return Err(rusqlite::Error::InvalidParameterName(
                "every voucher must be available; refresh inventory".into(),
            ));
        }
    }

    let sale_id = Uuid::new_v4().to_string();
    let sold_at = Utc::now().to_rfc3339();
    transaction.execute(
        "INSERT INTO sales(id, sold_at, total_amount, payment_method, note)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![sale_id, sold_at, total, input.payment_method, input.note],
    )?;

    for code in &codes {
        transaction.execute(
            "INSERT INTO sale_items(id, sale_id, voucher_code, unit_price)
             VALUES(?1, ?2, ?3, ?4)",
            params![Uuid::new_v4().to_string(), sale_id, code, input.unit_price],
        )?;
        transaction.execute(
            "UPDATE vouchers SET status = 'sold'
             WHERE code = ?1 AND status = 'available'",
            [code],
        )?;
        if transaction.changes() != 1 {
            return Err(rusqlite::Error::InvalidParameterName(
                "voucher changed during sale; sale cancelled".into(),
            ));
        }
        transaction.execute(
            "INSERT INTO voucher_events
             (id, voucher_code, previous_status, new_status, note, created_at)
             VALUES(?1, ?2, 'available', 'sold', 'Recorded in local sale', ?3)",
            params![Uuid::new_v4().to_string(), code, sold_at],
        )?;
    }

    transaction.commit()?;
    Ok(SaleSummary {
        sale_id,
        sold_at,
        voucher_count: codes.len() as i64,
        total_amount: total,
        payment_method: input.payment_method,
    })
}

pub fn sales_overview(path: &Path) -> rusqlite::Result<SalesOverview> {
    let connection = Connection::open(path)?;
    let (today_count, today_total) = connection.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_amount), 0)
         FROM sales
         WHERE date(sold_at, 'localtime') = date('now', 'localtime')",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let mut statement = connection.prepare(
        "SELECT s.id, s.sold_at, COUNT(i.id), s.total_amount, s.payment_method
         FROM sales s
         JOIN sale_items i ON i.sale_id = s.id
         GROUP BY s.id
         ORDER BY s.sold_at DESC
         LIMIT 20",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(SaleSummary {
            sale_id: row.get(0)?,
            sold_at: row.get(1)?,
            voucher_count: row.get(2)?,
            total_amount: row.get(3)?,
            payment_method: row.get(4)?,
        })
    })?;

    Ok(SalesOverview {
        today_count,
        today_total,
        recent_sales: rows.collect::<rusqlite::Result<Vec<_>>>()?,
    })
}


#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptItem {
    pub voucher_code: String,
    pub unit_price: i64,
    pub batch_name: String,
    pub plan_name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleReceipt {
    pub sale_id: String,
    pub sold_at: String,
    pub voucher_count: i64,
    pub total_amount: i64,
    pub payment_method: String,
    pub note: Option<String>,
    pub items: Vec<ReceiptItem>,
}

pub fn get_sale_receipt(path: &Path, sale_id: String) -> rusqlite::Result<SaleReceipt> {
    let connection = Connection::open(path)?;
    let (sold_at, total_amount, payment_method, note, voucher_count) = connection.query_row(
        "SELECT s.sold_at, s.total_amount, s.payment_method, s.note, COUNT(i.id)
         FROM sales s JOIN sale_items i ON i.sale_id = s.id
         WHERE s.id = ?1 GROUP BY s.id",
        [&sale_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    let mut statement = connection.prepare(
        "SELECT i.voucher_code, i.unit_price, b.name, p.name
         FROM sale_items i
         JOIN vouchers v ON v.code = i.voucher_code
         JOIN voucher_batches b ON b.id = v.batch_id
         LEFT JOIN voucher_plans p ON p.id = b.plan_id
         WHERE i.sale_id = ?1 ORDER BY i.rowid",
    )?;
    let rows = statement.query_map([&sale_id], |row| {
        Ok(ReceiptItem {
            voucher_code: row.get(0)?,
            unit_price: row.get(1)?,
            batch_name: row.get(2)?,
            plan_name: row.get(3)?,
        })
    })?;
    Ok(SaleReceipt {
        sale_id,
        sold_at,
        voucher_count,
        total_amount,
        payment_method,
        note,
        items: rows.collect::<rusqlite::Result<Vec<_>>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        db,
        plans::{create_plan, CreatePlanInput},
        vouchers::create_batch,
    };

    fn setup() -> (std::path::PathBuf, Vec<String>) {
        let path = std::env::temp_dir().join(format!("ovd-sales-{}.sqlite3", Uuid::new_v4()));
        db::initialize(&path).unwrap();
        let plan = create_plan(
            &path,
            CreatePlanInput {
                name: "Standard".into(),
                plan_type: "standard".into(),
                duration_days: None,
                download_limit_bytes: Some(2_000_000_000),
                upload_limit_bytes: Some(2_000_000_000),
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        let batch = create_batch(&path, "Sale stock".into(), plan.id, 3).unwrap();
        (
            path,
            batch
                .vouchers
                .into_iter()
                .map(|voucher| voucher.code)
                .collect(),
        )
    }

    #[test]
    fn sale_is_atomic_and_updates_inventory() {
        let (path, codes) = setup();
        let sale = create_sale(
            &path,
            CreateSaleInput {
                voucher_codes: codes[..2].to_vec(),
                unit_price: 1500,
                payment_method: "cash".into(),
                note: None,
            },
        )
        .unwrap();

        assert_eq!(sale.total_amount, 3000);
        assert_eq!(sales_overview(&path).unwrap().today_count, 1);
        assert_eq!(
            crate::vouchers::list_vouchers(&path, Some("sold".into()), None, 10)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            crate::vouchers::list_vouchers(&path, Some("available".into()), None, 10)
                .unwrap()
                .len(),
            1
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn duplicate_code_is_rejected_without_creating_sale() {
        let (path, codes) = setup();
        let result = create_sale(
            &path,
            CreateSaleInput {
                voucher_codes: vec![codes[0].clone(), codes[0].clone()],
                unit_price: 100,
                payment_method: "cash".into(),
                note: None,
            },
        );

        assert!(result.is_err());
        assert_eq!(sales_overview(&path).unwrap().today_count, 0);
        let _ = std::fs::remove_file(path);
    }
}
