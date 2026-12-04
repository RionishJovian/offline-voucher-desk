//! Removes router users whose voucher has used up its time or data allowance, then marks the
//! local voucher `expired`. Only users whose name matches a local voucher are ever touched, and
//! local sales data is never deleted. Scan first (preview), then delete what the user confirmed.
use super::{RouterError, RouterTransport};
use crate::vouchers::set_status;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

const USERS: &str = "/rest/ip/hotspot/user";

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub code: String,
    pub reason: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupSummary {
    pub removed: usize,
    pub skipped_not_expired: usize,
    pub failed: usize,
    pub stopped: Option<String>,
}

fn num(user: &Value, key: &str) -> i64 {
    user[key].as_str().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Why this router user is used up, or None. Absent or zero limits mean "no limit".
fn exhausted(user: &Value) -> Option<String> {
    let limit = user["limit-uptime"]
        .as_str()
        .and_then(super::push::parse_ros_time)
        .filter(|s| *s != 0);
    let used = user["uptime"]
        .as_str()
        .and_then(super::push::parse_ros_time);
    if let (Some(limit), Some(used)) = (limit, used) {
        if used >= limit {
            return Some("time allowance used up".into());
        }
    }
    let quota = num(user, "limit-bytes-total");
    if quota > 0 && num(user, "bytes-in") + num(user, "bytes-out") >= quota {
        return Some("data allowance used up".into());
    }
    None
}

fn is_local_voucher(conn: &Connection, code: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM vouchers WHERE code = ?1 COLLATE NOCASE",
        [code],
        |_| Ok(()),
    )
    .is_ok()
}

fn users(t: &dyn RouterTransport) -> Result<Vec<Value>, String> {
    let reply = t
        .request("GET", USERS, None)
        .map_err(|e| format!("Could not read the router's users: {e}"))?;
    Ok(reply.as_array().cloned().unwrap_or_default())
}

/// Read-only: which router users are used up and belong to a local voucher.
pub fn scan(t: &dyn RouterTransport, path: &Path) -> Result<Vec<Candidate>, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    Ok(users(t)?
        .iter()
        .filter_map(|u| {
            let code = u["name"].as_str()?;
            let reason = exhausted(u)?;
            is_local_voucher(&conn, code).then(|| Candidate {
                code: code.into(),
                reason,
            })
        })
        .collect())
}

/// Deletes the confirmed codes, re-checking each against the router first.
pub fn delete(
    t: &dyn RouterTransport,
    path: &Path,
    codes: &[String],
) -> Result<CleanupSummary, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    let live = users(t)?;
    let mut sum = CleanupSummary::default();
    for code in codes {
        let user = live.iter().find(|u| u["name"].as_str() == Some(code));
        match user {
            Some(u) if exhausted(u).is_none() || !is_local_voucher(&conn, code) => {
                sum.skipped_not_expired += 1;
                continue;
            }
            Some(u) => {
                let id = u[".id"]
                    .as_str()
                    .ok_or("Router returned a user without an id")?;
                match t.request("DELETE", &format!("{USERS}/{id}"), None) {
                    Ok(_) | Err(RouterError::Http { status: 404, .. }) => {}
                    Err(e @ RouterError::Transport(_)) => {
                        sum.stopped = Some(format!("{e}. Run Scan again to see what was removed."));
                        return Ok(sum);
                    }
                    Err(e) => {
                        sum.failed += 1;
                        sum.stopped.get_or_insert(format!("{code}: {e}"));
                        continue;
                    }
                }
            }
            None => {} // already gone from the router: just record it locally
        }
        match set_status(
            path,
            code.clone(),
            "expired".into(),
            Some("Removed from router (used up)".into()),
        ) {
            Ok(()) => sum.removed += 1,
            Err(e) => {
                sum.failed += 1;
                sum.stopped.get_or_insert(format!("{code}: {e}"));
            }
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    struct Mock(RefCell<Vec<Value>>);
    impl RouterTransport for Mock {
        fn request(&self, m: &str, p: &str, _: Option<&Value>) -> Result<Value, RouterError> {
            if m == "GET" && p == USERS {
                return Ok(Value::Array(self.0.borrow().clone()));
            }
            if let ("DELETE", Some(id)) = (m, p.strip_prefix("/rest/ip/hotspot/user/")) {
                self.0.borrow_mut().retain(|u| u[".id"] != id);
                return Ok(json!({}));
            }
            Err(RouterError::Http {
                status: 404,
                message: p.into(),
            })
        }
    }

    fn setup() -> (std::path::PathBuf, Vec<String>) {
        use crate::plans::{create_plan, CreatePlanInput};
        let path = std::env::temp_dir().join(format!("ovd-{}.sqlite3", uuid::Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        let plan = create_plan(
            &path,
            CreatePlanInput {
                name: "P".into(),
                plan_type: "standard".into(),
                duration_days: Some(7),
                download_limit_bytes: None,
                upload_limit_bytes: None,
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        let b = crate::vouchers::create_batch(&path, "B".into(), plan.id, 2).unwrap();
        (path, b.vouchers.into_iter().map(|v| v.code).collect())
    }

    fn user(id: &str, name: &str, uptime: &str) -> Value {
        json!({".id": id, "name": name, "limit-uptime": "1w", "uptime": uptime})
    }

    #[test]
    fn rules_for_exhaustion() {
        assert!(exhausted(&json!({"limit-uptime":"1w","uptime":"1w"})).is_some());
        assert!(exhausted(&json!({"limit-uptime":"1w","uptime":"6d"})).is_none());
        assert!(
            exhausted(&json!({"limit-bytes-total":"100","bytes-in":"60","bytes-out":"40"}))
                .is_some()
        );
        assert!(exhausted(&json!({"limit-uptime":"0s","uptime":"5d"})).is_none());
        assert!(exhausted(&json!({"name":"x"})).is_none());
    }

    #[test]
    fn scan_ignores_foreign_users_and_delete_marks_local_expired() {
        let (path, codes) = setup();
        let r = Mock(RefCell::new(vec![
            user("*1", &codes[0], "1w"),
            user("*2", &codes[1], "1d"),
            user("*3", "admin-guest", "1w"),
        ]));
        let found = scan(&r, &path).unwrap();
        assert_eq!(
            found.iter().map(|c| c.code.as_str()).collect::<Vec<_>>(),
            [codes[0].as_str()]
        );

        // A user that is not used up is skipped even if the caller listed it.
        let sum = delete(
            &r,
            &path,
            &[codes[0].clone(), codes[1].clone(), "admin-guest".into()],
        )
        .unwrap();
        assert_eq!((sum.removed, sum.skipped_not_expired), (1, 2));
        assert_eq!(r.0.borrow().len(), 2);
        let rows = crate::vouchers::list_vouchers(&path, Some("expired".into()), None, 10).unwrap();
        assert_eq!(rows.len(), 1);
        let _ = std::fs::remove_file(path);
    }
}
