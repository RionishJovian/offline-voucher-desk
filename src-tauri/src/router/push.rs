//! Safe write workflow (docs/SECURITY_AND_ROUTER_API.md): preflight, collision check, journal before
//! each write, read-back verification, and `unknown` (never a blind retry) when the connection drops.
use super::{RouterError, RouterTransport};
use crate::rsc::load_batch;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

const USERS: &str = "/rest/ip/hotspot/user";
const PROFILES: &str = "/rest/ip/hotspot/user/profile";

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PushSummary {
    pub total: usize,
    pub created: usize,
    pub already_present: usize,
    pub failed: usize,
    pub unknown: usize,
    pub not_attempted: usize,
    pub stopped: Option<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRouterStatus {
    pub confirmed: usize,
    pub failed: usize,
    pub unknown: usize,
    pub executing: usize,
}

/// RouterOS prints durations like "1w", "1w2d3h", "7d", "00:30:00".
pub(super) fn parse_ros_time(text: &str) -> Option<i64> {
    if text.contains(':') {
        let mut parts = text.split(':').map(|p| p.parse::<i64>().ok());
        let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
        return Some(h * 3600 + m * 60 + s);
    }
    let (mut total, mut number) = (0i64, String::new());
    for c in text.chars() {
        if c.is_ascii_digit() {
            number.push(c);
        } else {
            let unit = match c {
                'w' => 604_800,
                'd' => 86_400,
                'h' => 3_600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            total += number.parse::<i64>().ok()? * unit;
            number.clear();
        }
    }
    number.is_empty().then_some(total)
}

struct Spec<'a> {
    code: &'a str,
    profile: &'a str,
    uptime_secs: Option<i64>,
    quota: Option<i64>,
    comment: &'a str,
}

impl Spec<'_> {
    fn body(&self) -> Value {
        let mut body = json!({
            "name": self.code,
            "password": self.code,
            "profile": self.profile,
            "comment": self.comment,
        });
        if let Some(secs) = self.uptime_secs {
            body["limit-uptime"] = json!(format!("{}d", secs / 86_400));
        }
        if let Some(quota) = self.quota {
            body["limit-bytes-total"] = json!(quota.to_string());
        }
        body
    }

    /// Does the router's user match what we would write? Absent or zero limits mean "none".
    fn matches(&self, user: &Value) -> bool {
        let uptime = user["limit-uptime"]
            .as_str()
            .and_then(parse_ros_time)
            .filter(|s| *s != 0);
        let quota = user["limit-bytes-total"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|q| *q != 0);
        user["profile"].as_str() == Some(self.profile)
            && user["password"].as_str().is_none_or(|p| p == self.code)
            && uptime == self.uptime_secs
            && quota == self.quota
    }
}

fn journal(
    conn: &Connection,
    batch_id: &str,
    code: &str,
    state: &str,
    detail: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO router_operations(batch_id, voucher_code, state, detail, updated_at)
         VALUES(?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(batch_id, voucher_code) DO UPDATE SET
           state = excluded.state, detail = excluded.detail, updated_at = excluded.updated_at",
        params![batch_id, code, state, detail, Utc::now().to_rfc3339()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn list_users(transport: &dyn RouterTransport) -> Result<HashMap<String, Value>, String> {
    let reply = transport
        .request("GET", USERS, None)
        .map_err(|e| format!("Could not read the router's users: {e}"))?;
    Ok(reply
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|u| Some((u["name"].as_str()?.to_string(), u.clone())))
                .collect()
        })
        .unwrap_or_default())
}

pub fn push_batch(
    transport: &dyn RouterTransport,
    path: &Path,
    batch_id: &str,
) -> Result<PushSummary, String> {
    let batch = load_batch(path, batch_id)?;
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| e.to_string())?;

    // 1. Preflight: reachable, authenticated, and the profile exists.
    transport
        .request("GET", "/rest/system/identity", None)
        .map_err(|e| format!("Router preflight failed: {e}"))?;
    let profile = batch.plan_name.clone().unwrap_or_else(|| "default".into());
    if let Some(devices) = batch.devices.filter(|_| batch.plan_name.is_some()) {
        let profiles = transport
            .request("GET", PROFILES, None)
            .map_err(|e| format!("Could not read HotSpot profiles: {e}"))?;
        let exists = profiles
            .as_array()
            .is_some_and(|rows| rows.iter().any(|p| p["name"].as_str() == Some(&profile)));
        if !exists {
            transport
                .request(
                    "PUT",
                    PROFILES,
                    Some(&json!({"name": profile, "shared-users": devices.to_string()})),
                )
                .map_err(|e| format!("Could not create the HotSpot profile: {e}"))?;
        }
    }

    // 2. Read current state so reruns reconcile instead of blindly rewriting.
    let existing = list_users(transport)?;
    let mut summary = PushSummary {
        total: batch.codes.len(),
        ..Default::default()
    };

    for (index, code) in batch.codes.iter().enumerate() {
        let spec = Spec {
            code,
            profile: &profile,
            uptime_secs: batch.days.map(|d| d * 86_400),
            quota: batch.quota_bytes,
            comment: &batch.name,
        };
        if let Some(user) = existing.get(code.as_str()) {
            if spec.matches(user) {
                journal(&conn, batch_id, code, "confirmed", "already on router")?;
                summary.already_present += 1;
            } else {
                journal(
                    &conn,
                    batch_id,
                    code,
                    "failed",
                    "a user with this name exists with different settings",
                )?;
                summary.failed += 1;
            }
            continue;
        }

        // 3. Journal before the write, then write, then read back.
        journal(&conn, batch_id, code, "executing", "sending to router")?;
        let unknown =
            |conn: &Connection, summary: &mut PushSummary, why: &str| -> Result<(), String> {
                journal(conn, batch_id, code, "unknown", why)?;
                summary.unknown += 1;
                summary.not_attempted = summary.total - index - 1;
                summary.stopped =
                    Some("Connection lost during a write. Run the push again to reconcile.".into());
                Ok(())
            };
        match transport.request("PUT", USERS, Some(&spec.body())) {
            Err(RouterError::Http { message, .. }) => {
                journal(
                    &conn,
                    batch_id,
                    code,
                    "failed",
                    &format!("router refused: {message}"),
                )?;
                summary.failed += 1;
            }
            Err(RouterError::Transport(_)) => {
                unknown(
                    &conn,
                    &mut summary,
                    "connection lost during write; router state unknown",
                )?;
                break;
            }
            Ok(_) => match transport.request("GET", &format!("{USERS}?name={code}"), None) {
                Ok(rows) => {
                    let found = rows
                        .as_array()
                        .and_then(|r| r.iter().find(|u| u["name"].as_str() == Some(code)));
                    match found {
                        Some(user) if spec.matches(user) => {
                            journal(&conn, batch_id, code, "confirmed", "verified by read-back")?;
                            summary.created += 1;
                        }
                        Some(_) => {
                            journal(
                                &conn,
                                batch_id,
                                code,
                                "failed",
                                "read-back differs from what was sent",
                            )?;
                            summary.failed += 1;
                        }
                        None => {
                            journal(
                                &conn,
                                batch_id,
                                code,
                                "failed",
                                "not found on router after write",
                            )?;
                            summary.failed += 1;
                        }
                    }
                }
                Err(RouterError::Http { message, .. }) => {
                    journal(
                        &conn,
                        batch_id,
                        code,
                        "unknown",
                        &format!("read-back refused: {message}"),
                    )?;
                    summary.unknown += 1;
                }
                Err(RouterError::Transport(_)) => {
                    unknown(&conn, &mut summary, "connection lost during read-back")?;
                    break;
                }
            },
        }
    }
    Ok(summary)
}

pub fn batch_status(path: &Path, batch_id: &str) -> Result<BatchRouterStatus, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    let mut statement = conn
        .prepare("SELECT state, COUNT(*) FROM router_operations WHERE batch_id = ?1 GROUP BY state")
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![batch_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut status = BatchRouterStatus::default();
    for row in rows {
        let (state, n) = row.map_err(|e| e.to_string())?;
        match state.as_str() {
            "confirmed" => status.confirmed = n,
            "failed" => status.failed = n,
            "unknown" => status.unknown = n,
            _ => status.executing = n,
        }
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::{create_plan, CreatePlanInput};
    use std::cell::{Cell, RefCell};

    /// A fake RouterOS REST server that can drop a response after applying the write.
    #[derive(Default)]
    struct Mock {
        users: RefCell<Vec<Value>>,
        profiles: RefCell<Vec<Value>>,
        writes: Cell<usize>,
        drop_response_at_write: Cell<Option<usize>>,
        wrong_profile: Cell<bool>,
    }

    impl RouterTransport for Mock {
        fn request(
            &self,
            method: &str,
            path: &str,
            body: Option<&Value>,
        ) -> Result<Value, RouterError> {
            let (route, query) = path.split_once('?').unwrap_or((path, ""));
            match (method, route) {
                ("GET", "/rest/system/identity") => Ok(json!({"name": "mock"})),
                ("GET", PROFILES) => Ok(Value::Array(self.profiles.borrow().clone())),
                ("PUT", PROFILES) => {
                    self.profiles.borrow_mut().push(body.unwrap().clone());
                    Ok(body.unwrap().clone())
                }
                ("GET", USERS) => {
                    let rows = self.users.borrow();
                    let wanted = query.strip_prefix("name=");
                    Ok(Value::Array(
                        rows.iter()
                            .filter(|u| wanted.is_none_or(|w| u["name"] == w))
                            .cloned()
                            .collect(),
                    ))
                }
                ("PUT", USERS) => {
                    let mut user = body.unwrap().clone();
                    if self
                        .users
                        .borrow()
                        .iter()
                        .any(|u| u["name"] == user["name"])
                    {
                        return Err(RouterError::Http {
                            status: 400,
                            message: "failure: already have such user".into(),
                        });
                    }
                    self.writes.set(self.writes.get() + 1);
                    // RouterOS normalises durations: 7d is printed back as 1w.
                    if let Some(days) = user["limit-uptime"]
                        .as_str()
                        .and_then(|s| s.strip_suffix('d'))
                    {
                        let days: i64 = days.parse().unwrap();
                        user["limit-uptime"] = json!(if days % 7 == 0 {
                            format!("{}w", days / 7)
                        } else {
                            format!("{days}d")
                        });
                    }
                    if self.wrong_profile.get() {
                        user["profile"] = json!("other");
                    }
                    self.users.borrow_mut().push(user.clone());
                    if self.drop_response_at_write.get() == Some(self.writes.get()) {
                        return Err(RouterError::Transport("timed out".into()));
                    }
                    Ok(user)
                }
                _ => panic!("unexpected request {method} {path}"),
            }
        }
    }

    fn setup(count: u16) -> (std::path::PathBuf, String) {
        let path = std::env::temp_dir().join(format!("ovd-push-{}.sqlite3", uuid::Uuid::new_v4()));
        crate::db::initialize(&path).unwrap();
        let plan = create_plan(
            &path,
            CreatePlanInput {
                name: "Standard 2GB".into(),
                plan_type: "standard".into(),
                duration_days: Some(7),
                download_limit_bytes: Some(2_000_000_000),
                upload_limit_bytes: Some(2_000_000_000),
                device_limit: 1,
                throttle_kbps: None,
            },
        )
        .unwrap();
        let batch = crate::vouchers::create_batch(&path, "Walk-in".into(), plan.id, count).unwrap();
        (path, batch.batch_id)
    }

    #[test]
    fn parses_routeros_durations() {
        assert_eq!(parse_ros_time("1w"), Some(604_800));
        assert_eq!(
            parse_ros_time("1w2d3h4m5s"),
            Some(604_800 + 172_800 + 10_800 + 245)
        );
        assert_eq!(parse_ros_time("00:30:00"), Some(1_800));
        assert_eq!(parse_ros_time("7x"), None);
    }

    #[test]
    fn pushes_creates_profile_verifies_and_is_idempotent() {
        let (path, batch) = setup(5);
        let router = Mock::default();
        let first = push_batch(&router, &path, &batch).unwrap();
        assert_eq!((first.created, first.failed, first.unknown), (5, 0, 0));
        assert_eq!(router.profiles.borrow()[0]["shared-users"], "1");
        assert_eq!(batch_status(&path, &batch).unwrap().confirmed, 5);

        let writes = router.writes.get();
        let second = push_batch(&router, &path, &batch).unwrap();
        assert_eq!((second.created, second.already_present), (0, 5));
        assert_eq!(router.writes.get(), writes, "rerun must not write again");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn lost_response_is_unknown_then_reconciled_without_duplicates() {
        let (path, batch) = setup(4);
        let router = Mock::default();
        router.drop_response_at_write.set(Some(2));
        let first = push_batch(&router, &path, &batch).unwrap();
        assert_eq!(
            (first.created, first.unknown, first.not_attempted),
            (1, 1, 2)
        );
        assert!(first.stopped.is_some());
        let status = batch_status(&path, &batch).unwrap();
        assert_eq!((status.confirmed, status.unknown), (1, 1));

        router.drop_response_at_write.set(None);
        let second = push_batch(&router, &path, &batch).unwrap();
        assert_eq!(
            (second.already_present, second.created, second.unknown),
            (2, 2, 0)
        );
        assert_eq!(router.users.borrow().len(), 4);
        assert_eq!(batch_status(&path, &batch).unwrap().confirmed, 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn existing_user_with_different_settings_is_a_failure_not_an_overwrite() {
        let (path, batch) = setup(2);
        let router = Mock::default();
        let code = load_batch(&path, &batch).unwrap().codes[0].clone();
        router
            .users
            .borrow_mut()
            .push(json!({"name": code, "profile": "vip", "password": "x"}));
        let summary = push_batch(&router, &path, &batch).unwrap();
        assert_eq!((summary.failed, summary.created), (1, 1));
        assert_eq!(
            router.users.borrow()[0]["password"],
            "x",
            "existing user untouched"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn readback_mismatch_is_reported_as_failed() {
        let (path, batch) = setup(2);
        let router = Mock::default();
        router.wrong_profile.set(true);
        let summary = push_batch(&router, &path, &batch).unwrap();
        assert_eq!((summary.created, summary.failed), (0, 2));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn journal_details_never_contain_voucher_codes() {
        let (path, batch) = setup(3);
        let router = Mock::default();
        router.drop_response_at_write.set(Some(1));
        push_batch(&router, &path, &batch).unwrap();
        let conn = Connection::open(&path).unwrap();
        let codes = load_batch(&path, &batch).unwrap().codes;
        let mut stmt = conn
            .prepare("SELECT detail FROM router_operations")
            .unwrap();
        for detail in stmt.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            let detail = detail.unwrap();
            assert!(
                codes.iter().all(|c| !detail.contains(c.as_str())),
                "{detail}"
            );
        }
        let _ = std::fs::remove_file(path);
    }
}
