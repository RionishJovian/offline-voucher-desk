//! Creates a HotSpot server on one router interface: address, pool, DHCP, profile, server and an
//! optional masquerade rule. `plan` only reads the router; `apply` writes the same plan and, if a
//! step is refused, deletes what this run created. A dropped connection is not rolled back
//! because the router's state is unknown. Every object is tagged with `COMMENT`.
use super::{RouterError, RouterTransport};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::Ipv4Addr;

const COMMENT: &str = "offline-voucher-desk";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupInput {
    pub name: String,
    pub interface: String,
    /// Router address on the hotspot network, e.g. "10.5.50.1/24". Must be the first host.
    pub gateway_cidr: String,
    pub dns_servers: String,
    pub masquerade: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub description: String,
    pub path: String,
    pub body: Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub created: usize,
    pub rolled_back: usize,
    pub error: Option<String>,
}

fn ident(s: &str, what: &str) -> Result<(), String> {
    let ok = !s.is_empty()
        && s.len() <= 30
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    ok.then_some(()).ok_or(format!(
        "{what} must be 1-30 letters, digits, '-', '_' or '.'"
    ))
}

/// (network, broadcast, gateway, prefix) for an IPv4 CIDR.
fn parse_cidr(cidr: &str) -> Result<(u32, u32, u32, u32), String> {
    let (ip, prefix) = cidr
        .split_once('/')
        .ok_or("Gateway must look like 10.5.50.1/24")?;
    let ip: Ipv4Addr = ip
        .parse()
        .map_err(|_| "Gateway is not a valid IPv4 address")?;
    let prefix: u32 = prefix
        .parse()
        .map_err(|_| "Gateway prefix is not a number")?;
    if !(16..=29).contains(&prefix) {
        return Err("Prefix must be between /16 and /29".into());
    }
    let mask = u32::MAX << (32 - prefix);
    let gw = u32::from(ip);
    let net = gw & mask;
    if gw != net + 1 {
        return Err(
            "Gateway must be the first host of its network (for example 10.5.50.1/24)".into(),
        );
    }
    Ok((net, net | !mask, gw, prefix))
}

fn list(t: &dyn RouterTransport, path: &str) -> Result<Vec<Value>, String> {
    let r = t
        .request("GET", path, None)
        .map_err(|e| format!("Could not read {path}: {e}"))?;
    Ok(r.as_array().cloned().unwrap_or_default())
}

fn taken(rows: &[Value], name: &str) -> bool {
    rows.iter().any(|r| r["name"].as_str() == Some(name))
}

pub fn plan(t: &dyn RouterTransport, i: &SetupInput) -> Result<Vec<Step>, String> {
    ident(&i.name, "Name")?;
    ident(&i.interface, "Interface")?;
    let (net, bcast, gw, prefix) = parse_cidr(&i.gateway_cidr)?;
    let dns: Vec<&str> = i
        .dns_servers
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if dns.is_empty() || dns.iter().any(|d| d.parse::<Ipv4Addr>().is_err()) {
        return Err("DNS servers must be IPv4 addresses separated by commas".into());
    }
    let ip = |n: u32| Ipv4Addr::from(n).to_string();
    let network = format!("{}/{prefix}", ip(net));

    if !list(t, "/rest/interface")?
        .iter()
        .any(|r| r["name"].as_str() == Some(&i.interface))
    {
        return Err(format!(
            "Interface '{}' does not exist on the router",
            i.interface
        ));
    }
    if list(t, "/rest/ip/hotspot")?
        .iter()
        .any(|r| r["interface"].as_str() == Some(&i.interface))
    {
        return Err(format!(
            "A HotSpot server already exists on '{}'",
            i.interface
        ));
    }
    for a in list(t, "/rest/ip/address")? {
        let Some((ea, ep)) = a["address"].as_str().and_then(|s| s.split_once('/')) else {
            continue;
        };
        let (Ok(ea), Ok(ep)) = (ea.parse::<Ipv4Addr>(), ep.parse::<u32>()) else {
            continue;
        };
        if !(1..=32).contains(&ep) {
            continue;
        }
        let emask = u32::MAX << (32 - ep);
        let (en, eb) = (u32::from(ea) & emask, u32::from(ea) & emask | !emask);
        if en <= bcast && net <= eb {
            return Err(format!(
                "{} overlaps the router's existing network {ea}/{ep}",
                i.gateway_cidr
            ));
        }
    }
    let (pool, dhcp, profile) = (
        format!("{}-pool", i.name),
        format!("{}-dhcp", i.name),
        format!("{}-profile", i.name),
    );
    for (path, name) in [
        ("/rest/ip/pool", &pool),
        ("/rest/ip/dhcp-server", &dhcp),
        ("/rest/ip/hotspot/profile", &profile),
        ("/rest/ip/hotspot", &i.name),
    ] {
        if taken(&list(t, path)?, name) {
            return Err(format!(
                "'{name}' already exists at {path}; choose another name"
            ));
        }
    }

    let mut steps = vec![
        Step {
            description: format!("Give {} the address {}", i.interface, i.gateway_cidr),
            path: "/rest/ip/address".into(),
            body: json!({"address": i.gateway_cidr, "interface": i.interface, "comment": COMMENT}),
        },
        Step {
            description: format!("Address pool {} - {}", ip(net + 2), ip(bcast - 1)),
            path: "/rest/ip/pool".into(),
            body: json!({"name": pool, "ranges": format!("{}-{}", ip(net + 2), ip(bcast - 1)), "comment": COMMENT}),
        },
        Step {
            description: format!("DHCP network {network}"),
            path: "/rest/ip/dhcp-server/network".into(),
            body: json!({"address": network, "gateway": ip(gw), "dns-server": dns.join(","), "comment": COMMENT}),
        },
        Step {
            description: format!("DHCP server on {}", i.interface),
            path: "/rest/ip/dhcp-server".into(),
            body: json!({"name": dhcp, "interface": i.interface, "address-pool": pool, "disabled": "no", "comment": COMMENT}),
        },
        Step {
            description: "HotSpot profile (CHAP login, standard 'hotspot' page folder)".into(),
            path: "/rest/ip/hotspot/profile".into(),
            body: json!({"name": profile, "hotspot-address": ip(gw), "html-directory": "hotspot", "login-by": "http-chap", "comment": COMMENT}),
        },
        Step {
            description: format!("HotSpot server on {}", i.interface),
            path: "/rest/ip/hotspot".into(),
            body: json!({"name": i.name, "interface": i.interface, "address-pool": pool, "profile": profile, "disabled": "no", "comment": COMMENT}),
        },
    ];
    if i.masquerade {
        steps.push(Step { description: format!("Masquerade internet traffic from {network}"), path: "/rest/ip/firewall/nat".into(),
            body: json!({"chain": "srcnat", "action": "masquerade", "src-address": network, "comment": COMMENT}) });
    }
    Ok(steps)
}

pub fn apply(t: &dyn RouterTransport, i: &SetupInput) -> Result<ApplyResult, String> {
    let steps = plan(t, i)?;
    let mut made: Vec<String> = vec![];
    for s in &steps {
        match t.request("PUT", &s.path, Some(&s.body)) {
            Ok(r) => match r[".id"].as_str() {
                Some(id) => made.push(format!("{}/{id}", s.path)),
                None => {
                    return Ok(ApplyResult {
                        created: made.len(),
                        rolled_back: 0,
                        error: Some(format!(
                            "'{}' replied without an id; check the router before retrying",
                            s.description
                        )),
                    })
                }
            },
            Err(e @ RouterError::Transport(_)) => {
                return Ok(ApplyResult {
                    created: made.len(),
                    rolled_back: 0,
                    error: Some(format!(
                        "{e}. State unknown: check the router (items are tagged '{COMMENT}')."
                    )),
                });
            }
            Err(e) => {
                let mut back = 0;
                for p in made.iter().rev() {
                    if t.request("DELETE", p, None).is_ok() {
                        back += 1;
                    }
                }
                let leftover = made.len() - back;
                return Ok(ApplyResult {
                    created: 0,
                    rolled_back: back,
                    error: Some(format!(
                        "'{}' failed: {e}.{}",
                        s.description,
                        if leftover > 0 {
                            format!(" {leftover} item(s) could not be removed; delete those tagged '{COMMENT}'.")
                        } else {
                            " Everything this run created was removed.".into()
                        }
                    )),
                });
            }
        }
    }
    Ok(ApplyResult {
        created: made.len(),
        rolled_back: 0,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Mock {
        existing: RefCell<Vec<(String, Value)>>,
        fail_path: Option<&'static str>,
        n: RefCell<u32>,
    }
    impl RouterTransport for Mock {
        fn request(&self, m: &str, p: &str, b: Option<&Value>) -> Result<Value, RouterError> {
            let mut ex = self.existing.borrow_mut();
            match m {
                "GET" => Ok(Value::Array(
                    ex.iter()
                        .filter(|(path, _)| path == p)
                        .map(|(_, v)| v.clone())
                        .collect(),
                )),
                "PUT" => {
                    if self.fail_path == Some(p) {
                        return Err(RouterError::Http {
                            status: 400,
                            message: "boom".into(),
                        });
                    }
                    *self.n.borrow_mut() += 1;
                    let mut v = b.unwrap().clone();
                    v[".id"] = json!(format!("*{}", self.n.borrow()));
                    ex.push((p.into(), v.clone()));
                    Ok(v)
                }
                _ => {
                    let before = ex.len();
                    ex.retain(|(path, v)| {
                        format!("{path}/{}", v[".id"].as_str().unwrap_or("")) != p
                    });
                    if ex.len() == before {
                        Err(RouterError::Http {
                            status: 404,
                            message: p.into(),
                        })
                    } else {
                        Ok(json!({}))
                    }
                }
            }
        }
    }
    fn router(extra: Vec<(String, Value)>) -> Mock {
        let m = Mock::default();
        m.existing
            .borrow_mut()
            .push(("/rest/interface".into(), json!({"name":"bridge-lan"})));
        m.existing.borrow_mut().push((
            "/rest/ip/address".into(),
            json!({"address":"192.168.88.1/24"}),
        ));
        m.existing.borrow_mut().extend(extra);
        m
    }
    fn input() -> SetupInput {
        SetupInput {
            name: "ovd".into(),
            interface: "bridge-lan".into(),
            gateway_cidr: "10.5.50.1/24".into(),
            dns_servers: "1.1.1.1, 8.8.8.8".into(),
            masquerade: true,
        }
    }

    #[test]
    fn plans_and_applies_all_steps() {
        let r = router(vec![]);
        let steps = plan(&r, &input()).unwrap();
        assert_eq!(steps.len(), 7);
        assert_eq!(steps[1].body["ranges"], "10.5.50.2-10.5.50.254");
        let res = apply(&r, &input()).unwrap();
        assert_eq!((res.created, res.error), (7, None));
        // A second run is refused instead of duplicating.
        assert!(plan(&r, &input()).unwrap_err().contains("already exists"));
    }
    #[test]
    fn failure_rolls_back_everything_created() {
        let mut r = router(vec![]);
        r.fail_path = Some("/rest/ip/hotspot");
        let res = apply(&r, &input()).unwrap();
        assert!(res.error.unwrap().contains("removed"));
        assert_eq!(res.rolled_back, 5);
        assert_eq!(r.existing.borrow().len(), 2); // only the two pre-existing rows remain
    }
    #[test]
    fn refuses_bad_or_conflicting_input() {
        let r = router(vec![(
            "/rest/ip/hotspot".into(),
            json!({"interface":"bridge-lan","name":"x"}),
        )]);
        assert!(plan(&r, &input())
            .unwrap_err()
            .contains("already exists on"));
        let r = router(vec![]);
        for (cidr, msg) in [
            ("192.168.88.1/24", "overlaps"),
            ("10.5.50.5/24", "first host"),
            ("10.5.50.1/30", "between"),
            ("nope", "10.5.50.1/24"),
        ] {
            assert!(
                plan(
                    &r,
                    &SetupInput {
                        gateway_cidr: cidr.into(),
                        ..input()
                    }
                )
                .unwrap_err()
                .contains(msg),
                "{cidr}"
            );
        }
        assert!(plan(
            &r,
            &SetupInput {
                interface: "ether9".into(),
                ..input()
            }
        )
        .unwrap_err()
        .contains("does not exist"));
        assert!(plan(
            &r,
            &SetupInput {
                dns_servers: "x".into(),
                ..input()
            }
        )
        .is_err());
        assert!(plan(
            &r,
            &SetupInput {
                name: "a b".into(),
                ..input()
            }
        )
        .is_err());
    }
}
