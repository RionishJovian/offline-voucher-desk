use super::{pin, RouterError, RouterTransport};
use base64::Engine;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

/// RouterOS REST API (RouterOS 7.1+) over HTTPS with a pinned certificate and HTTP Basic auth.
pub struct RestTransport {
    agent: ureq::Agent,
    base: String,
    authorization: String,
}

/// host or host:port, letters/digits/dots/dashes only (no URL injection).
fn valid_host(host: &str) -> bool {
    let (name, port) = match host.rsplit_once(':') {
        Some((n, p)) => (n, Some(p)),
        None => (host, None),
    };
    !name.is_empty()
        && name.len() <= 253
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && port.is_none_or(|p| p.parse::<u16>().is_ok())
}

impl RestTransport {
    pub fn new(
        host: &str,
        username: &str,
        password: &str,
        fingerprint: &str,
    ) -> Result<Self, String> {
        if !valid_host(host) {
            return Err("Router address must be a host name or IP, optionally with :port.".into());
        }
        if username.is_empty() || password.is_empty() {
            return Err("Enter the router username and password.".into());
        }
        let pin = pin::parse_fingerprint(fingerprint)?;
        let credentials =
            base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
        Ok(Self {
            agent: pin::pinned_agent(pin, Duration::from_secs(30))?,
            base: format!("https://{host}"),
            authorization: format!("Basic {credentials}"),
        })
    }
}

impl RouterTransport for RestTransport {
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, RouterError> {
        let request = self
            .agent
            .request(method, &format!("{}{}", self.base, path))
            .set("Authorization", &self.authorization)
            .set("Accept", "application/json");
        let result = match body {
            Some(json) => request.send_json(json),
            None => request.call(),
        };
        match result {
            Ok(response) => {
                let mut text = String::new();
                response
                    .into_reader()
                    .take(16 * 1024 * 1024)
                    .read_to_string(&mut text)
                    .map_err(|e| RouterError::Transport(e.to_string()))?;
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                serde_json::from_str(&text)
                    .map_err(|_| RouterError::Transport("unreadable reply".into()))
            }
            Err(ureq::Error::Status(status, response)) => {
                let detail: Value = response.into_json().unwrap_or(Value::Null);
                let message = detail["detail"]
                    .as_str()
                    .or(detail["message"].as_str())
                    .unwrap_or("request failed")
                    .to_string();
                Err(RouterError::Http { status, message })
            }
            // ureq transport errors never include the Authorization header.
            Err(ureq::Error::Transport(t)) => Err(RouterError::Transport(t.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_transport_talks_to_pinned_tls_server_and_refuses_wrong_pin() {
        let (addr, fp) = pin::tests::tls_test_server(r#"[{"name":"RB"}]"#);
        let hex: String = fp.iter().map(|b| format!("{b:02X}")).collect();
        let ok = RestTransport::new(&addr, "admin", "secret", &hex).unwrap();
        let value = ok.request("GET", "/rest/system/identity", None).unwrap();
        assert_eq!(value[0]["name"], "RB");

        let bad = RestTransport::new(&addr, "admin", "secret", &"00".repeat(32)).unwrap();
        let error = bad
            .request("GET", "/rest/system/identity", None)
            .unwrap_err();
        assert!(matches!(error, RouterError::Transport(_)));
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn rejects_unsafe_hosts() {
        for host in ["", "a/b", "evil.com/@x", "a b", "host:99999", "h?x"] {
            assert!(
                RestTransport::new(host, "u", "p", &"aa".repeat(32)).is_err(),
                "{host}"
            );
        }
        assert!(RestTransport::new("192.168.88.1:443", "u", "p", &"aa".repeat(32)).is_ok());
    }
}
