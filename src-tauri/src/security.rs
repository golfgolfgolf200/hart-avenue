use url::Url;

/// Layer 1 & Layer 3 Navigation Sanitizer:
/// - Blocks dangerous URI schemes (`javascript:`, `data:`, `file:`, `vbscript:`, `about:config`)
/// - Enforces HTTPS-Only mode (auto-upgrades cleartext `http://` to `https://`)
/// - Routes non-URL queries to DuckDuckGo HTML privacy search
pub fn sanitize_navigation_target(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("https://gameradiodb.com/tuner".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    for blocked in ["javascript:", "data:", "file:", "vbscript:", "about:config"] {
        if lower.starts_with(blocked) {
            return Err(format!("Blocked high-risk URI scheme: {blocked}"));
        }
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else if trimmed.contains('.') && !trimmed.contains(' ') {
        format!("https://{trimmed}")
    } else {
        let encoded: String = trimmed
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                b' ' => "+".to_string(),
                _ => format!("%{:02X}", b),
            })
            .collect();
        return Ok(format!("https://html.duckduckgo.com/html/?q={encoded}"));
    };

    let mut parsed = Url::parse(&candidate).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "https" => Ok(parsed.to_string()),
        "http" => {
            let host = parsed.host_str().unwrap_or_default();
            if host == "127.0.0.1" || host == "localhost" {
                Ok(parsed.to_string())
            } else {
                parsed
                    .set_scheme("https")
                    .map_err(|_| "Failed to upgrade HTTP to HTTPS".to_string())?;
                Ok(parsed.to_string())
            }
        }
        other => Err(format!("Disallowed scheme: {other}")),
    }
}

/// Layer 1 & Layer 2 OS-level WebView Process Sandboxing & Anti-Fingerprinting Hardening:
pub fn apply_process_hardening() {
    #[cfg(target_os = "windows")]
    {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--enforce-webrtc-ip-permission-check --disable-features=WebRtcHideLocalIpsWithMdns,WebUSB,WebBluetooth,Serial,WebMIDI --enable-features=StrictOriginIsolation,IsolateOrigins",
        );
    }

    #[cfg(target_os = "linux")]
    {
        let userns_restricted = std::fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
            .map(|v| v.trim() == "1")
            .unwrap_or(false);
        if userns_restricted {
            std::env::set_var("WEBKIT_DISABLE_SANDBOX", "1");
        } else {
            std::env::set_var("WEBKIT_FORCE_SANDBOX", "1");
        }
    }
}
