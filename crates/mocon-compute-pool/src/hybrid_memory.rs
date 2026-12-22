//! High-Recall Hybrid Episodic & Semantic Long-Term Memory Plugin (`HybridMemoryPlugin`).
//!
//! Combines:
//! 1. BM25-style inverse-document-frequency (IDF) lexical + CJK 2-gram scoring
//! 2. Exact entity / technical identifier tag anchor boosting
//! 3. Mild temporal recency tie-breaking & SHA-256 fact provenance
//!
//! Mounts onto `mocon-kernel` via `mocon-sdk::MoconPlugin` (`MemoryAndKnowledgeSlot`).

use anyhow::{Result, ensure};
use mocon_kernel::{PluginManifest, PluginScope, PluginTier};
use mocon_sdk::MoconPlugin;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, RwLock},
};

/// Persisted long-term episodic or entity fact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub memory_id: String,
    pub category: String,
    pub entity_tags: Vec<String>,
    pub fact: String,
    pub source: String,
    pub created_epoch_secs: u64,
    pub sha256: String,
}

/// Ranked recall hit with hybrid score (millis) and matched anchor diagnostics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecalledMemory {
    pub entry: MemoryEntry,
    pub score_millis: u32,
    pub matched_anchors: Vec<String>,
}

/// Thread-safe hybrid BM25 + CJK bigram + Entity Anchor memory engine plugin.
#[derive(Clone, Default)]
pub struct HybridMemoryPlugin {
    entries: Arc<RwLock<BTreeMap<String, MemoryEntry>>>,
}

impl HybridMemoryPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.entries.read().map(|g| g.len()).unwrap_or(0)
    }

    pub fn list_all(&self) -> Vec<MemoryEntry> {
        self.entries
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn restore_entry(&self, entry: MemoryEntry) -> Result<()> {
        let mut guard = self
            .entries
            .write()
            .map_err(|_| anyhow::anyhow!("hybrid memory lock poisoned"))?;
        guard.insert(entry.memory_id.clone(), entry);
        Ok(())
    }

    /// Stores or updates a long-term memory fact, automatically extracting entity anchors
    /// (such as `RTX-4090`, `SKU-101`, `NAS-01`, `key=value`) alongside explicit `extra_tags`.
    pub fn remember(
        &self,
        fact: &str,
        category: Option<&str>,
        mut extra_tags: Vec<String>,
        source: &str,
        now_epoch_secs: u64,
    ) -> Result<MemoryEntry> {
        let trimmed = fact.trim();
        ensure!(!trimmed.is_empty(), "memory fact cannot be empty");
        let sha = sha256_hex(trimmed.as_bytes());
        let memory_id = format!("mem-{}", &sha[..12]);

        for auto_tag in extract_entity_anchors(trimmed) {
            if !extra_tags.iter().any(|t| t.eq_ignore_ascii_case(&auto_tag)) {
                extra_tags.push(auto_tag);
            }
        }

        let entry = MemoryEntry {
            memory_id: memory_id.clone(),
            category: category.unwrap_or("episodic").to_owned(),
            entity_tags: extra_tags,
            fact: trimmed.to_owned(),
            source: source.to_owned(),
            created_epoch_secs: now_epoch_secs,
            sha256: sha,
        };

        let mut guard = self
            .entries
            .write()
            .map_err(|_| anyhow::anyhow!("hybrid memory lock poisoned"))?;
        guard.insert(memory_id, entry.clone());
        Ok(entry)
    }

    /// Hybrid BM25 IDF + CJK 2-gram + Entity Anchor recall.
    pub fn recall(&self, query: &str, top_k: usize, now_epoch_secs: u64) -> Result<Vec<RecalledMemory>> {
        if top_k == 0 || query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let guard = self
            .entries
            .read()
            .map_err(|_| anyhow::anyhow!("hybrid memory lock poisoned"))?;
        if guard.is_empty() {
            return Ok(Vec::new());
        }

        let q_tokens = tokenize_hybrid(query);
        let q_anchors = extract_entity_anchors(query);
        let total_docs = guard.len() as f64;

        let tokenized_docs: Vec<(&MemoryEntry, Vec<String>)> = guard
            .values()
            .map(|e| {
                let mut combined = e.fact.clone();
                for t in &e.entity_tags {
                    combined.push(' ');
                    combined.push_str(t);
                }
                (e, tokenize_hybrid(&combined))
            })
            .collect();

        let avg_dl = (tokenized_docs.iter().map(|(_, t)| t.len()).sum::<usize>() as f64
            / total_docs)
            .max(1.0);

        // Precompute document frequencies for query tokens
        let mut df_map: BTreeMap<&str, usize> = BTreeMap::new();
        for tok in &q_tokens {
            let df = tokenized_docs
                .iter()
                .filter(|(_, d_toks)| d_toks.iter().any(|dt| dt == tok))
                .count();
            df_map.insert(tok.as_str(), df);
        }

        let k1 = 1.2_f64;
        let b = 0.75_f64;
        let mut scored = Vec::new();

        for (entry, d_toks) in tokenized_docs {
            let dl = d_toks.len().max(1) as f64;
            let mut bm25 = 0.0_f64;
            for tok in &q_tokens {
                let tf = d_toks.iter().filter(|&dt| dt == tok).count() as f64;
                if tf == 0.0 {
                    continue;
                }
                let df = *df_map.get(tok.as_str()).unwrap_or(&0) as f64;
                let idf = (1.0 + (total_docs - df + 0.5) / (df + 0.5)).ln();
                let numer = tf * (k1 + 1.0);
                let denom = tf + k1 * (1.0 - b + b * (dl / avg_dl));
                bm25 += idf * (numer / denom);
            }

            // Exact entity tag & technical anchor boost
            let mut matched_anchors = Vec::new();
            let lower_q = query.to_lowercase();
            for tag in &entry.entity_tags {
                let lower_tag = tag.to_lowercase();
                if lower_q.contains(&lower_tag)
                    || q_anchors.iter().any(|qa| qa.eq_ignore_ascii_case(tag))
                {
                    matched_anchors.push(tag.clone());
                }
            }
            let anchor_boost = (matched_anchors.len() as f64) * 2.5;

            if bm25 <= 0.0 && anchor_boost <= 0.0 {
                continue;
            }

            // Mild temporal recency bonus (up to +0.25 for facts within the last 7 days)
            let age_secs = now_epoch_secs.saturating_sub(entry.created_epoch_secs);
            let recency_bonus = 0.25 / (1.0 + (age_secs as f64 / 604_800.0));
            let total_score = bm25 + anchor_boost + recency_bonus;
            scored.push(RecalledMemory {
                entry: entry.clone(),
                score_millis: (total_score * 1000.0).round() as u32,
                matched_anchors,
            });
        }

        scored.sort_by(|a, b| {
            b.score_millis
                .cmp(&a.score_millis)
                .then_with(|| b.entry.created_epoch_secs.cmp(&a.entry.created_epoch_secs))
                .then_with(|| a.entry.memory_id.cmp(&b.entry.memory_id))
        });
        scored.truncate(top_k);
        Ok(scored)
    }
}

impl MoconPlugin for HybridMemoryPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "memory-hybrid-engine".to_owned(),
            title: "High-Recall Hybrid Episodic & Entity Memory".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("memory.hybrid.episodic", 1, BTreeMap::new())?;
        scope.register_tool(
            "remember_fact",
            "Persist an important user preference, device fact, or project decision into long-term hybrid memory",
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        scope.register_tool(
            "recall_memory",
            "Recall verified long-term facts using hybrid BM25 + entity anchor search",
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        scope.register_ui_contribution(
            "console.pool",
            "Hybrid Long-Term Memory Engine",
            json!({
                "engine": "bm25-cjk-bigram-entity-anchor",
                "entries": self.count()
            }),
        );
        Ok(())
    }
}

fn extract_entity_anchors(text: &str) -> Vec<String> {
    let mut anchors = Vec::new();
    for raw_tok in text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '，' | '；' | '。' | '(' | ')' | '[' | ']' | '"' | '\'')
    }) {
        let tok = raw_tok.trim_matches(|c: char| c == '.' || c == ':');
        if tok.len() < 3 {
            continue;
        }
        let has_digit = tok.chars().any(|c| c.is_ascii_digit());
        let has_alpha = tok.chars().any(|c| c.is_ascii_alphabetic());
        let has_sep = tok.contains('-') || tok.contains('_') || tok.contains('=');
        if (has_alpha && has_digit) || (has_alpha && has_sep) {
            anchors.push(tok.to_owned());
        }
    }
    anchors
}

fn tokenize_hybrid(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for seg in text
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|s| !s.is_empty())
    {
        let lower = seg.to_lowercase();
        out.push(lower.clone());
        let chars: Vec<char> = lower.chars().collect();
        if chars.iter().any(|c| !c.is_ascii()) && chars.len() >= 2 {
            for win in chars.windows(2) {
                out.push(win.iter().collect());
            }
        }
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
