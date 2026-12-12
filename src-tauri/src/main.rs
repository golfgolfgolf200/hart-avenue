#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod antivenom;
mod security;
mod semantic;
mod vault;

use antivenom::{AddressInspection, TrustedAddress};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::RwLock;
use tauri::{AppHandle, Manager, State, Url, WebviewUrl, WebviewWindowBuilder};
use vault::{
    EncryptedVaultFile, GamerPinboard, GridSheet, SpaceMeta, UnlockedSpaceState, VaultLoginItem,
    VaultPayload, WriteDocument,
};

static TAB_COUNTER: AtomicUsize = AtomicUsize::new(1);
const MAX_SPACE_CACHE_BYTES: u64 = 250 * 1024 * 1024; // 250 MB SSD protection cap

struct AppState {
    active_space: RwLock<Option<UnlockedSpaceState>>,
}

#[derive(Serialize)]
struct SecurityPosture {
    browser_name: &'static str,
    version: &'static str,
    https_only: bool,
    doh_recommended: &'static str,
    site_isolation: bool,
    state_partitioning: bool,
    webrtc_ip_protection: bool,
    hardware_apis_blocked: bool,
    zero_telemetry: bool,
    companion_domain: &'static str,
    active_space_name: Option<String>,
    vault_unlocked: bool,
}

#[derive(Serialize)]
struct CreateSpaceResponse {
    meta: SpaceMeta,
    secret_key_once: String,
}

#[derive(Serialize)]
struct UnlockedSnapshot {
    meta: SpaceMeta,
    logins_redacted: Vec<RedactedLogin>,
    bookmarks: Vec<(String, String)>,
    blocked_domains: Vec<String>,
    write_docs: Vec<WriteDocument>,
    grid_sheets: Vec<GridSheet>,
    trusted_addresses: Vec<TrustedAddress>,
    gamer: GamerPinboard,
}

#[derive(Serialize)]
struct RedactedLogin {
    id: String,
    title: String,
    domain: String,
    username: String,
    has_totp: bool,
    notes: String,
    updated_at: u64,
}

fn spaces_root_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed resolving app data dir: {e}"))?;
    let root = base.join("profiles");
    fs::create_dir_all(&root).map_err(|e| format!("Failed creating profiles root: {e}"))?;
    Ok(root)
}

fn close_all_space_webviews(app: &AppHandle) {
    for (label, win) in app.webview_windows() {
        if label.starts_with("hart-tab-") {
            let _ = win.close();
        }
    }
}

#[tauri::command]
fn list_private_spaces(app: AppHandle) -> Result<Vec<SpaceMeta>, String> {
    let root = spaces_root_dir(&app)?;
    let mut spaces = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let meta_file = entry.path().join("space.json");
            if meta_file.exists() {
                if let Ok(raw) = fs::read_to_string(&meta_file) {
                    if let Ok(meta) = serde_json::from_str::<SpaceMeta>(&raw) {
                        spaces.push(meta);
                    }
                }
            }
        }
    }
    spaces.sort_by_key(|s| s.created_at);
    Ok(spaces)
}

#[tauri::command]
fn create_private_space(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    master_password: String,
    theme_scene: String,
    default_station_query: String,
    ephemeral_burner: bool,
) -> Result<CreateSpaceResponse, String> {
    if master_password.trim().len() < 8 {
        return Err("Master Password must be at least 8 characters.".into());
    }

    // Close any previous space WebViews to respect 8 GB RAM budget
    close_all_space_webviews(&app);

    let secret_key = vault::generate_secret_key();
    let mut salt = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut salt);

    let (mlkem_ct, mlkem_dk, mldsa_pk, mldsa_sk) = vault::generate_space_pqc_keys()?;
    let mlkem_ss = vault::decapsulate_mlkem1024(&mlkem_dk, &mlkem_ct)?;
    let (vault_key, auth_key) = vault::derive_keys_pqc(&master_password, &secret_key, &salt, Some(&mlkem_ss))?;
    let id = format!("space-{}", vault::now_unix());
    let space_dir = if ephemeral_burner {
        std::env::temp_dir().join(format!("hart-burner-{}", vault::now_unix()))
    } else {
        spaces_root_dir(&app)?.join(&id)
    };

    let meta = SpaceMeta {
        id,
        name: if name.trim().is_empty() {
            "Personal Sanctuary".to_string()
        } else {
            name.trim().to_string()
        },
        theme_scene,
        default_station_query,
        ephemeral_burner,
        cloud_sync_enabled: false,
        sync_endpoint: "https://sync.hartavenuebrowser.tech".to_string(),
        sync_account_id: String::new(),
        vault_version: 1,
        created_at: vault::now_unix(),
        pqc_suite: "FIPS-203-ML-KEM-1024 + FIPS-204-ML-DSA-87 + XChaCha20-Poly1305 + BLAKE3".to_string(),
    };

    let mut initial_cells = HashMap::new();
    initial_cells.insert("A1".to_string(), "Item".to_string());
    initial_cells.insert("B1".to_string(), "Amount".to_string());
    initial_cells.insert("A2".to_string(), "Cloud Sync Tier".to_string());
    initial_cells.insert("B2".to_string(), "1.00".to_string());
    initial_cells.insert("A3".to_string(), "Total".to_string());
    initial_cells.insert("B3".to_string(), "=SUM(B2:B2)".to_string());

    let payload = VaultPayload {
        logins: vec![],
        bookmarks: vec![
            ("GameRadioDB FM Tuner".into(), "https://gameradiodb.com/tuner".into()),
            ("Scene Cue Finder".into(), "https://gameradiodb.com/moments".into()),
        ],
        blocked_domains: vec![],
        write_docs: vec![WriteDocument {
            id: "doc-welcome".into(),
            title: "Private Space Scratchpad".into(),
            content_html: "<h2>Welcome to Your Zero-Knowledge Space</h2><p>Everything typed here is encrypted locally with Argon2id + XChaCha20-Poly1305 before touching disk.</p>".into(),
            content_markdown: "# Welcome to Your Zero-Knowledge Space\n\nEverything typed here is encrypted locally with Argon2id + XChaCha20-Poly1305 before touching disk.".into(),
            updated_at: vault::now_unix(),
        }],
        grid_sheets: vec![GridSheet {
            id: "sheet-main".into(),
            title: "Encrypted Ledger".into(),
            cells: initial_cells,
            updated_at: vault::now_unix(),
        }],
        trusted_addresses: vec![],
        gamer: GamerPinboard::default(),
    };

    let mut unlocked = UnlockedSpaceState {
        meta: meta.clone(),
        payload,
        vault_key,
        auth_key,
        salt,
        version_etag: 0,
        space_dir,
        mlkem_ct,
        mlkem_dk,
        mldsa_pk,
        mldsa_sk,
    };
    vault::save_unlocked_space(&mut unlocked)?;

    *state.active_space.write().map_err(|_| "Lock poisoned")? = Some(unlocked);

    Ok(CreateSpaceResponse {
        meta,
        secret_key_once: secret_key,
    })
}

#[tauri::command]
fn unlock_private_space(
    app: AppHandle,
    state: State<'_, AppState>,
    space_id: String,
    master_password: String,
    secret_key: String,
) -> Result<UnlockedSnapshot, String> {
    close_all_space_webviews(&app);
    let space_dir = spaces_root_dir(&app)?.join(&space_id);
    let meta_raw = fs::read_to_string(space_dir.join("space.json"))
        .map_err(|_| "Private Space metadata not found.".to_string())?;
    let meta: SpaceMeta = serde_json::from_str(&meta_raw).map_err(|e| e.to_string())?;

    let vault_raw = fs::read_to_string(space_dir.join("vault.enc"))
        .map_err(|_| "Encrypted vault file not found.".to_string())?;
    let enc: EncryptedVaultFile = serde_json::from_str(&vault_raw).map_err(|e| e.to_string())?;

    let (payload, vault_key, auth_key, salt, mlkem_ct, mlkem_dk, mldsa_pk, mldsa_sk) =
        vault::decrypt_vault_file(&enc, &master_password, &secret_key)?;

    // Enforce 250 MB cache cap on unlock
    let webview_dir = space_dir.join("webview");
    security::enforce_space_cache_hygiene(&webview_dir, MAX_SPACE_CACHE_BYTES, false);

    let unlocked = UnlockedSpaceState {
        meta,
        payload,
        vault_key,
        auth_key,
        salt,
        version_etag: enc.version_etag,
        space_dir,
        mlkem_ct,
        mlkem_dk,
        mldsa_pk,
        mldsa_sk,
    };
    let snap = snapshot_from_unlocked(&unlocked);
    *state.active_space.write().map_err(|_| "Lock poisoned")? = Some(unlocked);
    Ok(snap)
}

#[tauri::command]
fn panic_lock_space(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    close_all_space_webviews(&app);
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    if let Some(space) = guard.take() {
        let webview_dir = space.space_dir.join("webview");
        if space.meta.ephemeral_burner {
            let _ = fs::remove_dir_all(&space.space_dir);
        } else {
            // Purge ephemeral HTTP caches while preserving encrypted vault.enc
            security::enforce_space_cache_hygiene(&webview_dir, 0, true);
        }
        // `space` drops here and `Zeroizing` wipes keys + passwords from RAM
    }
    Ok(())
}

fn snapshot_from_unlocked(u: &UnlockedSpaceState) -> UnlockedSnapshot {
    let logins_redacted = u
        .payload
        .logins
        .iter()
        .map(|l| RedactedLogin {
            id: l.id.clone(),
            title: l.title.clone(),
            domain: l.domain.clone(),
            username: l.username.clone(),
            has_totp: !l.totp_secret.trim().is_empty(),
            notes: l.notes.clone(),
            updated_at: l.updated_at,
        })
        .collect();

    UnlockedSnapshot {
        meta: u.meta.clone(),
        logins_redacted,
        bookmarks: u.payload.bookmarks.clone(),
        blocked_domains: u.payload.blocked_domains.clone(),
        write_docs: u.payload.write_docs.clone(),
        grid_sheets: u.payload.grid_sheets.clone(),
        trusted_addresses: u.payload.trusted_addresses.clone(),
        gamer: u.payload.gamer.clone(),
    }
}

#[tauri::command]
fn get_unlocked_snapshot(state: State<'_, AppState>) -> Result<Option<UnlockedSnapshot>, String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    Ok(guard.as_ref().map(snapshot_from_unlocked))
}

#[tauri::command]
fn upsert_vault_login(
    state: State<'_, AppState>,
    id: Option<String>,
    title: String,
    domain: String,
    username: String,
    password: String,
    totp_secret: String,
    notes: String,
) -> Result<UnlockedSnapshot, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Unlock a Private Space first.")?;
    let entry_id = id.unwrap_or_else(|| format!("login-{}", vault::now_unix()));

    if let Some(existing) = space.payload.logins.iter_mut().find(|l| l.id == entry_id) {
        existing.title = title;
        existing.domain = domain.to_ascii_lowercase();
        existing.username = username;
        if !password.is_empty() {
            existing.password = password;
        }
        existing.totp_secret = totp_secret;
        existing.notes = notes;
        existing.updated_at = vault::now_unix();
    } else {
        space.payload.logins.push(VaultLoginItem {
            id: entry_id,
            title,
            domain: domain.to_ascii_lowercase(),
            username,
            password,
            totp_secret,
            notes,
            updated_at: vault::now_unix(),
        });
    }

    vault::save_unlocked_space(space)?;
    Ok(snapshot_from_unlocked(space))
}

#[tauri::command]
fn reveal_login_secret(
    state: State<'_, AppState>,
    login_id: String,
) -> Result<(String, String, Option<(String, u64)>), String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let space = guard.as_ref().ok_or("Vault locked")?;
    let item = space
        .payload
        .logins
        .iter()
        .find(|l| l.id == login_id)
        .ok_or("Credential not found")?;

    let totp = if item.totp_secret.trim().is_empty() {
        None
    } else {
        Some(vault::generate_totp_code(&item.totp_secret)?)
    };

    Ok((item.username.clone(), item.password.clone(), totp))
}

#[tauri::command]
fn fill_active_webview_credential(
    app: AppHandle,
    state: State<'_, AppState>,
    login_id: String,
    target_domain: String,
) -> Result<(), String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let space = guard.as_ref().ok_or("Vault locked")?;
    let item = space
        .payload
        .logins
        .iter()
        .find(|l| l.id == login_id)
        .ok_or("Credential not found")?;

    let clean_target = target_domain.trim().to_ascii_lowercase();
    let clean_stored = item.domain.trim().to_ascii_lowercase();
    if !clean_target.ends_with(&clean_stored) && !clean_stored.ends_with(&clean_target) {
        return Err(format!(
            "DOMAIN MISMATCH BLOCKED: Refusing to fill '{}' credentials into '{}'.",
            clean_stored, clean_target
        ));
    }

    // One-shot domain-verified script targeting ONLY visible focused/standard login inputs (never hidden iframe fields)
    let user_json = serde_json::to_string(&item.username).map_err(|e| e.to_string())?;
    let pass_json = serde_json::to_string(&item.password).map_err(|e| e.to_string())?;
    let js = format!(
        r#"(function(){{
            const u = {user_json};
            const p = {pass_json};
            const setVal = (el, val) => {{
                if (!el) return;
                const proto = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value');
                if (proto && proto.set) proto.set.call(el, val); else el.value = val;
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
            }};
            const passEl = Array.from(document.querySelectorAll('input[type="password"]'))
                .find(el => el.offsetParent !== null && !el.disabled);
            const userEl = Array.from(document.querySelectorAll('input[type="email"], input[type="text"], input[name*="user"], input[name*="login"]'))
                .find(el => el.offsetParent !== null && !el.disabled);
            if (userEl) setVal(userEl, u);
            if (passEl) setVal(passEl, p);
        }})();"#
    );

    let mut filled = false;
    for (label, win) in app.webview_windows() {
        if label.starts_with("hart-tab-") {
            if let Ok(url) = win.url() {
                if url.host_str().unwrap_or("").to_ascii_lowercase().contains(&clean_stored) {
                    win.eval(&js).map_err(|e| e.to_string())?;
                    filled = true;
                }
            }
        }
    }
    if !filled {
        return Err("No open tab matches this login's domain. Open the site first or use Copy Password.".into());
    }
    Ok(())
}

#[tauri::command]
fn audit_vault_passwords(state: State<'_, AppState>, check_hibp: bool) -> Result<Vec<serde_json::Value>, String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let space = guard.as_ref().ok_or("Vault locked")?;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for l in &space.payload.logins {
        *counts.entry(l.password.as_str()).or_insert(0) += 1;
    }

    let mut report = Vec::new();
    for l in &space.payload.logins {
        let reused = counts.get(l.password.as_str()).copied().unwrap_or(0) > 1;
        let weak = l.password.len() < 12;
        let breaches = if check_hibp {
            vault::check_password_hibp_kanonymity(&l.password).unwrap_or(0)
        } else {
            0
        };
        report.push(serde_json::json!({
            "id": l.id,
            "title": l.title,
            "domain": l.domain,
            "weak": weak,
            "reused": reused,
            "has_2fa": !l.totp_secret.trim().is_empty(),
            "breach_count": breaches
        }));
    }
    Ok(report)
}

#[tauri::command]
fn save_write_document(
    state: State<'_, AppState>,
    doc: WriteDocument,
) -> Result<UnlockedSnapshot, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Vault locked")?;
    if let Some(existing) = space.payload.write_docs.iter_mut().find(|d| d.id == doc.id) {
        *existing = doc;
    } else {
        space.payload.write_docs.push(doc);
    }
    vault::save_unlocked_space(space)?;
    Ok(snapshot_from_unlocked(space))
}

#[tauri::command]
fn save_grid_sheet(state: State<'_, AppState>, sheet: GridSheet) -> Result<UnlockedSnapshot, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Vault locked")?;
    if let Some(existing) = space.payload.grid_sheets.iter_mut().find(|s| s.id == sheet.id) {
        *existing = sheet;
    } else {
        space.payload.grid_sheets.push(sheet);
    }
    vault::save_unlocked_space(space)?;
    Ok(snapshot_from_unlocked(space))
}

#[tauri::command]
fn save_gamer_and_focus(
    state: State<'_, AppState>,
    gamer: GamerPinboard,
    blocked_domains: Vec<String>,
) -> Result<UnlockedSnapshot, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Vault locked")?;
    space.payload.gamer = gamer;
    space.payload.blocked_domains = blocked_domains;
    vault::save_unlocked_space(space)?;
    Ok(snapshot_from_unlocked(space))
}

#[tauri::command]
fn add_trusted_evm_address(
    state: State<'_, AppState>,
    label: String,
    address: String,
    chain: String,
) -> Result<UnlockedSnapshot, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Vault locked")?;
    let check = antivenom::inspect_evm_address(&address, &[]);
    if !check.valid_evm {
        return Err("Invalid 42-character 0x EVM address.".into());
    }
    space.payload.trusted_addresses.push(TrustedAddress {
        id: format!("addr-{}", vault::now_unix()),
        label,
        address: check.checksummed,
        chain,
    });
    vault::save_unlocked_space(space)?;
    Ok(snapshot_from_unlocked(space))
}

#[tauri::command]
fn inspect_evm_address_cmd(state: State<'_, AppState>, address: String) -> Result<AddressInspection, String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let trusted = guard
        .as_ref()
        .map(|s| s.payload.trusted_addresses.as_slice())
        .unwrap_or(&[]);
    Ok(antivenom::inspect_evm_address(&address, trusted))
}

#[tauri::command]
fn deep_neural_search_toolkit(toolkit_dir: String, query: String, limit: Option<usize>) -> Result<String, String> {
    semantic::query_offline_toolkit_sidecar(std::path::Path::new(toolkit_dir.trim()), &query, limit.unwrap_or(5))
}

#[tauri::command]
fn semantic_search_space(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<semantic::SemanticHit>, String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let space = guard.as_ref().ok_or("Unlock a Private Space to search encrypted docs.")?;
    let corpus = vault::build_search_corpus(&space.payload);
    Ok(semantic::hybrid_search(&query, &corpus, limit.unwrap_or(6)))
}

#[tauri::command]
fn configure_and_push_cloud_sync(
    state: State<'_, AppState>,
    enabled: bool,
    sync_endpoint: String,
    sync_account_id: String,
) -> Result<u64, String> {
    let mut guard = state.active_space.write().map_err(|_| "Lock poisoned")?;
    let space = guard.as_mut().ok_or("Vault locked")?;
    space.meta.cloud_sync_enabled = enabled;
    space.meta.sync_endpoint = sync_endpoint;
    space.meta.sync_account_id = sync_account_id;
    vault::save_unlocked_space(space)?;
    if enabled {
        vault::push_blind_cloud_sync(space)
    } else {
        Ok(space.version_etag)
    }
}

#[tauri::command]
fn export_hartvault_capsule(state: State<'_, AppState>, output_path: String) -> Result<String, String> {
    let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
    let space = guard.as_ref().ok_or("Vault locked")?;
    let dest = if output_path.trim().is_empty() {
        std::env::temp_dir().join(format!("{}.hartvault", space.meta.id))
    } else {
        PathBuf::from(output_path.trim())
    };
    vault::export_capsule_file(space, &dest)?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn open_hardened_tab(
    app: AppHandle,
    state: State<'_, AppState>,
    input: String,
    title: Option<String>,
) -> Result<String, String> {
    let (blocked, space_webview_dir, space_label) = {
        let guard = state.active_space.read().map_err(|_| "Lock poisoned")?;
        if let Some(space) = guard.as_ref() {
            (
                space.payload.blocked_domains.clone(),
                Some(space.space_dir.join("webview")),
                space.meta.name.clone(),
            )
        } else {
            (vec![], None, "Public Guest".to_string())
        }
    };

    let trimmed = input.trim();
    let (safe_url, webview_url) = if trimmed.starts_with("player.html") {
        (trimmed.to_string(), WebviewUrl::App(trimmed.into()))
    } else {
        let s = security::sanitize_navigation_target(trimmed, &blocked)?;
        let parsed = Url::parse(&s).map_err(|e| format!("Invalid URL: {e}"))?;
        (s, WebviewUrl::External(parsed))
    };

    let id = TAB_COUNTER.fetch_add(1, Ordering::SeqCst);
    let label = format!("hart-tab-{id}");
    let win_title = title.unwrap_or_else(|| format!("Hart Avenue [{space_label}] — {safe_url}"));

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.set_focus();
        return Ok(safe_url);
    }

    let mut builder = WebviewWindowBuilder::new(&app, label, webview_url)
        .title(win_title)
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .inner_size(1240.0, 820.0)
        .center()
        .disable_drag_drop_handler()
        .background_color(tauri::window::Color(8, 5, 22, 255));

    if safe_url.contains("gameradiodb.com/deck") {
        builder = builder.initialization_script(
            "window.addEventListener('DOMContentLoaded', () => {                const s = document.createElement('style');                s.textContent = 'header, nav, footer { display: none !important; }';                document.head.appendChild(s);              });"
        );
    }

    if let Some(dir) = space_webview_dir {
        let _ = fs::create_dir_all(&dir);
        builder = builder.data_directory(dir);
    }

    builder
        .build()
        .map_err(|e| format!("Failed to launch isolated tab: {e}"))?;

    Ok(safe_url)
}

#[tauri::command]
fn get_security_posture(state: State<'_, AppState>) -> SecurityPosture {
    let guard = state.active_space.read().ok();
    let active_space_name = guard
        .as_ref()
        .and_then(|g| g.as_ref().map(|s| s.meta.name.clone()));
    let vault_unlocked = active_space_name.is_some();

    SecurityPosture {
        browser_name: "Hart Avenue Private Spaces",
        version: "0.4.0-pqc",
        https_only: true,
        doh_recommended: "Quad9 (9.9.9.9) / Mullvad DoH",
        site_isolation: true,
        state_partitioning: true,
        webrtc_ip_protection: true,
        hardware_apis_blocked: true,
        zero_telemetry: true,
        companion_domain: "https://gameradiodb.com",
        active_space_name,
        vault_unlocked,
    }
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://music.youtube.com/") && !url.starts_with("https://buymeacoffee.com/") {
        return Err("Only allowlisted HTTPS URLs are permitted for external launch.".into());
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
        .manage(AppState {
            active_space: RwLock::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            list_private_spaces,
            create_private_space,
            unlock_private_space,
            panic_lock_space,
            get_unlocked_snapshot,
            upsert_vault_login,
            reveal_login_secret,
            fill_active_webview_credential,
            audit_vault_passwords,
            save_write_document,
            save_grid_sheet,
            save_gamer_and_focus,
            add_trusted_evm_address,
            inspect_evm_address_cmd,
            semantic_search_space,
            deep_neural_search_toolkit,
            configure_and_push_cloud_sync,
            export_hartvault_capsule,
            open_hardened_tab,
            get_security_posture,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hart Avenue Private Spaces");
}
