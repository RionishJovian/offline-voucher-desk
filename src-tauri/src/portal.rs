//! HotSpot captive-portal page generator. Produces `login.html` for the router's HotSpot HTML
//! folder (RouterOS fills the `$(...)` variables) and a safe `preview.html` for design review.
//! Voucher codes: one field; the code is sent as both username and password (as the .rsc/push do).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PortalSettings {
    pub business: String,
    pub wifi_name: String,
    pub support: String,
    pub info_lines: Vec<String>,
    /// "en", "my" or "both"
    pub language: String,
}

impl Default for PortalSettings {
    fn default() -> Self {
        Self {
            business: "Guest Wi-Fi".into(),
            wifi_name: String::new(),
            support: String::new(),
            info_lines: vec![],
            language: "both".into(),
        }
    }
}

fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn validate(settings: &PortalSettings) -> Result<PortalSettings, String> {
    let s = PortalSettings {
        business: clean(&settings.business),
        wifi_name: clean(&settings.wifi_name),
        support: clean(&settings.support),
        info_lines: settings
            .info_lines
            .iter()
            .map(|l| clean(l))
            .filter(|l| !l.is_empty())
            .collect(),
        language: settings.language.clone(),
    };
    if s.business.is_empty() || s.business.chars().count() > 60 {
        return Err("Business name must be 1-60 characters.".into());
    }
    if s.wifi_name.chars().count() > 60 || s.support.chars().count() > 80 {
        return Err("Wi-Fi name (60) or support text (80) is too long.".into());
    }
    if s.info_lines.len() > 5 || s.info_lines.iter().any(|l| l.chars().count() > 120) {
        return Err("Use at most 5 information lines of up to 120 characters.".into());
    }
    if !matches!(s.language.as_str(), "en" | "my" | "both") {
        return Err("Language must be English, Burmese, or both.".into());
    }
    Ok(s)
}

/// User text goes into HTML that RouterOS also scans for `$(...)` variables, and into a template
/// that uses `@@` markers: neutralise markup, `$`, and `@`.
fn html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars().filter(|c| !c.is_control()) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '$' => out.push_str("&#36;"),
            '@' => out.push_str("&#64;"),
            _ => out.push(c),
        }
    }
    out
}

// Burmese strings follow the app's existing wording; have a native speaker review before use.
fn text(language: &str, en: &str, my: &str) -> String {
    match language {
        "en" => en.to_string(),
        "my" => my.to_string(),
        _ => format!("{en} / {my}"),
    }
}

/// Bundled background, embedded in login.html so the router needs no separate image file.
const BACKGROUND: &[u8] = include_bytes!("../assets/bg.jpg");

use base64::Engine;

const TEMPLATE: &str = r#"<!DOCTYPE html>
<!-- offline-voucher-desk -->
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>@@BUSINESS@@</title>
<style>
*{box-sizing:border-box;margin:0;padding:0;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,"Noto Sans Myanmar","Myanmar Text",Padauk,Helvetica,Arial,sans-serif}
body{background:#0f172a url('@@BG@@') center/cover no-repeat fixed;min-height:100vh;display:flex;align-items:center;justify-content:center;padding:20px;color:#f8fafc}
.card{background:rgba(15,23,42,.85);border:1px solid rgba(255,255,255,.1);border-radius:16px;padding:32px;width:100%;max-width:400px;box-shadow:0 20px 25px -5px rgba(0,0,0,.5);text-align:center}
.logo{font-size:24px;font-weight:800;color:#38bdf8;margin-bottom:8px;overflow-wrap:anywhere}
.subtitle{font-size:14px;color:#94a3b8;margin-bottom:24px;overflow-wrap:anywhere}
.input-group{text-align:left;margin-bottom:16px}
.input-group label{display:block;font-size:12px;font-weight:600;color:#94a3b8;margin-bottom:6px}
.input-group input{width:100%;padding:12px 16px;background:rgba(15,23,42,.6);border:1px solid rgba(255,255,255,.15);border-radius:8px;color:#fff;font-size:18px;letter-spacing:2px;text-transform:uppercase}
.input-group input:focus{outline:none;border-color:#38bdf8;box-shadow:0 0 0 3px rgba(56,189,248,.2)}
.btn{width:100%;padding:14px;background:#0284c7;border:none;border-radius:8px;color:#fff;font-size:16px;font-weight:600;cursor:pointer;margin-top:8px}
.btn:disabled{opacity:.6;cursor:not-allowed}
.info-box{margin-top:24px;padding-top:20px;border-top:1px solid rgba(255,255,255,.1);text-align:left;font-size:13px;color:#94a3b8}
.info-box p{margin-bottom:6px;overflow-wrap:anywhere}
.error{color:#f43f5e;font-size:13px;margin-bottom:16px;text-align:left;background:rgba(244,63,94,.1);padding:10px;border-radius:6px;border:1px solid rgba(244,63,94,.2)}
</style>
</head>
<body>
<div class="card">
@@NOTE@@<div class="logo">@@BUSINESS@@</div>
@@SUBTITLE@@
@@ERROR@@
<form name="login" action="@@ACTION@@" method="post"@@ONSUBMIT@@>
<input type="hidden" name="dst" value="@@DST@@" />
<input type="hidden" name="popup" value="true" />
<div class="input-group"><label for="username">@@LABEL@@</label>
<input type="text" id="username" name="username" placeholder="@@PLACEHOLDER@@" required autocomplete="off" autocapitalize="characters" spellcheck="false"></div>
<input type="hidden" name="password" id="password">
<button type="@@BTNTYPE@@" class="btn"@@BTNDISABLED@@>@@BUTTON@@</button>
</form>
@@INFO@@
</div>
@@SCRIPT@@
</body>
</html>
"#;

// RouterOS substitutes $(chap-id)/$(chap-challenge) per request; md5.js ships with the router.
const REAL_SCRIPT: &str = r#"$(if chap-id)<script src="md5.js"></script>$(endif)
<script>
function doLogin(){
  var input=document.getElementById('username');
  var code=input.value.trim().toUpperCase();
  if(!code){input.focus();return false;}
  input.value=code;
  var chapId='$(chap-id)';
  var password=code;
  if(chapId){
    if(typeof hexMD5!=='function'){window.alert('HotSpot CHAP helper md5.js is missing.');return false;}
    password=hexMD5(chapId+code+'$(chap-challenge)');
  }
  document.getElementById('password').value=password;
  return true;
}
</script>"#;

/// `preview == false`: the real `login.html` for the router. `true`: standalone design preview.
pub fn render(settings: &PortalSettings, preview: bool) -> Result<String, String> {
    let s = validate(settings)?;
    let l = s.language.as_str();
    let denied = text(l, "Access denied", "ဝင်ရောက်ခွင့် မရပါ");
    let subtitle = if s.wifi_name.is_empty() {
        String::new()
    } else {
        format!("<div class=\"subtitle\">{}</div>", html(&s.wifi_name))
    };
    let mut info = String::new();
    for line in &s.info_lines {
        info.push_str(&format!("<p>{}</p>\n", html(line)));
    }
    if !s.support.is_empty() {
        info.push_str(&format!(
            "<p><strong>{}:</strong> {}</p>\n",
            text(l, "Support", "အကူအညီ"),
            html(&s.support)
        ));
    }
    if !info.is_empty() {
        info = format!("<div class=\"info-box\">\n{info}</div>");
    }

    let bg = format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(BACKGROUND)
    );
    let page = TEMPLATE
        .replace("@@BG@@", &bg)
        .replace("@@NOTE@@", if preview { "<div class=\"subtitle\">Design preview only. Voucher login runs on the MikroTik.</div>\n" } else { "" })
        .replace("@@ERROR@@", &if preview { String::new() } else { format!("$(if error)\n<div class=\"error\"><strong>{denied}:</strong> $(error)</div>\n$(endif)") })
        .replace("@@ACTION@@", if preview { "#" } else { "$(link-login-only)" })
        .replace("@@DST@@", if preview { "#" } else { "$(link-orig)" })
        .replace("@@ONSUBMIT@@", if preview { "" } else { " onsubmit=\"return doLogin()\"" })
        .replace("@@BTNTYPE@@", if preview { "button" } else { "submit" })
        .replace("@@BTNDISABLED@@", if preview { " disabled" } else { "" })
        .replace("@@SCRIPT@@", if preview { "" } else { REAL_SCRIPT })
        .replace("@@LABEL@@", &text(l, "Voucher code", "Voucher ကုဒ်"))
        .replace("@@PLACEHOLDER@@", &text(l, "Enter your code", "ကုဒ်ထည့်ပါ"))
        .replace("@@BUTTON@@", &text(l, "Connect to the internet", "အင်တာနက် ချိတ်ဆက်ရန်"))
        // User-supplied text last; html() has removed every '@' so no marker can be forged.
        .replace("@@SUBTITLE@@", &subtitle)
        .replace("@@INFO@@", &info)
        .replace("@@BUSINESS@@", &html(&s.business));
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hostile() -> PortalSettings {
        PortalSettings {
            business: "<script>alert(1)</script> $(username) @@INFO@@ \"x\"".into(),
            wifi_name: "$(link-orig)".into(),
            support: "call <b>me</b> $(chap-id)".into(),
            info_lines: vec!["$(error) <img src=x onerror=1>".into()],
            language: "both".into(),
        }
    }

    #[test]
    fn real_login_has_the_router_hooks_exactly_once() {
        let page = render(&PortalSettings::default(), false).unwrap();
        for hook in [
            "action=\"$(link-login-only)\"",
            "value=\"$(link-orig)\"",
            "$(if error)",
            "src=\"md5.js\"",
            "$(chap-challenge)",
        ] {
            assert_eq!(page.matches(hook).count(), 1, "{hook}");
        }
        assert!(page.contains("toUpperCase()"));
        assert!(!page.contains("@@"), "unreplaced marker");
    }

    #[test]
    fn user_text_cannot_inject_markup_or_router_variables() {
        let page = render(&hostile(), false).unwrap();
        assert!(!page.contains("<script>alert"));
        assert!(!page.contains("<img src=x"));
        assert!(!page.contains("<b>me"));
        assert!(!page.contains("$(username)"));
        assert!(!page.contains("@@INFO@@"));
        // the only $(...) variables are the template's own
        for var in page.match_indices("$(").map(|(i, _)| &page[i..]) {
            assert!(
                [
                    "$(link-login-only)",
                    "$(link-orig)",
                    "$(if error)",
                    "$(error)",
                    "$(endif)",
                    "$(if chap-id)",
                    "$(chap-id)",
                    "$(chap-challenge)"
                ]
                .iter()
                .any(|ok| var.starts_with(ok)),
                "unexpected variable near {}",
                &var[..var.len().min(30)]
            );
        }
    }

    #[test]
    fn preview_never_talks_to_a_router() {
        let page = render(&hostile(), true).unwrap();
        assert!(!page.contains("$("));
        assert!(!page.contains("<script"));
        assert!(page.contains("disabled"));
    }

    #[test]
    fn language_and_validation() {
        let with = |f: fn(&mut PortalSettings)| {
            let mut s = PortalSettings::default();
            f(&mut s);
            s
        };
        let page = render(&with(|s| s.language = "my".into()), false).unwrap();
        assert!(page.contains("Voucher ကုဒ်") && !page.contains("Voucher code"));
        assert!(render(&PortalSettings::default(), false)
            .unwrap()
            .contains("Voucher code / Voucher ကုဒ်"));
        assert!(render(&with(|s| s.language = "fr".into()), false).is_err());
        assert!(render(&with(|s| s.business = " ".into()), false).is_err());
        assert!(render(&with(|s| s.info_lines = vec!["x".into(); 6]), false).is_err());
    }

    #[test]
    fn real_page_fits_router_upload_limit_and_embeds_background() {
        let page = render(
            &PortalSettings {
                business: "Shop".into(),
                language: "both".into(),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert!(page.len() < 61_000, "{}", page.len());
        assert!(
            page.contains("data:image/jpeg;base64,")
                && page.contains(crate::router::portal_upload::MARKER)
        );
    }
}
