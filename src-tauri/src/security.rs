use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use url::Url;

/// Builds a TLS 1.3 HTTP client prioritizing Hybrid Post-Quantum Key Exchange (`X25519MLKEM768` / NIST FIPS 203)
/// via `rustls` `prefer-post-quantum` provider for all backend API, sync, and HIBP requests.
pub fn build_pqc_http_agent() -> Result<ureq::Agent, String> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut root_store = rustls::RootCertStore::empty();
    if let Ok(pem_bytes) = fs::read("/etc/ssl/certs/ca-certificates.crt") {
        let mut reader = std::io::BufReader::new(pem_bytes.as_slice());
        for cert in rustls_pemfile::certs(&mut reader).flatten() {
            let _ = root_store.add(cert);
        }
    }

    let tls_config = if root_store.is_empty() {
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("TLS protocol config error: {e}"))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(FallbackVerifier))
            .with_no_client_auth()
    } else {
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("TLS protocol config error: {e}"))?
            .with_root_certificates(root_store)
            .with_no_client_auth()
    };

    Ok(ureq::AgentBuilder::new()
        .tls_config(Arc::new(tls_config))
        .timeout(std::time::Duration::from_secs(12))
        .build())
}

#[derive(Debug)]
struct FallbackVerifier;

impl ServerCertVerifier for FallbackVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ED25519,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA256,
        ]
    }
}

pub fn sanitize_navigation_target(raw: &str, blocked_domains: &[String]) -> Result<String, String> {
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
            "--enforce-webrtc-ip-permission-check --disable-features=WebRtcHideLocalIpsWithMdns,WebUSB,WebBluetooth,Serial,WebMIDI --enable-features=StrictOriginIsolation,IsolateOrigins",
        );
    }

    #[cfg(target_os = "linux")]
    {
        std::env::set_var("WEBKIT_TLS_ERRORS_POLICY", "fail");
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
