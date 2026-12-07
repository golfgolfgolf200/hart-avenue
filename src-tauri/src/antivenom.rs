use serde::{Deserialize, Serialize};
use tiny_keccak::{Hasher, Keccak};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedAddress {
    pub id: String,
    pub label: String,
    pub address: String,
    pub chain: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AddressInspection {
    pub valid_evm: bool,
    pub checksummed: String,
    pub prefix_4: String,
    pub middle_focus: String,
    pub suffix_4: String,
    pub visual_blocks: Vec<String>,
    pub matched_contact: Option<String>,
    pub vanity_poison_alert: Option<String>,
    pub risk_level: &'static str,
}

pub fn inspect_evm_address(raw: &str, trusted: &[TrustedAddress]) -> AddressInspection {
    let trimmed = raw.trim();

    if trimmed.contains("BEGIN PGP MESSAGE") || trimmed.contains("BEGIN PGP PUBLIC KEY") {
        return AddressInspection {
            valid_evm: false,
            checksummed: "CLASSICAL_PGP_BLOCK".to_string(),
            prefix_4: "PGP".to_string(),
            middle_focus: "RSA/ECC Asymmetric Envelope".to_string(),
            suffix_4: "RISK".to_string(),
            visual_blocks: vec!["#FB7185".into(), "#E11D48".into(), "#9F1239".into(), "#FB7185".into(), "#E11D48".into()],
            matched_contact: None,
            vanity_poison_alert: Some(
                "QUANTUM EXPOSURE ALERT: Classical RSA/ECC PGP encryption is vulnerable to harvest-now-decrypt-later attacks. Use SimpleX Chat (PQDR), Apple PQ3, or Signal (PQXDH+SPQR) for sensitive communications.".to_string(),
            ),
            risk_level: "CRITICAL",
        };
    }

    let lower_btc = trimmed.to_ascii_lowercase();
    if lower_btc.starts_with("bc1p") && lower_btc.len() >= 58 {
        let hash = blake3::hash(lower_btc.as_bytes());
        let b = hash.as_bytes();
        return AddressInspection {
            valid_evm: false,
            checksummed: trimmed.to_string(),
            prefix_4: trimmed[..6].to_string(),
            middle_focus: trimmed[6..trimmed.len() - 6].to_string(),
            suffix_4: trimmed[trimmed.len() - 6..].to_string(),
            visual_blocks: (0..5)
                .map(|i| format!("#{:02X}{:02X}{:02X}", b[i * 3], b[i * 3 + 1], b[i * 3 + 2]))
                .collect(),
            matched_contact: None,
            vanity_poison_alert: Some(
                "QUANTUM WARNING (BTC TAPROOT P2TR): bc1p... embeds a raw tweaked public key directly on-chain without hash hiding. Move funds to a fresh, single-use Native SegWit (bc1q...) address until Bitcoin's post-quantum upgrade deploys.".to_string(),
            ),
            risk_level: "WARNING",
        };
    }
    if lower_btc.starts_with("bc1q") && lower_btc.len() >= 42 {
        let hash = blake3::hash(lower_btc.as_bytes());
        let b = hash.as_bytes();
        let matched = trusted
            .iter()
            .find(|c| c.address.trim().eq_ignore_ascii_case(trimmed))
            .map(|c| c.label.clone());
        return AddressInspection {
            valid_evm: false,
            checksummed: trimmed.to_string(),
            prefix_4: trimmed[..6].to_string(),
            middle_focus: trimmed[6..trimmed.len() - 6].to_string(),
            suffix_4: trimmed[trimmed.len() - 6..].to_string(),
            visual_blocks: (0..5)
                .map(|i| format!("#{:02X}{:02X}{:02X}", b[i * 3], b[i * 3 + 1], b[i * 3 + 2]))
                .collect(),
            matched_contact: matched,
            vanity_poison_alert: Some(
                "PQC HYGIENE NOTE (NATIVE SEGWIT bc1q): Public key is shielded behind SHA-256 + RIPEMD-160 while unspent. Never reuse this address after spending.".to_string(),
            ),
            risk_level: "VERIFIED",
        };
    }

    let hex_part = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or("");
    let is_valid = hex_part.len() == 40 && hex_part.chars().all(|c| c.is_ascii_hexdigit());

    if !is_valid {
        return AddressInspection {
            valid_evm: false,
            checksummed: trimmed.to_string(),
            prefix_4: String::new(),
            middle_focus: String::new(),
            suffix_4: String::new(),
            visual_blocks: vec![],
            matched_contact: None,
            vanity_poison_alert: None,
            risk_level: "NON_EVM",
        };
    }

    let lower_hex = hex_part.to_ascii_lowercase();
    let checksummed = to_eip55(&lower_hex);
    let prefix_4 = format!("0x{}", &checksummed[2..6]);
    let suffix_4 = checksummed[38..42].to_string();
    let middle_focus = checksummed[6..38].to_string();

    let b3 = blake3::hash(lower_hex.as_bytes());
    let digest = b3.as_bytes();

    let mut visual_blocks = Vec::with_capacity(5);
    for i in 0..5 {
        let r = digest[i * 3];
        let g = digest[i * 3 + 1];
        let b = digest[i * 3 + 2];
        visual_blocks.push(format!("#{:02X}{:02X}{:02X}", r, g, b));
    }

    let mut matched_contact = None;
    let mut vanity_poison_alert = None;

    for contact in trusted {
        let c_clean = contact
            .address
            .trim()
            .strip_prefix("0x")
            .or_else(|| contact.address.trim().strip_prefix("0X"))
            .unwrap_or("")
            .to_ascii_lowercase();

        if c_clean.len() != 40 {
            continue;
        }
        if c_clean == lower_hex {
            matched_contact = Some(contact.label.clone());
            vanity_poison_alert = None;
            break;
        }
        let same_prefix = c_clean[..4] == lower_hex[..4];
        let same_suffix = c_clean[36..] == lower_hex[36..];
        if same_prefix && same_suffix {
            vanity_poison_alert = Some(format!(
                "CRITICAL VANITY POISONING TRAP: Matches prefix 0x{} and suffix {} of trusted contact '{}', but middle bytes differ!",
                &lower_hex[..4],
                &lower_hex[36..],
                contact.label
            ));
        } else if (same_prefix || same_suffix) && vanity_poison_alert.is_none() {
            vanity_poison_alert = Some(format!(
                "WARNING: Shares boundary characters with trusted contact '{}'. Verify middle characters before signing.",
                contact.label
            ));
        }
    }

    let risk_level = if vanity_poison_alert
        .as_deref()
        .map(|s| s.starts_with("CRITICAL"))
        .unwrap_or(false)
    {
        "CRITICAL"
    } else if vanity_poison_alert.is_some() {
        "WARNING"
    } else if matched_contact.is_some() {
        "VERIFIED"
    } else {
        "UNKNOWN"
    };

    AddressInspection {
        valid_evm: true,
        checksummed,
        prefix_4,
        middle_focus,
        suffix_4,
        visual_blocks,
        matched_contact,
        vanity_poison_alert,
        risk_level,
    }
}

fn to_eip55(lower_hex: &str) -> String {
    let mut keccak = Keccak::v256();
    let mut hash = [0u8; 32];
    keccak.update(lower_hex.as_bytes());
    keccak.finalize(&mut hash);

    let mut out = String::with_capacity(42);
    out.push_str("0x");
    for (i, ch) in lower_hex.chars().enumerate() {
        let nibble = if i % 2 == 0 {
            hash[i / 2] >> 4
        } else {
            hash[i / 2] & 0x0f
        };
        if ch.is_ascii_alphabetic() && nibble >= 8 {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push(ch);
        }
    }
    out
}
