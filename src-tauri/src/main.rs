#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod security;

use serde::Serialize;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

static TAB_COUNTER: AtomicUsize = AtomicUsize::new(1);

#[derive(Serialize)]
struct SecurityPosture {
    browser_name: &'static str,
    https_only: bool,
    doh_recommended: &'static str,
    site_isolation: bool,
    state_partitioning: bool,
    webrtc_ip_protection: bool,
    hardware_apis_blocked: bool,
    zero_telemetry: bool,
    companion_domain: &'static str,
}

#[tauri::command]
fn validate_url(input: String) -> Result<String, String> {
    security::sanitize_navigation_target(&input)
}

#[tauri::command]
fn open_hardened_tab(app: AppHandle, input: String, title: Option<String>) -> Result<String, String> {
    let trimmed = input.trim();
    let (safe_url, webview_url) = if trimmed.starts_with("player.html") {
        (trimmed.to_string(), WebviewUrl::App(trimmed.into()))
    } else {
        let s = security::sanitize_navigation_target(trimmed)?;
        let parsed = Url::parse(&s).map_err(|e| format!("Invalid URL: {e}"))?;
        (s, WebviewUrl::External(parsed))
    };
    let id = TAB_COUNTER.fetch_add(1, Ordering::SeqCst);
    let label = format!("hart-tab-{id}");
    let win_title = title.unwrap_or_else(|| format!("Hart Avenue — {safe_url}"));

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.set_focus();
        return Ok(safe_url);
    }

    WebviewWindowBuilder::new(&app, label, webview_url)
        .title(win_title)
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .inner_size(1240.0, 820.0)
        .center()
        .disable_drag_drop_handler()
        .build()
        .map_err(|e| format!("Failed to launch isolated tab: {e}"))?;

    Ok(safe_url)
}

#[tauri::command]
fn get_security_posture() -> SecurityPosture {
    SecurityPosture {
        browser_name: "Hart Avenue",
        https_only: true,
        doh_recommended: "Quad9 (9.9.9.9) / Mullvad DoH",
        site_isolation: true,
        state_partitioning: true,
        webrtc_ip_protection: true,
        hardware_apis_blocked: true,
        zero_telemetry: true,
        companion_domain: "https://gameradiodb.com",
    }
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://music.youtube.com/") {
        return Err("Only YouTube Music HTTPS URLs are permitted for external launch.".into());
    }
    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open").arg(&url).spawn().map(|_| std::process::ExitStatus::default());
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&url).spawn().map(|_| std::process::ExitStatus::default());
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn().map(|_| std::process::ExitStatus::default());

    status.map_err(|e| e.to_string()).and_then(|s| {
        if s.success() { Ok(()) } else { Err("Failed to launch system browser".into()) }
    })
}

fn main() {
    #[cfg(target_os = "linux")]
    {
        if std::env::var("WEBKIT_DISABLE_COMPOSITING_MODE").is_err() {
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        if std::env::var("LIBGL_ALWAYS_SOFTWARE").is_err() {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
        std::env::set_var("GDK_BACKEND", "x11");
        }
        }
    }
    security::apply_process_hardening();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            validate_url,
            open_hardened_tab,
            get_security_posture, open_external_url])
        .run(tauri::generate_context!())
        .expect("error while running Hart Avenue");
}
