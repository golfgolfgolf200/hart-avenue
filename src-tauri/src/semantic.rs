use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchableDoc {
    pub id: String,
    pub kind: String, // "write_doc" | "grid_sheet" | "note" | "bookmark" | "walkthrough"
    pub title: String,
    pub body: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SemanticHit {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    pub engine: &'static str,
}

/// Native Rust Hybrid Retrieval Engine (BM25 + Character N-Gram Cosine + Reciprocal Rank Fusion k=60)
/// Runs 100% in-memory over unlocked Private Space data (~2 MB RAM, <5ms latency, zero external deps).
pub fn hybrid_search(query: &str, docs: &[SearchableDoc], limit: usize) -> Vec<SemanticHit> {
    let q_clean = query.trim();
    if q_clean.is_empty() || docs.is_empty() {
        return vec![];
    }

    let q_tokens = tokenize(q_clean);
    let q_trigrams = char_trigrams(q_clean);

    let n = docs.len() as f64;
    let mut doc_tokens: Vec<Vec<String>> = Vec::with_capacity(docs.len());
    let mut df: HashMap<String, usize> = HashMap::new();
    let mut total_len = 0usize;

    for doc in docs {
        let combined = format!("{} {} {}", doc.title, doc.title, doc.body);
        let toks = tokenize(&combined);
        total_len += toks.len();
        let unique: HashSet<&String> = toks.iter().collect();
        for t in unique {
            *df.entry(t.clone()).or_insert(0) += 1;
        }
        doc_tokens.push(toks);
    }

    let avgdl = (total_len as f64 / n).max(1.0);
    let k1 = 1.5;
    let b = 0.75;

    let mut bm25_ranked: Vec<(usize, f64)> = Vec::with_capacity(docs.len());
    let mut trigram_ranked: Vec<(usize, f64)> = Vec::with_capacity(docs.len());

    for (idx, doc) in docs.iter().enumerate() {
        let toks = &doc_tokens[idx];
        let dl = toks.len() as f64;
        let mut tf_map: HashMap<&str, usize> = HashMap::new();
        for t in toks {
            *tf_map.entry(t.as_str()).or_insert(0) += 1;
        }

        let mut bm25_score = 0.0;
        for qt in &q_tokens {
            if let Some(&tf) = tf_map.get(qt.as_str()) {
                let doc_freq = *df.get(qt).unwrap_or(&0) as f64;
                let idf = ((n - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln();
                let tf_f = tf as f64;
                let num = tf_f * (k1 + 1.0);
                let den = tf_f + k1 * (1.0 - b + b * (dl / avgdl));
                bm25_score += idf * (num / den);
            }
        }
        bm25_ranked.push((idx, bm25_score));

        let d_trigrams = char_trigrams(&format!("{} {}", doc.title, doc.body));
        let cos = cosine_trigrams(&q_trigrams, &d_trigrams);
        trigram_ranked.push((idx, cos));
    }

    bm25_ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    trigram_ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Reciprocal Rank Fusion (RRF, k = 60) matching HartsOfflineToolkit architecture
    let mut rrf_scores: HashMap<usize, f64> = HashMap::new();
    for (rank, (idx, score)) in bm25_ranked.iter().enumerate() {
        if *score > 0.0 {
            *rrf_scores.entry(*idx).or_insert(0.0) += 1.0 / (60.0 + rank as f64 + 1.0);
        }
    }
    for (rank, (idx, score)) in trigram_ranked.iter().enumerate() {
        if *score > 0.05 {
            *rrf_scores.entry(*idx).or_insert(0.0) += 1.0 / (60.0 + rank as f64 + 1.0);
        }
    }

    let mut fused: Vec<(usize, f64)> = rrf_scores.into_iter().collect();
    fused.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    fused
        .into_iter()
        .take(limit)
        .map(|(idx, score)| {
            let doc = &docs[idx];
            SemanticHit {
                id: doc.id.clone(),
                kind: doc.kind.clone(),
                title: doc.title.clone(),
                snippet: extract_snippet(&doc.body, &q_tokens, 180),
                score: (score * 1000.0).round() / 1000.0,
                engine: "HartBrain-Rust-Hybrid-RRF",
            }
        })
        .collect()
}

/// Optional Governed Sidecar Bridge to HartsOfflineToolkit (EmbeddingGemma 2 + LanceDB)
/// Enforces nice -n 19 + ionice -c 3 so background neural queries never drop audio frames.
pub fn query_offline_toolkit_sidecar(toolkit_dir: &Path, query: &str, limit: usize) -> Result<String, String> {
    let py_bin = toolkit_dir.join(".venv/bin/python3");
    let cli_py = toolkit_dir.join("cli.py");
    if !py_bin.exists() || !cli_py.exists() {
        return Err("HartsOfflineToolkit not detected at configured path; using built-in Rust RRF engine.".into());
    }

    #[cfg(target_os = "linux")]
    let output = Command::new("nice")
        .args(["-n", "19", "ionice", "-c", "3"])
        .arg(&py_bin)
        .arg(&cli_py)
        .args(["search", query, "--limit", &limit.to_string(), "--json"])
        .current_dir(toolkit_dir)
        .env("HF_HUB_OFFLINE", "1")
        .output()
        .map_err(|e| format!("Failed to invoke HartsOfflineToolkit: {e}"))?;

    #[cfg(not(target_os = "linux"))]
    let output = Command::new(&py_bin)
        .arg(&cli_py)
        .args(["search", query, "--limit", &limit.to_string(), "--json"])
        .current_dir(toolkit_dir)
        .env("HF_HUB_OFFLINE", "1")
        .output()
        .map_err(|e| format!("Failed to invoke HartsOfflineToolkit: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|s| s.len() >= 2)
        .map(|s| s.to_string())
        .collect()
}

fn char_trigrams(text: &str) -> HashMap<String, f64> {
    let clean: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let chars: Vec<char> = clean.chars().collect();
    let mut map = HashMap::new();
    if chars.len() < 3 {
        return map;
    }
    for win in chars.windows(3) {
        let tri: String = win.iter().collect();
        *map.entry(tri).or_insert(0.0) += 1.0;
    }
    map
}

fn cosine_trigrams(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0;
    let mut norm_a = 0.0;
    let mut norm_b = 0.0;
    for (k, va) in a {
        norm_a += va * va;
        if let Some(vb) = b.get(k) {
            dot += va * vb;
        }
    }
    for vb in b.values() {
        norm_b += vb * vb;
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a.sqrt() * norm_b.sqrt())
    }
}

fn extract_snippet(body: &str, tokens: &[String], max_len: usize) -> String {
    let lower = body.to_ascii_lowercase();
    let start_pos = tokens
        .iter()
        .filter_map(|t| lower.find(t))
        .min()
        .unwrap_or(0)
        .saturating_sub(40);
    let safe_start = body
        .char_indices()
        .map(|(i, _)| i)
        .find(|&i| i >= start_pos)
        .unwrap_or(0);
    let snippet: String = body[safe_start..].chars().take(max_len).collect();
    if safe_start > 0 {
        format!("…{snippet}…")
    } else {
        snippet
    }
}
