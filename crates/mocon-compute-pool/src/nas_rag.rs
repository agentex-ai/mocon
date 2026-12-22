//! Homelab / NAS verifiable private RAG plugin suite.
//!
//! Indexes private local/NAS markdown and text documents with SHA-256 content integrity
//! and 1-based line numbers, mounts onto [`mocon_kernel::Kernel`] via [`mocon_sdk::MoconPlugin`],
//! and enforces `Privacy-Strict` cloud egress protection.

use anyhow::{Context, Result, bail, ensure};
use mocon_kernel::{HookInterceptor, HookPoint, PluginManifest, PluginScope, PluginTier};
use mocon_protocol::{HookDecision, RagQuery, VerifiedCitation};
use mocon_sdk::{MoconPlugin, RagSourcePlugin};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::{Arc, RwLock},
};

#[derive(Clone)]
struct IndexedDocument {
    path: String,
    sha256: String,
    lines: Vec<String>,
}

/// Egress DLP guard preventing raw Homelab NAS excerpts from leaving local infrastructure
/// when a request is tagged `privacy_strict = true`.
struct NasPrivacyEgressGuard;

impl HookInterceptor for NasPrivacyEgressGuard {
    fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let privacy_strict = payload
            .get("privacy_strict")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let target_is_cloud = payload
            .get("target_is_cloud")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if privacy_strict && target_is_cloud {
            return Ok(HookDecision::Deny {
                reason: "Homelab NAS private RAG excerpt blocked from cloud egress under Privacy-Strict policy".into(),
            });
        }
        Ok(HookDecision::Continue)
    }
}

/// First-party flagship BYOC plugin: Homelab / NAS Private Verifiable Knowledge Vault.
#[derive(Clone)]
pub struct HomelabNasRagPlugin {
    collection_id: String,
    docs: Arc<RwLock<BTreeMap<String, IndexedDocument>>>,
}

impl HomelabNasRagPlugin {
    pub fn new(collection_id: impl Into<String>) -> Self {
        Self {
            collection_id: collection_id.into(),
            docs: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }

    pub fn document_count(&self) -> usize {
        self.docs.read().map(|d| d.len()).unwrap_or(0)
    }

    /// Indexes or updates a private document and computes its canonical SHA-256 hex digest.
    pub fn upsert_document(&self, path: impl Into<String>, content: &str) -> Result<String> {
        let path = path.into();
        ensure!(!path.trim().is_empty(), "document path cannot be empty");
        let sha256 = sha256_hex(content.as_bytes());
        let lines: Vec<String> = content.lines().map(str::to_owned).collect();
        let mut guard = self
            .docs
            .write()
            .map_err(|_| anyhow::anyhow!("NAS RAG index lock poisoned"))?;
        guard.insert(
            path.clone(),
            IndexedDocument {
                path,
                sha256: sha256.clone(),
                lines,
            },
        );
        Ok(sha256)
    }

    /// Recursively scans a Homelab / NAS directory and incrementally indexes UTF-8 text documents
    /// (`.md`, `.txt`, `.toml`, `.json`, `.csv`, `.tsv`, `.rs`, `.py`, `.log`), skipping unchanged files
    /// whose SHA-256 already matches the in-memory index.
    ///
    /// Returns `(indexed_or_updated_files, skipped_unchanged_files)` plus the newly indexed `(rel_path, sha256, content)` tuples.
    pub fn index_directory(
        &self,
        root_dir: &Path,
        max_files: usize,
        max_file_bytes: u64,
    ) -> Result<(usize, usize, Vec<(String, String, String)>)> {
        ensure!(
            root_dir.is_dir(),
            "NAS directory '{}' does not exist",
            root_dir.display()
        );
        let mut updated = 0usize;
        let mut skipped = 0usize;
        let mut changed_docs = Vec::new();
        let mut scanned = 0usize;
        self.walk_dir_incremental(
            root_dir,
            root_dir,
            max_files,
            max_file_bytes,
            &mut scanned,
            &mut updated,
            &mut skipped,
            &mut changed_docs,
        )?;
        Ok((updated, skipped, changed_docs))
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_dir_incremental(
        &self,
        root: &Path,
        current: &Path,
        max_files: usize,
        max_file_bytes: u64,
        scanned: &mut usize,
        updated: &mut usize,
        skipped: &mut usize,
        changed_docs: &mut Vec<(String, String, String)>,
    ) -> Result<()> {
        const TEXT_EXTS: &[&str] = &[
            "md", "txt", "toml", "json", "csv", "tsv", "rs", "py", "js", "ts", "yaml", "yml", "log",
        ];
        const BINARY_DOC_EXTS: &[&str] = &["pdf", "docx", "xlsx", "pptx"];
        for entry in fs::read_dir(current)? {
            if *scanned >= max_files {
                break;
            }
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let meta = entry.metadata()?;
            if meta.is_dir() {
                self.walk_dir_incremental(
                    root,
                    &path,
                    max_files,
                    max_file_bytes,
                    scanned,
                    updated,
                    skipped,
                    changed_docs,
                )?;
            } else if meta.is_file() && meta.len() <= max_file_bytes {
                let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                let rel = path
                    .strip_prefix(root)?
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");

                if ext.eq_ignore_ascii_case("zim") {
                    let Ok(raw) = fs::read(&path) else {
                        continue;
                    };
                    let Ok(articles) = parse_zim_articles(&raw) else {
                        continue;
                    };
                    *scanned += 1;
                    for art in articles {
                        let vpath = format!("zim://{rel}/{}", art.url);
                        let doc_text = format!("# {}\n{}", art.title, art.body_text);
                        let new_sha = sha256_hex(doc_text.as_bytes());
                        let already_same = self
                            .docs
                            .read()
                            .ok()
                            .and_then(|g| g.get(&vpath).map(|d| d.sha256 == new_sha))
                            .unwrap_or(false);
                        if already_same {
                            *skipped += 1;
                        } else {
                            self.upsert_document(vpath.clone(), &doc_text)?;
                            *updated += 1;
                            changed_docs.push((vpath, new_sha, doc_text));
                        }
                    }
                    continue;
                }

                let is_text = TEXT_EXTS.iter().any(|a| ext.eq_ignore_ascii_case(a));
                let is_bin_doc = BINARY_DOC_EXTS.iter().any(|a| ext.eq_ignore_ascii_case(a));
                if !is_text && !is_bin_doc {
                    continue;
                }
                let content = if is_text {
                    let Ok(s) = fs::read_to_string(&path) else {
                        continue;
                    };
                    s
                } else {
                    let Ok(raw) = fs::read(&path) else {
                        continue;
                    };
                    let Ok(extracted) = extract_structured_document_text(ext, &raw) else {
                        continue;
                    };
                    if extracted.trim().is_empty() {
                        continue;
                    }
                    extracted
                };

                *scanned += 1;
                let new_sha = sha256_hex(content.as_bytes());
                let already_same = self
                    .docs
                    .read()
                    .ok()
                    .and_then(|g| g.get(&rel).map(|d| d.sha256 == new_sha))
                    .unwrap_or(false);
                if already_same {
                    *skipped += 1;
                } else {
                    self.upsert_document(rel.clone(), &content)?;
                    *updated += 1;
                    changed_docs.push((rel, new_sha, content));
                }
            }
        }
        Ok(())
    }

    /// Directly ingests all articles from an offline Kiwix ZIM (`ZIM\x04`) archive byte slice
    /// into this verifiable RAG vault under `zim://<archive_name>/<article_url>`.
    pub fn ingest_zim_bytes(&self, archive_name: &str, zim_bytes: &[u8]) -> Result<usize> {
        let articles = parse_zim_articles(zim_bytes)?;
        let mut count = 0usize;
        for art in articles {
            let vpath = format!("zim://{}/{}", archive_name.trim_matches('/'), art.url);
            let doc_text = format!("# {}\n{}", art.title, art.body_text);
            self.upsert_document(vpath, &doc_text)?;
            count += 1;
        }
        Ok(count)
    }

    /// Directly ingests a binary Office (`.docx`, `.xlsx`, `.pptx`) or `.pdf` document with SHA-256 provenance.
    pub fn ingest_binary_document(&self, virtual_path: &str, raw_bytes: &[u8]) -> Result<String> {
        let ext = Path::new(virtual_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        let extracted = extract_structured_document_text(ext, raw_bytes)?;
        ensure!(
            !extracted.trim().is_empty(),
            "no extractable text found in '{virtual_path}'"
        );
        self.upsert_document(virtual_path.to_owned(), &extracted)
    }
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

fn tokenize_query(query: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for word in query
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|s| !s.is_empty())
    {
        let lower = word.to_lowercase();
        tokens.push(lower.clone());
        // Add 2-char bigrams for CJK phrases without spaces so Chinese NAS queries recall reliably.
        let chars: Vec<char> = lower.chars().collect();
        if chars.iter().any(|c| !c.is_ascii()) && chars.len() >= 2 {
            for win in chars.windows(2) {
                tokens.push(win.iter().collect());
            }
        }
    }
    tokens.sort();
    tokens.dedup();
    tokens
}

impl MoconPlugin for HomelabNasRagPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut permissions = BTreeSet::new();
        permissions.insert("fs:read:nas-authorized-vault".to_owned());
        PluginManifest {
            id: format!("homelab-nas-rag-{}", self.collection_id),
            title: "Homelab NAS Private Verifiable RAG".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions,
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        let mut meta = BTreeMap::new();
        meta.insert("collection_id".into(), Value::String(self.collection_id.clone()));
        meta.insert("verifiable_sha256".into(), Value::Bool(true));

        scope.register_capability(format!("rag.nas.{}", self.collection_id), 1, meta)?;
        scope.register_tool(
            format!("query_nas_{}", self.collection_id.replace('-', "_")),
            "Search private NAS documents with single-string natural language query and verifiable line citations",
            true,
            json!({
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": "Natural language query, e.g. '查找阵列 SMART 告警阈值，最多3条'"
                    }
                },
                "required": ["text"]
            }),
        )?;
        scope.register_hook(
            HookPoint::SecurityPreEgress,
            200,
            Arc::new(NasPrivacyEgressGuard),
        );
        scope.register_ui_contribution(
            "console.pool",
            "Homelab NAS Private RAG Vault",
            json!({
                "collection_id": self.collection_id,
                "indexed_documents": self.document_count(),
                "privacy_mode": "local-verified-sha256"
            }),
        );
        Ok(())
    }
}

impl RagSourcePlugin for HomelabNasRagPlugin {
    fn collection_id(&self) -> &str {
        &self.collection_id
    }

    fn search(&self, query: &RagQuery) -> Result<Vec<VerifiedCitation>> {
        let tokens = tokenize_query(&query.query);
        if tokens.is_empty() || query.top_k == 0 {
            return Ok(Vec::new());
        }

        let guard = self
            .docs
            .read()
            .map_err(|_| anyhow::anyhow!("NAS RAG index lock poisoned"))?;

        let mut hits = Vec::new();
        for doc in guard.values() {
            for (idx, line) in doc.lines.iter().enumerate() {
                let lower_line = line.to_lowercase();
                let matched = tokens
                    .iter()
                    .filter(|tok| lower_line.contains(tok.as_str()))
                    .count();
                if matched == 0 {
                    continue;
                }
                let start = idx.saturating_sub(1);
                let end = (idx + 1).min(doc.lines.len().saturating_sub(1));
                let excerpt = doc.lines[start..=end].join("\n");
                let score_millis = ((matched * 1000) / tokens.len().max(1)) as u32;
                hits.push(VerifiedCitation {
                    collection_id: self.collection_id.clone(),
                    document_path: doc.path.clone(),
                    content_sha256: doc.sha256.clone(),
                    line_start: start + 1,
                    line_end: end + 1,
                    verbatim_excerpt: excerpt,
                    score_millis,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score_millis
                .cmp(&a.score_millis)
                .then_with(|| a.document_path.cmp(&b.document_path))
                .then_with(|| a.line_start.cmp(&b.line_start))
        });
        hits.truncate(query.top_k);
        Ok(hits)
    }

    fn verify_citation(&self, citation: &VerifiedCitation) -> Result<bool> {
        if citation.collection_id != self.collection_id
            || citation.line_start == 0
            || citation.line_end < citation.line_start
        {
            return Ok(false);
        }
        let guard = self
            .docs
            .read()
            .map_err(|_| anyhow::anyhow!("NAS RAG index lock poisoned"))?;
        let Some(doc) = guard.get(&citation.document_path) else {
            return Ok(false);
        };
        if doc.sha256 != citation.content_sha256 || citation.line_end > doc.lines.len() {
            return Ok(false);
        }
        let expected = doc.lines[(citation.line_start - 1)..citation.line_end].join("\n");
        Ok(expected == citation.verbatim_excerpt)
    }
}

/// Summary produced by `Max-Frontier` (`consult_model`-style) local evidence pre-distillation
/// before sending private NAS evidence to expensive Frontier Cloud models.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CompressedCloudEvidence {
    pub distilled_context: String,
    pub original_chars: usize,
    pub compressed_chars: usize,
    pub estimated_tokens_saved: u64,
    pub compression_ratio_bps: u32,
    pub citations_preserved: usize,
}

/// Distills raw multi-line [`VerifiedCitation`] excerpts locally by stripping decorative/empty filler lines
/// and retaining the highest query-keyword-density lines alongside exact `[path Lstart-Lend sha256:...]` anchors.
pub fn compress_citations_for_cloud(
    query: &str,
    citations: &[VerifiedCitation],
    max_lines_per_citation: usize,
) -> CompressedCloudEvidence {
    if citations.is_empty() {
        return CompressedCloudEvidence {
            distilled_context: String::new(),
            original_chars: 0,
            compressed_chars: 0,
            estimated_tokens_saved: 0,
            compression_ratio_bps: 10_000,
            citations_preserved: 0,
        };
    }

    let q_terms: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    let q_chars: Vec<char> = query
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    let cap = max_lines_per_citation.max(1);
    let mut original_chars = 0usize;
    let mut blocks = Vec::new();

    for c in citations {
        let header = format!(
            "[{} L{}-L{} sha256:{}]",
            c.document_path,
            c.line_start,
            c.line_end,
            &c.content_sha256[..12.min(c.content_sha256.len())]
        );
        original_chars += header.len() + 1 + c.verbatim_excerpt.len() + 5;

        let mut scored_lines: Vec<(usize, usize, &str)> = c
            .verbatim_excerpt
            .lines()
            .enumerate()
            .filter_map(|(idx, line)| {
                let trimmed = line.trim();
                if trimmed.is_empty()
                    || trimmed.chars().all(|ch| matches!(ch, '-' | '=' | '*' | '#' | '`'))
                {
                    return None;
                }
                let lower = trimmed.to_lowercase();
                let mut score = 0usize;
                for term in &q_terms {
                    if lower.contains(term) {
                        score += 4;
                    }
                }
                for bg in q_chars.windows(2) {
                    let pat: String = bg.iter().collect();
                    if lower.contains(&pat) {
                        score += 1;
                    }
                }
                if trimmed.chars().any(|ch| ch.is_ascii_digit()) {
                    score += 1; // Preserve quantitative thresholds / metrics
                }
                Some((idx, score, trimmed))
            })
            .collect();

        scored_lines.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored_lines.truncate(cap);
        // Restore original reading order among selected high-density lines
        scored_lines.sort_by_key(|item| item.0);

        let kept: Vec<&str> = if scored_lines.is_empty() {
            c.verbatim_excerpt.lines().take(1).map(str::trim).collect()
        } else {
            scored_lines.into_iter().map(|(_, _, l)| l).collect()
        };
        blocks.push(format!("{header}\n{}", kept.join("\n")));
    }

    let distilled_context = blocks.join("\n---\n");
    let compressed_chars = distilled_context.len();
    let saved_chars = original_chars.saturating_sub(compressed_chars);
    let estimated_tokens_saved = (saved_chars as u64) / 4;
    let compression_ratio_bps = if original_chars == 0 {
        10_000
    } else {
        (((compressed_chars as u64).saturating_mul(10_000)) / (original_chars as u64))
            .min(10_000) as u32
    };

    CompressedCloudEvidence {
        distilled_context,
        original_chars,
        compressed_chars,
        estimated_tokens_saved,
        compression_ratio_bps,
        citations_preserved: citations.len(),
    }
}

// ============================================================================
// Offline Kiwix ZIM (`ZIM\x04`, magic 0x044d495a) Reader, Builder & RAG Plugin
// ============================================================================

const ZIM_MAGIC: u32 = 0x044d_495a;

/// Extracted article entry from an OpenZIM / Kiwix `.zim` offline archive.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ZimArticleEntry {
    pub namespace: char,
    pub url: String,
    pub title: String,
    pub mime_type: String,
    pub body_text: String,
}

/// Dedicated `RagSourceSlot` plugin serving offline Kiwix `.zim` encyclopedias & doc bundles.
#[derive(Clone)]
pub struct ZimArchiveRagPlugin {
    inner: HomelabNasRagPlugin,
    archive_label: String,
}

impl ZimArchiveRagPlugin {
    pub fn from_zim_bytes(
        collection_id: impl Into<String>,
        archive_label: impl Into<String>,
        zim_bytes: &[u8],
    ) -> Result<Self> {
        let collection_id = collection_id.into();
        let archive_label = archive_label.into();
        let inner = HomelabNasRagPlugin::new(collection_id);
        inner.ingest_zim_bytes(&archive_label, zim_bytes)?;
        Ok(Self {
            inner,
            archive_label,
        })
    }

    pub fn article_count(&self) -> usize {
        self.inner.document_count()
    }
}

impl MoconPlugin for ZimArchiveRagPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: format!("zim-rag-{}", self.inner.collection_id()),
            title: format!("Kiwix ZIM Offline Archive ({})", self.archive_label),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::from(["fs:read:zim-archive".to_owned()]),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        let mut meta = BTreeMap::new();
        meta.insert(
            "collection_id".into(),
            Value::String(self.inner.collection_id().to_owned()),
        );
        meta.insert("format".into(), Value::String("openzim-v6".to_owned()));
        meta.insert("articles".into(), json!(self.article_count()));
        scope.register_capability(format!("rag.zim.{}", self.inner.collection_id()), 1, meta)?;
        scope.register_ui_contribution(
            "console.pool",
            format!("Kiwix ZIM Vault · {}", self.archive_label),
            json!({
                "kind": "metrics",
                "archive": self.archive_label,
                "indexed_articles": self.article_count(),
                "verifiable_sha256": true,
            }),
        );
        Ok(())
    }
}

impl RagSourcePlugin for ZimArchiveRagPlugin {
    fn collection_id(&self) -> &str {
        self.inner.collection_id()
    }

    fn search(&self, query: &RagQuery) -> Result<Vec<VerifiedCitation>> {
        self.inner.search(query)
    }

    fn verify_citation(&self, citation: &VerifiedCitation) -> Result<bool> {
        self.inner.verify_citation(citation)
    }
}

/// Parses articles from a spec-compliant OpenZIM (`ZIM\x04`, 80-byte header) binary archive.
/// Supports uncompressed clusters (`comp = 0 | 1`) and zlib/deflate clusters (`comp = 2`).
pub fn parse_zim_articles(data: &[u8]) -> Result<Vec<ZimArticleEntry>> {
    ensure!(data.len() >= 80, "ZIM archive truncated (< 80-byte header)");
    let magic = read_u32_le(data, 0)?;
    ensure!(
        magic == ZIM_MAGIC,
        "invalid ZIM magic 0x{magic:08x} (expected 0x{ZIM_MAGIC:08x})"
    );
    let article_count = read_u32_le(data, 24)? as usize;
    let cluster_count = read_u32_le(data, 28)? as usize;
    let url_ptr_pos = read_u64_le(data, 32)? as usize;
    let cluster_ptr_pos = read_u64_le(data, 48)? as usize;
    let mime_list_pos = read_u64_le(data, 56)? as usize;

    // 1. Parse NUL-separated MIME type table terminated by empty string
    let mut mimes = Vec::new();
    let mut pos = mime_list_pos;
    while pos < data.len() {
        let (s, next) = read_cstring(data, pos)?;
        pos = next;
        if s.is_empty() {
            break;
        }
        mimes.push(s);
        if mimes.len() > 1024 {
            break;
        }
    }

    // 2. Read cluster pointer table
    let mut cluster_offsets = Vec::with_capacity(cluster_count.min(65_536));
    for i in 0..cluster_count.min(65_536) {
        let off = read_u64_le(data, cluster_ptr_pos + i * 8)? as usize;
        cluster_offsets.push(off);
    }

    // 3. Walk URL pointer list and decode textual content entries (`A` / `C` namespaces)
    let mut articles = Vec::new();
    for i in 0..article_count.min(100_000) {
        let dirent_off = read_u64_le(data, url_ptr_pos + i * 8)? as usize;
        if dirent_off + 16 > data.len() {
            continue;
        }
        let mime_idx = read_u16_le(data, dirent_off)?;
        if mime_idx >= 0xfffd {
            // Redirect (0xffff), LinkTarget (0xfffe), Deleted (0xfffd)
            continue;
        }
        let param_len = data[dirent_off + 2] as usize;
        let namespace = data[dirent_off + 3] as char;
        if !matches!(namespace, 'A' | 'C') {
            continue;
        }
        let cluster_num = read_u32_le(data, dirent_off + 8)? as usize;
        let blob_num = read_u32_le(data, dirent_off + 12)? as usize;
        let str_start = dirent_off + 16 + param_len;
        let (url, after_url) = read_cstring(data, str_start)?;
        let (title_raw, _) = read_cstring(data, after_url)?;
        let title = if title_raw.is_empty() {
            url.clone()
        } else {
            title_raw
        };

        let mime_type = mimes
            .get(mime_idx as usize)
            .cloned()
            .unwrap_or_else(|| "text/plain".to_owned());
        if !mime_type.starts_with("text/") && !mime_type.contains("json") && !mime_type.contains("xml") {
            continue;
        }
        let Some(&cluster_off) = cluster_offsets.get(cluster_num) else {
            continue;
        };
        let next_cluster_end = cluster_offsets
            .iter()
            .copied()
            .filter(|&o| o > cluster_off)
            .min()
            .unwrap_or(data.len())
            .min(data.len());
        if cluster_off >= next_cluster_end {
            continue;
        }

        let Some(blob_bytes) = extract_zim_cluster_blob(&data[cluster_off..next_cluster_end], blob_num) else {
            continue;
        };
        let raw_text = String::from_utf8_lossy(&blob_bytes);
        let body_text = if mime_type.contains("html") || mime_type.contains("xml") {
            strip_html_or_xml_to_lines(&raw_text)
        } else {
            raw_text.into_owned()
        };
        if body_text.trim().is_empty() {
            continue;
        }
        articles.push(ZimArticleEntry {
            namespace,
            url,
            title,
            mime_type,
            body_text,
        });
    }
    Ok(articles)
}

fn extract_zim_cluster_blob(cluster_slice: &[u8], blob_num: usize) -> Option<Vec<u8>> {
    let info = *cluster_slice.first()?;
    let comp = info & 0x0f;
    let extended_offsets = (info & 0x10) != 0;
    let payload: std::borrow::Cow<'_, [u8]> = match comp {
        0 | 1 => std::borrow::Cow::Borrowed(&cluster_slice[1..]),
        2 => std::borrow::Cow::Owned(inflate_zlib_or_raw(&cluster_slice[1..]).ok()?),
        _ => return None,
    };
    let step = if extended_offsets { 8 } else { 4 };
    if payload.len() < step * (blob_num + 2) {
        return None;
    }
    let first_off = if extended_offsets {
        read_u64_le(&payload, 0).ok()? as usize
    } else {
        read_u32_le(&payload, 0).ok()? as usize
    };
    let num_offsets = first_off / step;
    if blob_num + 1 >= num_offsets {
        return None;
    }
    let start = if extended_offsets {
        read_u64_le(&payload, blob_num * 8).ok()? as usize
    } else {
        read_u32_le(&payload, blob_num * 4).ok()? as usize
    };
    let end = if extended_offsets {
        read_u64_le(&payload, (blob_num + 1) * 8).ok()? as usize
    } else {
        read_u32_le(&payload, (blob_num + 1) * 4).ok()? as usize
    };
    if start > end || end > payload.len() {
        return None;
    }
    Some(payload[start..end].to_vec())
}

/// Builds a spec-compliant OpenZIM (`ZIM\x04`, version 6.1) binary archive from `(url, title, html_or_text)` tuples.
pub fn build_zim_archive(articles: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut buf = vec![0u8; 80];

    // 1. MIME list at offset 80: index 0 = text/html, index 1 = text/plain
    let mime_list_pos = buf.len() as u64;
    buf.extend_from_slice(b"text/html\0text/plain\0\0");

    // 2. Single uncompressed cluster (`info = 0x01`) holding all article blobs
    let mut blobs: Vec<&[u8]> = Vec::with_capacity(articles.len());
    for &(_, _, body) in articles {
        blobs.push(body.as_bytes());
    }
    let cluster_pos = buf.len() as u64;
    buf.push(0x01); // comp = 1 (uncompressed), 32-bit offsets
    let offsets_table_bytes = (blobs.len() + 1) * 4;
    let mut running = offsets_table_bytes as u32;
    for b in &blobs {
        buf.extend_from_slice(&running.to_le_bytes());
        running = running.saturating_add(b.len() as u32);
    }
    buf.extend_from_slice(&running.to_le_bytes());
    for b in &blobs {
        buf.extend_from_slice(b);
    }

    // 3. Directory entries
    let mut dirent_offsets = Vec::with_capacity(articles.len());
    for (idx, &(url, title, body)) in articles.iter().enumerate() {
        let off = buf.len() as u64;
        dirent_offsets.push(off);
        let mime_idx: u16 = if body.contains('<') && body.contains('>') {
            0
        } else {
            1
        };
        buf.extend_from_slice(&mime_idx.to_le_bytes());
        buf.push(0); // parameterLen
        buf.push(b'C'); // Unified content namespace 'C'
        buf.extend_from_slice(&0u32.to_le_bytes()); // revision
        buf.extend_from_slice(&0u32.to_le_bytes()); // clusterNumber = 0
        buf.extend_from_slice(&(idx as u32).to_le_bytes()); // blobNumber = idx
        buf.extend_from_slice(url.as_bytes());
        buf.push(0);
        buf.extend_from_slice(title.as_bytes());
        buf.push(0);
    }

    // 4. URL pointer list (`u64` * articleCount) + title pointer list (`u32` * articleCount) + cluster pointer list (`u64` * 1)
    let url_ptr_pos = buf.len() as u64;
    for &off in &dirent_offsets {
        buf.extend_from_slice(&off.to_le_bytes());
    }
    let title_ptr_pos = buf.len() as u64;
    for idx in 0..articles.len() {
        buf.extend_from_slice(&(idx as u32).to_le_bytes());
    }
    let cluster_ptr_pos = buf.len() as u64;
    buf.extend_from_slice(&cluster_pos.to_le_bytes());
    let checksum_pos = buf.len() as u64;

    // 5. Populate 80-byte ZIM header
    buf[0..4].copy_from_slice(&ZIM_MAGIC.to_le_bytes());
    buf[4..6].copy_from_slice(&6u16.to_le_bytes()); // majorVersion = 6
    buf[6..8].copy_from_slice(&1u16.to_le_bytes()); // minorVersion = 1
    buf[24..28].copy_from_slice(&(articles.len() as u32).to_le_bytes());
    buf[28..32].copy_from_slice(&1u32.to_le_bytes()); // clusterCount = 1
    buf[32..40].copy_from_slice(&url_ptr_pos.to_le_bytes());
    buf[40..48].copy_from_slice(&title_ptr_pos.to_le_bytes());
    buf[48..56].copy_from_slice(&cluster_ptr_pos.to_le_bytes());
    buf[56..64].copy_from_slice(&mime_list_pos.to_le_bytes());
    buf[64..68].copy_from_slice(&0xffff_ffffu32.to_le_bytes()); // mainPage
    buf[68..72].copy_from_slice(&0xffff_ffffu32.to_le_bytes()); // layoutPage
    buf[72..80].copy_from_slice(&checksum_pos.to_le_bytes());

    // Append 16-byte content digest trailer
    let digest = Sha256::digest(&buf);
    buf.extend_from_slice(&digest[..16]);
    buf
}

// ============================================================================
// Pure-Rust Office OOXML (.docx / .xlsx / .pptx) & PDF Structured Text Parser
// ============================================================================

/// Extracts clean line-oriented text from `.docx`, `.xlsx`, `.pptx`, or `.pdf` files
/// without external binary tools or C dependencies.
pub fn extract_structured_document_text(ext: &str, raw: &[u8]) -> Result<String> {
    let lower = ext.trim_start_matches('.').to_ascii_lowercase();
    match lower.as_str() {
        "docx" => extract_ooxml_zip_text(raw, |name| {
            name == "word/document.xml" || name.starts_with("word/header") || name.starts_with("word/footer")
        }),
        "xlsx" => extract_ooxml_zip_text(raw, |name| {
            name == "xl/sharedStrings.xml" || name.starts_with("xl/worksheets/sheet")
        }),
        "pptx" => extract_ooxml_zip_text(raw, |name| {
            name.starts_with("ppt/slides/slide") && name.ends_with(".xml")
        }),
        "pdf" => extract_pdf_text(raw),
        other => bail!("unsupported binary document format '{other}'"),
    }
}

fn extract_ooxml_zip_text<F: Fn(&str) -> bool>(zip_bytes: &[u8], include_entry: F) -> Result<String> {
    let entries = read_zip_entries(zip_bytes)?;
    ensure!(!entries.is_empty(), "OOXML archive contains no readable ZIP entries");
    let mut sections = Vec::new();
    for (name, content) in entries {
        if include_entry(&name) {
            let xml = String::from_utf8_lossy(&content);
            let stripped = strip_html_or_xml_to_lines(&xml);
            if !stripped.trim().is_empty() {
                sections.push(stripped);
            }
        }
    }
    Ok(sections.join("\n"))
}

fn extract_pdf_text(pdf: &[u8]) -> Result<String> {
    ensure!(pdf.starts_with(b"%PDF"), "invalid PDF header (missing %PDF)");
    let mut lines = Vec::new();

    // Scan every `stream ... endstream` object (both raw and FlateDecode zlib streams)
    let mut cursor = 0usize;
    while let Some(rel_s) = find_subslice(&pdf[cursor..], b"stream") {
        let stream_kw = cursor + rel_s;
        let mut body_start = stream_kw + 6;
        if pdf.get(body_start) == Some(&b'\r') {
            body_start += 1;
        }
        if pdf.get(body_start) == Some(&b'\n') {
            body_start += 1;
        } else {
            cursor = stream_kw + 6;
            continue;
        }
        let Some(rel_e) = find_subslice(&pdf[body_start..], b"endstream") else {
            break;
        };
        let body_end = body_start + rel_e;
        let raw_stream = trim_trailing_crlf(&pdf[body_start..body_end]);

        let decoded_cow: std::borrow::Cow<'_, [u8]> =
            if let Ok(inflated) = inflate_zlib_or_raw(raw_stream) {
                std::borrow::Cow::Owned(inflated)
            } else {
                std::borrow::Cow::Borrowed(raw_stream)
            };
        collect_pdf_content_operators(&decoded_cow, &mut lines);
        cursor = body_end + 9;
    }

    // Fallback: also check top-level uncompressed `(text) Tj` if no stream wrappers matched
    if lines.is_empty() {
        collect_pdf_content_operators(pdf, &mut lines);
    }

    Ok(lines.join("\n"))
}

fn collect_pdf_content_operators(stream: &[u8], out_lines: &mut Vec<String>) {
    let mut current_line = String::new();
    let mut i = 0usize;
    while i < stream.len() {
        if stream[i] == b'(' {
            i += 1;
            let mut depth = 1usize;
            let mut frag = Vec::new();
            while i < stream.len() && depth > 0 {
                let b = stream[i];
                if b == b'\\' && i + 1 < stream.len() {
                    let esc = stream[i + 1];
                    match esc {
                        b'n' => frag.push(b'\n'),
                        b'r' => frag.push(b'\r'),
                        b't' => frag.push(b'\t'),
                        b'(' | b')' | b'\\' => frag.push(esc),
                        _ => frag.push(esc),
                    }
                    i += 2;
                    continue;
                }
                if b == b'(' {
                    depth += 1;
                    frag.push(b);
                } else if b == b')' {
                    depth -= 1;
                    if depth > 0 {
                        frag.push(b);
                    }
                } else {
                    frag.push(b);
                }
                i += 1;
            }
            let text = String::from_utf8_lossy(&frag);
            if !text.trim().is_empty() {
                if !current_line.is_empty() && !current_line.ends_with(' ') {
                    current_line.push(' ');
                }
                current_line.push_str(text.trim());
            }
            continue;
        }
        if (stream[i] == b'T' && matches!(stream.get(i + 1), Some(b'*' | b'D' | b'd')))
            || (stream[i] == b'E' && stream.get(i + 1) == Some(&b'T'))
        {
            if !current_line.trim().is_empty() {
                out_lines.push(std::mem::take(&mut current_line));
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    if !current_line.trim().is_empty() {
        out_lines.push(current_line);
    }
}

fn strip_html_or_xml_to_lines(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len() / 2);
    let mut in_tag = false;
    let mut tag_name = String::new();
    let mut in_ignored_block = false;

    for ch in markup.chars() {
        if ch == '<' {
            in_tag = true;
            tag_name.clear();
            continue;
        }
        if ch == '>' && in_tag {
            in_tag = false;
            let t = tag_name
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match t.as_str() {
                "script" | "style" => in_ignored_block = true,
                "/script" | "/style" => in_ignored_block = false,
                "br" | "br/" | "/p" | "/div" | "/li" | "/tr" | "/h1" | "/h2" | "/h3" | "/h4"
                | "/w:p" | "/si" | "/row" | "/a:p" => {
                    out.push('\n');
                }
                "/td" | "/th" | "/c" | "w:tab" | "w:tab/" => {
                    out.push('\t');
                }
                _ => {}
            }
            continue;
        }
        if in_tag {
            if tag_name.len() < 24 {
                tag_name.push(ch);
            }
            continue;
        }
        if !in_ignored_block {
            out.push(ch);
        }
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'");

    decoded
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reads ZIP archive entries (supporting Method 0 Stored and Method 8 RFC 1951 Deflate,
/// including data-descriptor streamed entries via Central Directory lookup).
fn read_zip_entries(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    // Prefer Central Directory (`PK\x05\x06` EOCD) when present so bit-3 streamed OOXML entries have exact compressed sizes.
    if let Some(eocd) = find_eocd(zip) {
        let total_entries = read_u16_le(zip, eocd + 10)? as usize;
        let cd_offset = read_u32_le(zip, eocd + 16)? as usize;
        let mut pos = cd_offset;
        let mut out = Vec::new();
        for _ in 0..total_entries.min(4096) {
            if pos + 46 > zip.len() || &zip[pos..pos + 4] != b"PK\x01\x02" {
                break;
            }
            let method = read_u16_le(zip, pos + 10)?;
            let comp_size = read_u32_le(zip, pos + 20)? as usize;
            let name_len = read_u16_le(zip, pos + 28)? as usize;
            let extra_len = read_u16_le(zip, pos + 30)? as usize;
            let comment_len = read_u16_le(zip, pos + 32)? as usize;
            let lfh_off = read_u32_le(zip, pos + 42)? as usize;
            let name = String::from_utf8_lossy(&zip[pos + 46..(pos + 46 + name_len).min(zip.len())])
                .into_owned();
            pos += 46 + name_len + extra_len + comment_len;

            if lfh_off + 30 > zip.len() || &zip[lfh_off..lfh_off + 4] != b"PK\x03\x04" {
                continue;
            }
            let l_name_len = read_u16_le(zip, lfh_off + 26)? as usize;
            let l_extra_len = read_u16_le(zip, lfh_off + 28)? as usize;
            let data_start = lfh_off + 30 + l_name_len + l_extra_len;
            if data_start + comp_size > zip.len() {
                continue;
            }
            let raw_entry = &zip[data_start..data_start + comp_size];
            let decoded = match method {
                0 => raw_entry.to_vec(),
                8 => inflate_raw_deflate(raw_entry)?,
                _ => continue,
            };
            out.push((name, decoded));
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }

    // Sequential Local File Header (`PK\x03\x04`) fallback
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos + 30 <= zip.len() && &zip[pos..pos + 4] == b"PK\x03\x04" {
        let method = read_u16_le(zip, pos + 8)?;
        let comp_size = read_u32_le(zip, pos + 18)? as usize;
        let name_len = read_u16_le(zip, pos + 26)? as usize;
        let extra_len = read_u16_le(zip, pos + 28)? as usize;
        let header_end = pos + 30 + name_len + extra_len;
        if header_end + comp_size > zip.len() {
            break;
        }
        let name = String::from_utf8_lossy(&zip[pos + 30..pos + 30 + name_len]).into_owned();
        let slice = &zip[header_end..header_end + comp_size];
        if let Ok(decoded) = match method {
            0 => Ok(slice.to_vec()),
            8 => inflate_raw_deflate(slice),
            _ => Err(anyhow::anyhow!("unsupported zip method")),
        } {
            out.push((name, decoded));
        }
        pos = header_end + comp_size;
    }
    Ok(out)
}

fn find_eocd(zip: &[u8]) -> Option<usize> {
    if zip.len() < 22 {
        return None;
    }
    let min_off = zip.len().saturating_sub(65_557);
    (min_off..=zip.len() - 22)
        .rev()
        .find(|&i| &zip[i..i + 4] == b"PK\x05\x06")
}

// ============================================================================
// Compact Pure-Rust RFC 1950 (Zlib) + RFC 1951 (Deflate) Decompressor
// ============================================================================

const MAX_INFLATED_BYTES: usize = 16 * 1024 * 1024;

fn inflate_zlib_or_raw(input: &[u8]) -> Result<Vec<u8>> {
    // Check RFC 1950 2-byte zlib header (`CMF`/`FLG` divisible by 31, method 8)
    if input.len() >= 6 {
        let cmf = input[0];
        let flg = input[1];
        if (cmf & 0x0f) == 8 && (((cmf as u16) << 8 | flg as u16) % 31 == 0) && (flg & 0x20) == 0 {
            if let Ok(out) = inflate_raw_deflate(&input[2..]) {
                return Ok(out);
            }
        }
    }
    inflate_raw_deflate(input)
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    fn read_bit(&mut self) -> Result<u16> {
        let b = *self
            .data
            .get(self.byte_pos)
            .context("unexpected EOF in deflate stream")?;
        let bit = ((b >> self.bit_pos) & 1) as u16;
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(bit)
    }

    fn read_bits(&mut self, count: u8) -> Result<u16> {
        let mut val = 0u16;
        for i in 0..count {
            val |= self.read_bit()? << i;
        }
        Ok(val)
    }

    fn align_byte(&mut self) {
        if self.bit_pos != 0 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
    }

    fn read_aligned_u16_le(&mut self) -> Result<u16> {
        self.align_byte();
        let val = read_u16_le(self.data, self.byte_pos)?;
        self.byte_pos += 2;
        Ok(val)
    }
}

struct HuffTree {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            ensure!(len <= 15, "invalid Huffman code length {len}");
            if len > 0 {
                counts[len as usize] += 1;
            }
        }
        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..=15 {
            offsets[bits] = total;
            total += counts[bits];
        }
        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize] as usize;
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for bits in 1..=15 {
            code |= br.read_bit()? as i32;
            let count = self.counts[bits] as i32;
            if code - count < first {
                return self
                    .symbols
                    .get(index + (code - first) as usize)
                    .copied()
                    .context("Huffman symbol out of bounds");
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        bail!("invalid Huffman code in deflate stream")
    }
}

fn inflate_raw_deflate(input: &[u8]) -> Result<Vec<u8>> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut br = BitReader::new(input);
    let mut out = Vec::new();
    loop {
        let bfinal = br.read_bit()?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                let len = br.read_aligned_u16_le()? as usize;
                let nlen = br.read_aligned_u16_le()?;
                ensure!(
                    (len as u16) == !nlen,
                    "deflate stored block LEN/NLEN mismatch"
                );
                ensure!(
                    br.byte_pos + len <= input.len() && out.len() + len <= MAX_INFLATED_BYTES,
                    "deflate stored block exceeds bounds"
                );
                out.extend_from_slice(&input[br.byte_pos..br.byte_pos + len]);
                br.byte_pos += len;
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    let mut lit_lens = vec![0u8; 288];
                    lit_lens[0..144].fill(8);
                    lit_lens[144..256].fill(9);
                    lit_lens[256..280].fill(7);
                    lit_lens[280..288].fill(8);
                    let dist_lens = vec![5u8; 32];
                    (
                        HuffTree::from_lengths(&lit_lens)?,
                        HuffTree::from_lengths(&dist_lens)?,
                    )
                } else {
                    let hlit = br.read_bits(5)? as usize + 257;
                    let hdist = br.read_bits(5)? as usize + 1;
                    let hclen = br.read_bits(4)? as usize + 4;
                    let mut cl_lens = [0u8; 19];
                    for &slot in &CL_ORDER[..hclen] {
                        cl_lens[slot] = br.read_bits(3)? as u8;
                    }
                    let cl_tree = HuffTree::from_lengths(&cl_lens)?;
                    let mut all_lens = Vec::with_capacity(hlit + hdist);
                    while all_lens.len() < hlit + hdist {
                        let sym = cl_tree.decode(&mut br)?;
                        match sym {
                            0..=15 => all_lens.push(sym as u8),
                            16 => {
                                let prev = *all_lens.last().context("repeat without previous len")?;
                                let rep = br.read_bits(2)? as usize + 3;
                                all_lens.resize(all_lens.len() + rep, prev);
                            }
                            17 => {
                                let rep = br.read_bits(3)? as usize + 3;
                                all_lens.resize(all_lens.len() + rep, 0);
                            }
                            18 => {
                                let rep = br.read_bits(7)? as usize + 11;
                                all_lens.resize(all_lens.len() + rep, 0);
                            }
                            _ => bail!("invalid code-length symbol {sym}"),
                        }
                    }
                    ensure!(all_lens.len() == hlit + hdist, "Huffman table length overflow");
                    (
                        HuffTree::from_lengths(&all_lens[..hlit])?,
                        HuffTree::from_lengths(&all_lens[hlit..])?,
                    )
                };

                loop {
                    let sym = lit_tree.decode(&mut br)?;
                    if sym < 256 {
                        ensure!(out.len() < MAX_INFLATED_BYTES, "inflated output exceeds safety cap");
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let l_idx = (sym - 257) as usize;
                        ensure!(l_idx < LEN_BASE.len(), "invalid length code {sym}");
                        let length =
                            LEN_BASE[l_idx] as usize + br.read_bits(LEN_EXTRA[l_idx])? as usize;
                        let d_sym = dist_tree.decode(&mut br)? as usize;
                        ensure!(d_sym < DIST_BASE.len(), "invalid distance code {d_sym}");
                        let distance =
                            DIST_BASE[d_sym] as usize + br.read_bits(DIST_EXTRA[d_sym])? as usize;
                        ensure!(
                            distance > 0
                                && distance <= out.len()
                                && out.len() + length <= MAX_INFLATED_BYTES,
                            "invalid deflate back-reference distance {distance}"
                        );
                        for _ in 0..length {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    }
                }
            }
            _ => bail!("reserved deflate block type 3"),
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

fn read_u16_le(data: &[u8], off: usize) -> Result<u16> {
    let slice = data
        .get(off..off + 2)
        .context("unexpected EOF reading u16")?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Result<u32> {
    let slice = data
        .get(off..off + 4)
        .context("unexpected EOF reading u32")?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(data: &[u8], off: usize) -> Result<u64> {
    let slice = data
        .get(off..off + 8)
        .context("unexpected EOF reading u64")?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_cstring(data: &[u8], start: usize) -> Result<(String, usize)> {
    ensure!(start < data.len(), "cstring start out of bounds");
    let nul_rel = data[start..]
        .iter()
        .position(|&b| b == 0)
        .context("unterminated NUL string")?;
    let s = String::from_utf8_lossy(&data[start..start + nul_rel]).into_owned();
    Ok((s, start + nul_rel + 1))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn trim_trailing_crlf(mut s: &[u8]) -> &[u8] {
    if s.ends_with(b"\n") {
        s = &s[..s.len() - 1];
    }
    if s.ends_with(b"\r") {
        s = &s[..s.len() - 1];
    }
    s
}

#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn kiwix_zim_builder_and_rag_plugin_verify_sha256_citations() -> Result<()> {
        let zim = build_zim_archive(&[
            (
                "Zfs_Scrub_Guide",
                "ZFS Pool Scrubbing",
                "<html><body><h1>ZFS Maintenance</h1><p>Run zpool scrub tank every 14 days to repair silent bitrot.</p></body></html>",
            ),
            (
                "Ups_Battery_Policy",
                "Homelab UPS Shutdown Threshold",
                "Trigger graceful NAS shutdown when battery SOC drops below 22%.",
            ),
        ]);
        let plugin = ZimArchiveRagPlugin::from_zim_bytes("offline-wiki", "homelab_en.zim", &zim)?;
        assert_eq!(plugin.article_count(), 2);

        let hits = plugin.search(&RagQuery {
            collection_id: "offline-wiki".to_owned(),
            query: "zpool scrub bitrot".to_owned(),
            top_k: 2,
            privacy_strict: true,
        })?;
        assert!(!hits.is_empty());
        assert_eq!(hits[0].document_path, "zim://homelab_en.zim/Zfs_Scrub_Guide");
        assert!(hits[0].verbatim_excerpt.contains("14 days"));
        assert!(plugin.verify_citation(&hits[0])?);
        Ok(())
    }

    #[test]
    fn extracts_pdf_and_docx_ooxml_text_for_nas_indexing() -> Result<()> {
        let pdf = b"%PDF-1.4\n1 0 obj\n<< /Length 55 >>\nstream\nBT /F1 12 Tf (RAID6 parity array healthy at 37C) Tj ET\nendstream\nendobj\n%%EOF";
        let pdf_text = extract_structured_document_text("pdf", pdf)?;
        assert!(pdf_text.contains("RAID6 parity array healthy at 37C"));

        // Build a minimal stored ZIP `.docx` containing `word/document.xml`
        let xml = b"<w:document><w:body><w:p><w:r><w:t>Supplier SLA response target is 4 hours.</w:t></w:r></w:p></w:body></w:document>";
        let name = b"word/document.xml";
        let mut docx = Vec::new();
        docx.extend_from_slice(b"PK\x03\x04");
        docx.extend_from_slice(&20u16.to_le_bytes()); // version
        docx.extend_from_slice(&0u16.to_le_bytes()); // flags
        docx.extend_from_slice(&0u16.to_le_bytes()); // method = 0 (stored)
        docx.extend_from_slice(&0u16.to_le_bytes()); // time
        docx.extend_from_slice(&0u16.to_le_bytes()); // date
        docx.extend_from_slice(&0u32.to_le_bytes()); // crc32
        docx.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        docx.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        docx.extend_from_slice(&(name.len() as u16).to_le_bytes());
        docx.extend_from_slice(&0u16.to_le_bytes()); // extra len
        docx.extend_from_slice(name);
        docx.extend_from_slice(xml);

        let docx_text = extract_structured_document_text("docx", &docx)?;
        assert!(docx_text.contains("Supplier SLA response target is 4 hours."));
        Ok(())
    }
}
