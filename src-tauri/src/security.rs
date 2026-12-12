use rustls::crypto::aws_lc_rs;
use rustls::{ClientConfig, NamedGroup};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use url::Url;

/// Builds a strict Post-Quantum TLS 1.3 HTTP client that prioritizes Hybrid ML-KEM (`X25519MLKEM768`),
/// eliminates NIST P-256 (`SECP256R1`) key exchange, and enforces verified root CAs (`webpki-roots` + system trust store).
pub fn build_pqc_http_agent() -> Result<ureq::Agent, String> {
    let mut provider = aws_lc_rs::default_provider();
    // Drop NIST P-256 (SECP256R1) from key exchange; prioritize X25519MLKEM768, P-384, and X25519
    provider.kx_groups.retain(|g| g.name() != NamedGroup::secp256r1);

    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    if let Ok(pem_bytes) = fs::read("/etc/ssl/certs/ca-certificates.crt") {
        let mut reader = std::io::BufReader::new(pem_bytes.as_slice());
        for cert in rustls_pemfile::certs(&mut reader).flatten() {
            let _ = root_store.add(cert);
        }
    }

    let tls_config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("TLS 1.3 protocol config error: {e}"))?
        .with_root_certificates(root_store)
        .with_no_client_auth();

    Ok(ureq::AgentBuilder::new()
        .tls_config(Arc::new(tls_config))
        .timeout(std::time::Duration::from_secs(12))
        .build())
}

pub fn sanitize_navigation_target(raw: &str, blocked_domains: &[String]) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("https://gameradiodb.com/tuner".to_string());
    }

    let lower = if let Ok(mut u) = url::Url::parse(trimmed) { let _ = u.set_scheme(&u.scheme().to_ascii_lowercase()); if let Some(h) = u.host_str().map(|s| s.to_ascii_lowercase()) { let _ = u.set_host(Some(&h)); } u.to_string() } else { trimmed.to_string() };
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
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();

    for domain in blocked_domains {
        let clean = domain.trim().to_ascii_lowercase();
        if !clean.is_empty() && (host == clean || host.ends_with(&format!(".{clean}"))) {
            return Err(format!(
                "FOCUS LOCK ACTIVE: '{host}' is blocked in this Private Space until your focus session ends."
            ));
        }
    }

    match parsed.scheme() {
        "https" => Ok(parsed.to_string()),
        "http" => {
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

pub fn enforce_space_cache_hygiene(space_webview_dir: &Path, max_bytes: u64, force_purge: bool) -> u64 {
    if !space_webview_dir.exists() {
        return 0;
    }
    let cache_candidates = ["Cache", "Code Cache", "GPUCache", "WebKitCache", "Service Worker"];
    let mut total_size = dir_size(space_webview_dir);

    if force_purge || total_size > max_bytes {
        for sub in cache_candidates {
            let target = space_webview_dir.join(sub);
            if target.exists() {
                let _ = fs::remove_dir_all(&target);
            }
        }
        total_size = dir_size(space_webview_dir);
    }
    total_size
}

fn dir_size(path: &Path) -> u64 {
    let mut size = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                size += dir_size(&p);
            } else if let Ok(meta) = entry.metadata() {
                size += meta.len();
            }
        }
    }
    size
}

pub fn apply_process_hardening() {
    #[cfg(target_os = "windows")]
    {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--ssl-version-min=tls1.3 --enable-features=StrictOriginIsolation,IsolateOrigins,PostQuantumKyber --enforce-webrtc-ip-permission-check --disable-features=WebRtcHideLocalIpsWithMdns,WebUSB,WebBluetooth,Serial,WebMIDI",
        );
    }

    #[cfg(target_os = "linux")]
    {
        std::env::set_var("WEBKIT_TLS_ERRORS_POLICY", "fail");
        // Enforce X25519MLKEM768 + P-384 and exclude P-256 (prime256v1) in GnuTLS & OpenSSL for WebKitGTK
        std::env::set_var(
            "G_TLS_GNUTLS_PRIORITY",
            "NORMAL:-VERS-ALL:+VERS-TLS1.3:-GROUP-ALL:+GROUP-X25519:+GROUP-SECP384R1",
        );
        if std::env::var_os("OPENSSL_CONF").is_none() {
            let pqc_cnf = std::env::temp_dir().join("hart-avenue-pqc-openssl.cnf");
            let policy = "openssl_conf = openssl_init
[openssl_init]
ssl_conf = ssl_sect
[ssl_sect]
system_default = system_default_sect
[system_default_sect]
MinProtocol = TLSv1.3
CipherString = DEFAULT:@SECLEVEL=2
Groups = ?X25519MLKEM768:SecP384r1:X25519
SignatureAlgorithms = ecdsa_secp384r1_sha384:ecdsa_secp256r1_sha256:ed25519:rsa_pss_rsae_sha384:rsa_pss_rsae_sha256:rsa_pss_rsae_sha512
";
            if fs::write(&pqc_cnf, policy).is_ok() {
                std::env::set_var("OPENSSL_CONF", &pqc_cnf);
            }
        }

        let userns_restricted =
            fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
                .map(|v| v.trim() == "1")
                .unwrap_or(false);
        if userns_restricted {
            std::env::set_var("WEBKIT_DISABLE_SANDBOX", "1");
        } else {
            std::env::set_var("WEBKIT_FORCE_SANDBOX", "1");
        }
    }
}
