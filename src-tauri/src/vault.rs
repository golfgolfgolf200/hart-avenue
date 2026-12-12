use crate::antivenom::TrustedAddress;
use crate::semantic::SearchableDoc;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use data_encoding::BASE32_NOPAD;
use fips204::ml_dsa_87;
use fips204::traits::{SerDes as DsaSerDes, Signer as DsaSigner, Verifier as DsaVerifier};
use fips205::slh_dsa_shake_256f;
use fips205::traits::{SerDes as SlhSerDes, Signer as SlhSigner};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use ml_kem::kem::{Decapsulate, Encapsulate};
use ml_kem::{EncodedSizeUser, KemCore, MlKem1024};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest as Sha2Digest, Sha384};
use sha3::Sha3_384;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::{Zeroize, Zeroizing};

type HmacSha1 = Hmac<Sha1>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceMeta {
    pub id: String,
    pub name: String,
    pub theme_scene: String,
    pub default_station_query: String,
    pub ephemeral_burner: bool,
    pub cloud_sync_enabled: bool,
    pub sync_endpoint: String,
    pub sync_account_id: String,
    pub vault_version: u64,
    pub created_at: u64,
    #[serde(default = "default_pqc_suite")]
    pub pqc_suite: String,
}

fn default_pqc_suite() -> String {
    "FIPS-203-ML-KEM-1024 + FIPS-204-ML-DSA-87 + XChaCha20-Poly1305 + BLAKE3".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultLoginItem {
    pub id: String,
    pub title: String,
    pub domain: String,
    pub username: String,
    pub password: String,
    pub totp_secret: String,
    pub notes: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteDocument {
    pub id: String,
    pub title: String,
    pub content_html: String,
    pub content_markdown: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridSheet {
    pub id: String,
    pub title: String,
    pub cells: HashMap<String, String>,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamerPinboard {
    pub active_game: String,
    pub walkthrough_notes: String,
    pub keybinds_json: String,
    pub stations_discovered: u32,
    pub focus_minutes_completed: u32,
}

impl Default for GamerPinboard {
    fn default() -> Self {
        Self {
            active_game: "Vice City / Coastal Night Drive".to_string(),
            walkthrough_notes: "Pin boss strategies, quest coordinates, or speedrun splits here. Encrypted with FIPS 203 ML-KEM-1024 + XChaCha20-Poly1305.".to_string(),
            keybinds_json: "[{\"action\":\"Boss-Key Mini-HUD\",\"key\":\"Ctrl+Shift+B\"},{\"action\":\"Panic Lock & Zeroize\",\"key\":\"Ctrl+Shift+X\"},{\"action\":\"Vault Side Drawer\",\"key\":\"Ctrl+Shift+L\"}]".to_string(),
            stations_discovered: 1,
            focus_minutes_completed: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VaultPayload {
    pub logins: Vec<VaultLoginItem>,
    pub bookmarks: Vec<(String, String)>,
    pub blocked_domains: Vec<String>,
    pub write_docs: Vec<WriteDocument>,
    pub grid_sheets: Vec<GridSheet>,
    pub trusted_addresses: Vec<TrustedAddress>,
    pub gamer: GamerPinboard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedVaultFile {
    pub format_version: u8,
    pub kdf: String,
    pub kdf_m_kib: u32,
    pub kdf_t_cost: u32,
    pub kdf_p_cost: u32,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub version_etag: u64,
    pub ciphertext_b64: String,
    #[serde(default)]
    pub pqc_kem_alg: String,
    #[serde(default)]
    pub mlkem_ct_b64: String,
    #[serde(default)]
    pub mlkem_dk_wrapped_b64: String,
    #[serde(default)]
    pub mlkem_dk_nonce_b64: String,
    #[serde(default)]
    pub pqc_sig_alg: String,
    #[serde(default)]
    pub mldsa_pk_b64: String,
    #[serde(default)]
    pub mldsa_sk_wrapped_b64: String,
    #[serde(default)]
    pub mldsa_sk_nonce_b64: String,
    #[serde(default)]
    pub mldsa_sig_b64: String,
    #[serde(default)]
    pub blake3_digest_hex: String,
}

pub struct UnlockedSpaceState {
    pub meta: SpaceMeta,
    pub payload: VaultPayload,
    pub vault_key: Zeroizing<[u8; 32]>,
    pub auth_key: Zeroizing<[u8; 32]>,
    pub salt: [u8; 16],
    pub version_etag: u64,
    pub space_dir: PathBuf,
    pub mlkem_ct: Vec<u8>,
    pub mlkem_dk: Zeroizing<Vec<u8>>,
    pub mldsa_pk: Vec<u8>,
    pub mldsa_sk: Zeroizing<Vec<u8>>,
}

impl Drop for UnlockedSpaceState {
    fn drop(&mut self) {
        for login in &mut self.payload.logins {
            login.password.zeroize();
            login.totp_secret.zeroize();
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Generates a 128-bit high-entropy Secret Key (`HA-XXXXXX-XXXXXX-XXXXXX-XXXXXX`)
pub fn generate_secret_key() -> String {
    let mut raw = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut raw);
    let encoded = BASE32_NOPAD.encode(&raw);
    format!(
        "HA-{}-{}-{}-{}",
        &encoded[0..6],
        &encoded[6..12],
        &encoded[12..18],
        &encoded[18..24]
    )
}

/// Generates fresh NIST FIPS 203 (ML-KEM-1024) + FIPS 204 (ML-DSA-87) PQC key material for a Private Space
pub fn generate_space_pqc_keys() -> Result<(Vec<u8>, Zeroizing<Vec<u8>>, Vec<u8>, Zeroizing<Vec<u8>>), String> {
    let mut rng = rand::thread_rng();
    let (dk, ek) = MlKem1024::generate(&mut rng);
    let (ct, _ss) = ek
        .encapsulate(&mut rng)
        .map_err(|_| "ML-KEM-1024 encapsulation failed".to_string())?;
    let mlkem_ct = ct.as_slice().to_vec();
    let mlkem_dk = Zeroizing::new(dk.as_bytes().as_slice().to_vec());

    let (mldsa_pk_obj, mldsa_sk_obj) = ml_dsa_87::try_keygen()
        .map_err(|e| format!("ML-DSA-87 keygen failed: {e}"))?;
    let mldsa_pk = mldsa_pk_obj.into_bytes().to_vec();
    let mldsa_sk = Zeroizing::new(mldsa_sk_obj.into_bytes().to_vec());

    Ok((mlkem_ct, mlkem_dk, mldsa_pk, mldsa_sk))
}

/// Hybrid Post-Quantum Key Derivation:
/// Combines Argon2id(MasterPassword + SecretKey, 64 MiB) with FIPS 203 ML-KEM-1024 decapsulated shared secret
/// via HKDF-SHA384 into:
///   1. Vault Encryption Key (32 bytes, XChaCha20-Poly1305)
///   2. Server Auth Key (32 bytes)
pub fn derive_keys_pqc(
    master_password: &str,
    secret_key: &str,
    salt: &[u8; 16],
    mlkem_shared_secret: Option<&[u8]>,
) -> Result<(Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>), String> {
    let mut combined = Zeroizing::new(format!(
        "{}:{}",
        master_password.trim(),
        secret_key.trim().to_ascii_uppercase()
    ));

    let params = Params::new(65_536, 3, 4, Some(32))
        .map_err(|e| format!("Argon2 parameter error: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut argon_key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(combined.as_bytes(), salt, &mut *argon_key)
        .map_err(|e| format!("Key derivation failed: {e}"))?;
    combined.zeroize();

    let mut ikm = Zeroizing::new(Vec::with_capacity(64));
    ikm.extend_from_slice(&*argon_key);
    if let Some(ss) = mlkem_shared_secret {
        ikm.extend_from_slice(ss);
    }

    let hk_vault = Hkdf::<Sha384>::new(Some(salt), &ikm);
    let hk_base = Hkdf::<Sha384>::new(Some(salt), &*argon_key);
    let mut vault_key = Zeroizing::new([0u8; 32]);
    let mut auth_key = Zeroizing::new([0u8; 32]);

    let info_vault = if mlkem_shared_secret.is_some() {
        b"hart-avenue-pqc-vault-xchacha20-v2".as_slice()
    } else {
        b"hart-avenue-vault-xchacha20-v1".as_slice()
    };

    hk_vault
        .expand(info_vault, &mut *vault_key)
        .map_err(|_| "HKDF-SHA384 vault key expansion failed".to_string())?;
    hk_base
        .expand(b"hart-avenue-sync-auth-v1", &mut *auth_key)
        .map_err(|_| "HKDF-SHA384 auth key expansion failed".to_string())?;

    Ok((vault_key, auth_key))
}

pub fn decapsulate_mlkem1024(dk_bytes: &[u8], ct_bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    type DkEncoded = <MlKem1024 as KemCore>::DecapsulationKey;
    type CtEncoded = ml_kem::Ciphertext<MlKem1024>;

    let dk_arr: ml_kem::Encoded<DkEncoded> = dk_bytes
        .try_into()
        .map_err(|_| "Invalid ML-KEM-1024 decapsulation key length".to_string())?;
    let dk = DkEncoded::from_bytes(&dk_arr);

    let ct_arr: CtEncoded = ct_bytes
        .try_into()
        .map_err(|_| "Invalid ML-KEM-1024 ciphertext length".to_string())?;

    let ss = dk
        .decapsulate(&ct_arr)
        .map_err(|_| "ML-KEM-1024 decapsulation failed".to_string())?;
    Ok(Zeroizing::new(ss.as_slice().to_vec()))
}

fn wrap_secret_blob(key: &[u8; 32], plaintext: &[u8]) -> Result<(String, String), String> {
    let mut nonce_bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let cipher = XChaCha20Poly1305::new(key.into());
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|_| "Failed wrapping PQC private key material".to_string())?;
    Ok((B64.encode(ct), B64.encode(nonce_bytes)))
}

fn unwrap_secret_blob(key: &[u8; 32], ct_b64: &str, nonce_b64: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    let ct = B64.decode(ct_b64).map_err(|_| "Corrupt wrapped PQC key".to_string())?;
    let nonce_vec = B64.decode(nonce_b64).map_err(|_| "Corrupt PQC key nonce".to_string())?;
    let nonce_arr: [u8; 24] = nonce_vec
        .try_into()
        .map_err(|_| "Invalid PQC key nonce length".to_string())?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let pt = cipher
        .decrypt(XNonce::from_slice(&nonce_arr), ct.as_ref())
        .map_err(|_| "Invalid Master Password or Secret Key (PQC key unwrap failed).".to_string())?;
    Ok(Zeroizing::new(pt))
}

fn compute_pqc_transcript(
    salt: &[u8; 16],
    nonce_bytes: &[u8; 24],
    version_etag: u64,
    mlkem_ct: &[u8],
    ciphertext: &[u8],
) -> ([u8; 32], [u8; 48]) {
    let mut b3 = blake3::Hasher::new();
    b3.update(b"HART-AVENUE-PQC-VAULT-V2");
    b3.update(salt);
    b3.update(nonce_bytes);
    b3.update(&version_etag.to_le_bytes());
    b3.update(mlkem_ct);
    b3.update(ciphertext);
    let b3_out = *b3.finalize().as_bytes();

    let mut s3 = Sha3_384::new();
    Sha2Digest::update(&mut s3, &b3_out);
    Sha2Digest::update(&mut s3, ciphertext);
    let mut sha3_out = [0u8; 48];
    sha3_out.copy_from_slice(&s3.finalize());

    (b3_out, sha3_out)
}

pub fn encrypt_vault_payload_pqc(
    state: &UnlockedSpaceState,
    version_etag: u64,
) -> Result<EncryptedVaultFile, String> {
    let plaintext = Zeroizing::new(
        serde_json::to_vec(&state.payload).map_err(|e| format!("Serialize error: {e}"))?,
    );
    let mut nonce_bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let cipher = XChaCha20Poly1305::new((&*state.vault_key).into());
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_ref())
        .map_err(|_| "AEAD vault encryption failed".to_string())?;

    let (mlkem_dk_wrapped_b64, mlkem_dk_nonce_b64) =
        wrap_secret_blob(&state.auth_key, &state.mlkem_dk)?;
    let (mldsa_sk_wrapped_b64, mldsa_sk_nonce_b64) =
        wrap_secret_blob(&state.auth_key, &state.mldsa_sk)?;

    let (b3_hash, sha3_hash) = compute_pqc_transcript(
        &state.salt,
        &nonce_bytes,
        version_etag,
        &state.mlkem_ct,
        &ciphertext,
    );

    let sk_arr: [u8; ml_dsa_87::SK_LEN] = state
        .mldsa_sk
        .as_slice()
        .try_into()
        .map_err(|_| "Invalid ML-DSA-87 secret key length".to_string())?;
    let sk = ml_dsa_87::PrivateKey::try_from_bytes(sk_arr)
        .map_err(|e| format!("Invalid ML-DSA-87 private key: {e}"))?;
    let sig = sk
        .try_sign(&sha3_hash, b"HART-AVENUE-FIPS204")
        .map_err(|e| format!("ML-DSA-87 signing failed: {e}"))?;

    Ok(EncryptedVaultFile {
        format_version: 2,
        kdf: "FIPS-203-ML-KEM-1024+Argon2id+HKDF-SHA384".to_string(),
        kdf_m_kib: 65_536,
        kdf_t_cost: 3,
        kdf_p_cost: 4,
        salt_b64: B64.encode(state.salt),
        nonce_b64: B64.encode(nonce_bytes),
        version_etag,
        ciphertext_b64: B64.encode(&ciphertext),
        pqc_kem_alg: "ML-KEM-1024 (NIST FIPS 203)".to_string(),
        mlkem_ct_b64: B64.encode(&state.mlkem_ct),
        mlkem_dk_wrapped_b64,
        mlkem_dk_nonce_b64,
        pqc_sig_alg: "ML-DSA-87 (NIST FIPS 204)".to_string(),
        mldsa_pk_b64: B64.encode(&state.mldsa_pk),
        mldsa_sk_wrapped_b64,
        mldsa_sk_nonce_b64,
        mldsa_sig_b64: B64.encode(sig),
        blake3_digest_hex: hex::encode(b3_hash),
    })
}

pub fn decrypt_vault_file(
    enc: &EncryptedVaultFile,
    master_password: &str,
    secret_key: &str,
) -> Result<
    (
        VaultPayload,
        Zeroizing<[u8; 32]>,
        Zeroizing<[u8; 32]>,
        [u8; 16],
        Vec<u8>,
        Zeroizing<Vec<u8>>,
        Vec<u8>,
        Zeroizing<Vec<u8>>,
    ),
    String,
> {
    let salt_vec = B64
        .decode(&enc.salt_b64)
        .map_err(|_| "Corrupt vault salt".to_string())?;
    let salt: [u8; 16] = salt_vec
        .try_into()
        .map_err(|_| "Invalid vault salt length".to_string())?;

    let nonce_vec = B64
        .decode(&enc.nonce_b64)
        .map_err(|_| "Corrupt vault nonce".to_string())?;
    let nonce_bytes: [u8; 24] = nonce_vec
        .try_into()
        .map_err(|_| "Invalid XChaCha20 nonce length".to_string())?;

    let ciphertext = B64
        .decode(&enc.ciphertext_b64)
        .map_err(|_| "Corrupt vault ciphertext".to_string())?;

    // Base Argon2id key used to unwrap the space's PQC private keys (or decrypt legacy v1 vaults)
    let (base_vault_key, auth_key) = derive_keys_pqc(master_password, secret_key, &salt, None)?;

    if enc.format_version >= 2 && !enc.mlkem_ct_b64.is_empty() {
        let mlkem_ct = B64
            .decode(&enc.mlkem_ct_b64)
            .map_err(|_| "Corrupt ML-KEM-1024 ciphertext".to_string())?;
        let mlkem_dk = unwrap_secret_blob(&auth_key, &enc.mlkem_dk_wrapped_b64, &enc.mlkem_dk_nonce_b64)?;
        let mldsa_pk = B64
            .decode(&enc.mldsa_pk_b64)
            .map_err(|_| "Corrupt ML-DSA-87 public key".to_string())?;
        let mldsa_sk = unwrap_secret_blob(&auth_key, &enc.mldsa_sk_wrapped_b64, &enc.mldsa_sk_nonce_b64)?;
        let sig_vec = B64
            .decode(&enc.mldsa_sig_b64)
            .map_err(|_| "Corrupt ML-DSA-87 signature".to_string())?;

        // Verify BLAKE3 + SHA3-384 + FIPS 204 ML-DSA-87 post-quantum signature BEFORE decryption
        let (b3_hash, sha3_hash) = compute_pqc_transcript(
            &salt,
            &nonce_bytes,
            enc.version_etag,
            &mlkem_ct,
            &ciphertext,
        );
        if !enc.blake3_digest_hex.is_empty() && hex::encode(b3_hash) != enc.blake3_digest_hex {
            return Err("PQC BLAKE3 integrity digest mismatch — vault tampering detected!".into());
        }

        let pk_arr: [u8; ml_dsa_87::PK_LEN] = mldsa_pk
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid ML-DSA-87 public key length".to_string())?;
        let pk = ml_dsa_87::PublicKey::try_from_bytes(pk_arr)
            .map_err(|e| format!("Invalid ML-DSA-87 public key: {e}"))?;
        let sig_arr: [u8; ml_dsa_87::SIG_LEN] = sig_vec
            .try_into()
            .map_err(|_| "Invalid ML-DSA-87 signature length".to_string())?;
        if !pk.verify(&sha3_hash, &sig_arr, b"HART-AVENUE-FIPS204") {
            return Err("FIPS 204 ML-DSA-87 signature verification FAILED — vault integrity compromised!".into());
        }

        // Decapsulate ML-KEM-1024 shared secret and derive hybrid post-quantum vault key
        let ss = decapsulate_mlkem1024(&mlkem_dk, &mlkem_ct)?;
        let (pqc_vault_key, _) = derive_keys_pqc(master_password, secret_key, &salt, Some(&ss))?;

        let cipher = XChaCha20Poly1305::new((&*pqc_vault_key).into());
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(XNonce::from_slice(&nonce_bytes), ciphertext.as_ref())
                .map_err(|_| "Invalid Master Password or Secret Key (PQC AEAD decryption failed).".to_string())?,
        );
        let payload: VaultPayload = serde_json::from_slice(&plaintext)
            .map_err(|e| format!("Vault JSON parse error: {e}"))?;

        Ok((
            payload,
            pqc_vault_key,
            auth_key,
            salt,
            mlkem_ct,
            mlkem_dk,
            mldsa_pk,
            mldsa_sk,
        ))
    } else {
        // Legacy v0.3.x vault: decrypt and provision fresh FIPS 203/204 keys for automatic upgrade on next save
        let cipher = XChaCha20Poly1305::new((&*base_vault_key).into());
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(XNonce::from_slice(&nonce_bytes), ciphertext.as_ref())
                .map_err(|_| "Invalid Master Password or Secret Key (AEAD authentication failed).".to_string())?,
        );
        let payload: VaultPayload = serde_json::from_slice(&plaintext)
            .map_err(|e| format!("Vault JSON parse error: {e}"))?;

        let (mlkem_ct, mlkem_dk, mldsa_pk, mldsa_sk) = generate_space_pqc_keys()?;
        let ss = decapsulate_mlkem1024(&mlkem_dk, &mlkem_ct)?;
        let (pqc_vault_key, _) = derive_keys_pqc(master_password, secret_key, &salt, Some(&ss))?;

        Ok((
            payload,
            pqc_vault_key,
            auth_key,
            salt,
            mlkem_ct,
            mlkem_dk,
            mldsa_pk,
            mldsa_sk,
        ))
    }
}

/// Signs an exported .hartvault capsule or release manifest using stateless hash-based FIPS 205 SLH-DSA-SHAKE-256f
pub fn sign_capsule_slh_dsa(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let mut b3 = blake3::Hasher::new();
    b3.update(bytes);
    let b3_hex = hex::encode(b3.finalize().as_bytes());

    let mut s3 = Sha3_384::new();
    Sha2Digest::update(&mut s3, bytes);
    let sha3_384_hex = hex::encode(s3.finalize());

    let (pk, sk) = slh_dsa_shake_256f::try_keygen()
        .map_err(|e| format!("SLH-DSA-SHAKE-256f keygen failed: {e}"))?;
    let sig = sk
        .try_sign(bytes, b"HART-AVENUE-FIPS205", true)
        .map_err(|e| format!("SLH-DSA-SHAKE-256f signing failed: {e}"))?;

    Ok(serde_json::json!({
        "signature_standard": "NIST FIPS 205 SLH-DSA-SHAKE-256f (Stateless Hash-Based)",
        "blake3": b3_hex,
        "sha3_384": sha3_384_hex,
        "public_key_b64": B64.encode(pk.into_bytes()),
        "signature_b64": B64.encode(sig),
    }))
}

pub fn save_unlocked_space(state: &mut UnlockedSpaceState) -> Result<(), String> {
    if state.meta.ephemeral_burner {
        return Ok(());
    }
    state.version_etag += 1;
    state.meta.vault_version = state.version_etag;
    state.meta.pqc_suite = default_pqc_suite();

    fs::create_dir_all(&state.space_dir)
        .map_err(|e| format!("Failed creating space dir: {e}"))?;

    let meta_path = state.space_dir.join("space.json");
    let meta_json = serde_json::to_string_pretty(&state.meta)
        .map_err(|e| format!("Meta serialize error: {e}"))?;
    fs::write(&meta_path, meta_json).map_err(|e| format!("Failed writing space.json: {e}"))?;

    let enc = encrypt_vault_payload_pqc(state, state.version_etag)?;
    let vault_path = state.space_dir.join("vault.enc");
    let vault_json = serde_json::to_string_pretty(&enc)
        .map_err(|e| format!("Vault serialize error: {e}"))?;
    fs::write(&vault_path, vault_json).map_err(|e| format!("Failed writing vault.enc: {e}"))?;
    Ok(())
}

/// RFC 6238 TOTP 6-digit 2FA Generator (isolated strictly for external site 2FA compatibility)
pub fn generate_totp_code(secret_b32: &str) -> Result<(String, u64), String> {
    let cleaned: String = secret_b32
        .trim()
        .trim_start_matches("otpauth://")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();

    let b32_str = if let Some(idx) = cleaned.find("SECRET=") {
        let after = &cleaned[idx + 7..];
        after.split('&').next().unwrap_or("")
    } else {
        cleaned.as_str()
    };

    if b32_str.is_empty() {
        return Err("Empty 2FA secret".into());
    }

    let key = BASE32_NOPAD
        .decode(b32_str.as_bytes())
        .map_err(|_| "Invalid Base32 2FA secret".to_string())?;

    let now = now_unix();
    let step = now / 30;
    let remaining = 30 - (now % 30);

    let mut mac = <HmacSha1 as Mac>::new_from_slice(&key)
        .map_err(|_| "Invalid HMAC key length".to_string())?;
    mac.update(&step.to_be_bytes());
    let result = mac.finalize().into_bytes();

    let offset = (result[19] & 0x0f) as usize;
    let binary = ((result[offset] as u32 & 0x7f) << 24)
        | ((result[offset + 1] as u32 & 0xff) << 16)
        | ((result[offset + 2] as u32 & 0xff) << 8)
        | (result[offset + 3] as u32 & 0xff);

    let otp = binary % 1_000_000;
    Ok((format!("{:06}", otp), remaining))
}

/// Privacy-preserving HaveIBeenPwned k-Anonymity check routed over Hybrid Post-Quantum TLS 1.3 (X25519MLKEM768)
pub fn check_password_hibp_kanonymity(password: &str) -> Result<u64, String> {
    let mut hasher = Sha1::new();
    hasher.update(password.as_bytes());
    let digest = hex::encode_upper(hasher.finalize());
    let (prefix, suffix) = digest.split_at(5);

    let url = format!("https://api.pwnedpasswords.com/range/{prefix}");
    let agent = crate::security::build_pqc_http_agent()?;
    let body = agent
        .get(&url)
        .set("Add-Padding", "true")
        .call()
        .map_err(|e| format!("HIBP PQC-TLS check failed: {e}"))?
        .into_string()
        .map_err(|e| format!("HIBP response read failed: {e}"))?;

    for line in body.lines() {
        if let Some((hash_suffix, count_str)) = line.split_once(':') {
            if hash_suffix.trim() == suffix {
                return Ok(count_str.trim().parse::<u64>().unwrap_or(1));
            }
        }
    }
    Ok(0)
}

pub fn build_search_corpus(payload: &VaultPayload) -> Vec<SearchableDoc> {
    let mut docs = Vec::new();
    for d in &payload.write_docs {
        docs.push(SearchableDoc {
            id: d.id.clone(),
            kind: "write_doc".to_string(),
            title: d.title.clone(),
            body: d.content_markdown.clone(),
            updated_at: d.updated_at,
        });
    }
    for s in &payload.grid_sheets {
        let mut flat = Vec::new();
        for (coord, val) in &s.cells {
            flat.push(format!("{coord}: {val}"));
        }
        docs.push(SearchableDoc {
            id: s.id.clone(),
            kind: "grid_sheet".to_string(),
            title: s.title.clone(),
            body: flat.join(" | "),
            updated_at: s.updated_at,
        });
    }
    for l in &payload.logins {
        docs.push(SearchableDoc {
            id: l.id.clone(),
            kind: "vault_login".to_string(),
            title: l.title.clone(),
            body: format!("{} {} {}", l.domain, l.username, l.notes),
            updated_at: l.updated_at,
        });
    }
    docs
}

/// Blind Zero-Knowledge Cloud Sync push over Hybrid PQC TLS 1.3 (`X25519MLKEM768`)
pub fn push_blind_cloud_sync(state: &UnlockedSpaceState) -> Result<u64, String> {
    if state.meta.ephemeral_burner {
        return Err("Ephemeral Burner Spaces cannot be synced to cloud.".into());
    }
    let enc = encrypt_vault_payload_pqc(state, state.version_etag)?;
    let url = format!(
        "{}/v1/spaces/{}/vault",
        state.meta.sync_endpoint.trim_end_matches('/'),
        state.meta.id
    );
    let agent = crate::security::build_pqc_http_agent()?;
    let auth_header = format!("Bearer {}", hex::encode(&*state.auth_key));
    agent
        .put(&url)
        .set("Authorization", &auth_header)
        .set("X-Hart-PQC-Suite", "FIPS-203-ML-KEM-1024+FIPS-204-ML-DSA-87")
        .send_json(serde_json::json!({
            "meta": state.meta,
            "encrypted_vault": enc,
        }))
        .map_err(|e| format!("PQC Cloud Sync failed: {e}"))?;
    Ok(state.version_etag)
}

/// Exports a portable `.hartvault` capsule signed with NIST FIPS 205 SLH-DSA-SHAKE-256f + BLAKE3 + SHA-384
pub fn export_capsule_file(state: &UnlockedSpaceState, dest: &Path) -> Result<(), String> {
    let enc = encrypt_vault_payload_pqc(state, state.version_etag)?;
    let enc_bytes = serde_json::to_vec(&enc).map_err(|e| e.to_string())?;
    let slh_attestation = sign_capsule_slh_dsa(&enc_bytes)?;
    let capsule = serde_json::json!({
        "format": "hartvault-capsule-v2-pqc",
        "exported_at": now_unix(),
        "meta": state.meta,
        "encrypted_vault": enc,
        "fips_205_slh_dsa_attestation": slh_attestation,
    });
    let pretty = serde_json::to_string_pretty(&capsule).map_err(|e| e.to_string())?;
    fs::write(dest, pretty).map_err(|e| format!("Failed writing .hartvault capsule: {e}"))?;
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pqc_vault_roundtrip_and_tamper_detection() {
        let secret_key = generate_secret_key();
        let password = "CorrectHorseBatteryStaple!2026";
        let salt = [7u8; 16];

        let (mlkem_ct, mlkem_dk, mldsa_pk, mldsa_sk) = generate_space_pqc_keys().unwrap();
        let ss = decapsulate_mlkem1024(&mlkem_dk, &mlkem_ct).unwrap();
        let (vault_key, auth_key) = derive_keys_pqc(password, &secret_key, &salt, Some(&ss)).unwrap();

        let state = UnlockedSpaceState {
            meta: SpaceMeta {
                id: "space-test".into(),
                name: "Test Sanctuary".into(),
                theme_scene: "assets/synth-beach.webp".into(),
                default_station_query: "Flash FM".into(),
                ephemeral_burner: false,
                cloud_sync_enabled: false,
                sync_endpoint: "https://sync.hartavenuebrowser.tech".into(),
                sync_account_id: String::new(),
                vault_version: 1,
                created_at: 1700000000,
                pqc_suite: default_pqc_suite(),
            },
            payload: VaultPayload {
                logins: vec![VaultLoginItem {
                    id: "login-1".into(),
                    title: "GameRadioDB".into(),
                    domain: "gameradiodb.com".into(),
                    username: "josh".into(),
                    password: "SuperSecretPassword#99".into(),
                    totp_secret: "JBSWY3DPEHPK3PXP".into(),
                    notes: "test".into(),
                    updated_at: 1700000000,
                }],
                ..Default::default()
            },
            vault_key,
            auth_key,
            salt,
            version_etag: 1,
            space_dir: std::env::temp_dir().join("hart-test-unused"),
            mlkem_ct,
            mlkem_dk,
            mldsa_pk,
            mldsa_sk,
        };

        let mut enc = encrypt_vault_payload_pqc(&state, 1).unwrap();
        let (dec_payload, ..) = decrypt_vault_file(&enc, password, &secret_key).unwrap();
        assert_eq!(dec_payload.logins.len(), 1);
        assert_eq!(dec_payload.logins[0].password, "SuperSecretPassword#99");

        // Wrong password must fail
        assert!(decrypt_vault_file(&enc, "WrongPassword123", &secret_key).is_err());

        // Tampering with ciphertext must trigger BLAKE3 / ML-DSA-87 verification failure
        let mut tampered_bytes = B64.decode(&enc.ciphertext_b64).unwrap();
        tampered_bytes[0] ^= 0xff;
        enc.ciphertext_b64 = B64.encode(tampered_bytes);
        assert!(decrypt_vault_file(&enc, password, &secret_key).is_err());
    }

    #[test]
    fn test_fips205_slh_dsa_and_totp_and_antivenom() {
        let att = sign_capsule_slh_dsa(b"hart-avenue-pqc-capsule").unwrap();
        assert_eq!(
            att["signature_standard"],
            "NIST FIPS 205 SLH-DSA-SHAKE-256f (Stateless Hash-Based)"
        );

        let (code, rem) = generate_totp_code("JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!(code.len(), 6);
        assert!(rem >= 1 && rem <= 30);

        let trusted = vec![TrustedAddress {
            id: "1".into(),
            label: "Treasury".into(),
            address: "0x1234567890abcdef1234567890abcdef12345678".into(),
            chain: "EVM".into(),
        }];
        let poison = crate::antivenom::inspect_evm_address(
            "0x1234000000000000000000000000000000005678",
            &trusted,
        );
        assert_eq!(poison.risk_level, "CRITICAL");
    }
}
