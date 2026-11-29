#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod security;

use serde::Serialize;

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

fn main() {
    security::apply_process_hardening();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![validate_url, get_security_posture])
        .run(tauri::generate_context!())
        .expect("error while running Hart Avenue");
}
