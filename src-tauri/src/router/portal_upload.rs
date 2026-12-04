use super::{RouterError, RouterTransport};
use serde_json::{json, Value};

pub const MARKER: &str = "<!-- offline-voucher-desk -->";
/// RouterOS `/file` `contents` accepts just under 60 KiB.
const MAX_BYTES: usize = 61_000;

#[derive(Debug)]
pub struct Uploaded {
    pub path: String,
    /// Previous login.html, when it was not one of ours: the caller must keep it.
    pub previous: Option<String>,
}

fn err(prefix: &str, e: RouterError) -> String {
    format!("{prefix}: {e}")
}

/// Overwrites the router's existing `<html-directory>/login.html` and reads it back.
/// It never creates the file: run the router's HotSpot setup first so the directory exists.
pub fn upload_login(t: &dyn RouterTransport, html: &str) -> Result<Uploaded, String> {
    if html.len() > MAX_BYTES {
        return Err(format!(
            "Login page is {} bytes; the router accepts about 60 KB.",
            html.len()
        ));
    }
    if !html.contains(MARKER) {
        return Err("Refusing to upload a page without the app marker.".into());
    }
    let profiles = t
        .request("GET", "/rest/ip/hotspot/profile", None)
        .map_err(|e| err("Could not read HotSpot profiles", e))?;
    let dir = profiles
        .as_array()
        .and_then(|rows| rows.iter().find_map(|p| p["html-directory"].as_str()))
        .filter(|d| !d.is_empty() && !d.contains(".."))
        .unwrap_or("hotspot")
        .trim_end_matches('/')
        .to_string();
    let path = format!("{dir}/login.html");

    let files = t
        .request("GET", "/rest/file", None)
        .map_err(|e| err("Could not list router files", e))?;
    let file = files
        .as_array()
        .and_then(|rows| rows.iter().find(|f| f["name"].as_str() == Some(&path)))
        .ok_or_else(|| {
            format!(
                "{path} not found on the router. Run the router's HotSpot setup first, then retry."
            )
        })?;
    let id = file[".id"]
        .as_str()
        .ok_or("Router returned a file without an id")?
        .to_string();

    let current = t
        .request("GET", &format!("/rest/file/{id}"), None)
        .map_err(|e| err("Could not read the current login page", e))?;
    let old = current["contents"].as_str().unwrap_or("").to_string();
    let previous = (!old.contains(MARKER)).then_some(old);

    t.request(
        "PATCH",
        &format!("/rest/file/{id}"),
        Some(&json!({"contents": html})),
    )
    .map_err(|e| err("Upload failed", e))?;
    let back: Value = t
        .request("GET", &format!("/rest/file/{id}"), None)
        .map_err(|e| err("Could not read back the uploaded page", e))?;
    if back["contents"].as_str() != Some(html) {
        return Err(
            "The router stored different content than was sent. Check the file on the router."
                .into(),
        );
    }
    Ok(Uploaded { path, previous })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Mock {
        contents: RefCell<String>,
        truncate: bool,
        has_file: bool,
    }
    impl RouterTransport for Mock {
        fn request(&self, m: &str, p: &str, b: Option<&Value>) -> Result<Value, RouterError> {
            Ok(match (m, p) {
                ("GET", "/rest/ip/hotspot/profile") => {
                    json!([{"name":"default","html-directory":"hotspot"}])
                }
                ("GET", "/rest/file") if self.has_file => {
                    json!([{".id":"*1","name":"hotspot/login.html"}])
                }
                ("GET", "/rest/file") => json!([]),
                ("GET", "/rest/file/*1") => json!({"contents": *self.contents.borrow()}),
                ("PATCH", "/rest/file/*1") => {
                    let c = b.unwrap()["contents"].as_str().unwrap();
                    *self.contents.borrow_mut() = if self.truncate {
                        c[..c.len() / 2].into()
                    } else {
                        c.into()
                    };
                    json!({})
                }
                _ => {
                    return Err(RouterError::Http {
                        status: 404,
                        message: format!("{m} {p}"),
                    })
                }
            })
        }
    }
    fn page() -> String {
        format!("{MARKER}<html>x</html>")
    }

    #[test]
    fn uploads_and_keeps_foreign_page_as_backup() {
        let r = Mock {
            contents: RefCell::new("<html>original</html>".into()),
            truncate: false,
            has_file: true,
        };
        let up = upload_login(&r, &page()).unwrap();
        assert_eq!(up.path, "hotspot/login.html");
        assert_eq!(up.previous.as_deref(), Some("<html>original</html>"));
        assert_eq!(*r.contents.borrow(), page());
    }
    #[test]
    fn own_previous_page_is_not_a_backup() {
        let r = Mock {
            contents: RefCell::new(page()),
            truncate: false,
            has_file: true,
        };
        assert!(upload_login(&r, &page()).unwrap().previous.is_none());
    }
    #[test]
    fn missing_file_and_bad_readback_fail() {
        let r = Mock {
            contents: RefCell::new(String::new()),
            truncate: false,
            has_file: false,
        };
        assert!(upload_login(&r, &page()).unwrap_err().contains("not found"));
        let r = Mock {
            contents: RefCell::new("x".into()),
            truncate: true,
            has_file: true,
        };
        assert!(upload_login(&r, &page())
            .unwrap_err()
            .contains("different content"));
    }
    #[test]
    fn oversize_or_unmarked_is_refused() {
        let r = Mock {
            contents: RefCell::new(String::new()),
            truncate: false,
            has_file: true,
        };
        assert!(upload_login(&r, &"a".repeat(70_000)).is_err());
        assert!(upload_login(&r, "<html></html>").is_err());
    }
}
