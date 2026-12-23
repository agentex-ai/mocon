//! Coding-Agent Harness primitives (`mocon-harness::coding`).
//!
//! Provides a compact, high-signal tool surface (`exec_shell`, `read_file`, `edit_file`,
//! `write_file`, `search_files`, `list_dir`), head+tail smart truncation, active trajectory
//! compaction, and stagnation detection designed for Terminal-Bench / SWE-bench / Harbor runs.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command};

/// Thin, low-overhead system prompt for Frontier models (minimal Harness Tax).
pub const CODING_SYSTEM_PROMPT: &str = "\
You are Mocon Coding Harness, an autonomous software engineering agent operating inside a workspace.
Rules:
1. Inspect before editing: use `list_dir`, `search_files`, and `read_file` to understand relevant code and tests first.
2. Prefer targeted `edit_file` changes (use `edits` array for multiple hunks in one file) over rewriting whole files. Use `write_file` only for new files or full rewrites.
3. Verify every change: run focused tests, linters, or reproduction commands with `exec_shell` and read the actual failure output before editing again.
4. Minimize round trips: batch independent read-only calls (`read_file`, `search_files`, `list_dir`) in the same turn, combine related shell steps into a single compound `exec_shell` command (using `&&` on bash, `;` on PowerShell 5.1), and use parallel flags (`-j$(nproc)`) with adequate `timeout_secs` (up to 600) for heavy C++/ML builds.
5. Never fabricate test results or file contents. When all requirements and verifications pass, stop calling tools and summarize what changed and how it was verified.";

/// Guided system prompt for mid-tier models: adds explicit diagnose -> edit -> test loop discipline.
pub const GUIDED_CODING_SYSTEM_PROMPT: &str = "\
You are Mocon Coding Harness, an autonomous software engineering agent operating inside a workspace.
Follow this exact loop:
1. Read the relevant source and test files in parallel with `read_file` before making any edits.
2. Run the failing test or reproduction command with `exec_shell` (combine related steps in one shell call; use `-j$(nproc)` and higher `timeout_secs` for heavy builds).
3. Apply minimal, exact changes with `edit_file` (copy `old_text` verbatim from `read_file`; batch multiple hunks via `edits`).
4. Immediately re-run tests with `exec_shell` after every edit. If a test fails, read the error carefully before changing code again.
5. Only stop and write your final summary after the verification command exits with code 0.";

/// Strict scaffolded prompt for Compact / small local models (<=14B): concrete anti-error guardrails.
pub const COMPACT_CODING_SYSTEM_PROMPT: &str = "\
You are Mocon Coding Harness. Follow these strict rules on every step:
1. ALWAYS call `read_file` on a file before calling `edit_file` on it. Never guess file contents or line numbers.
2. Make ONE small, exact `edit_file` change at a time, copying `old_text` character-for-character from `read_file`.
3. After EVERY file edit, ALWAYS call `exec_shell` to run the test command and inspect the exit_code.
4. Do NOT repeat the exact same failing command or edit twice. Read the error message and change your fix.
5. Only give your final answer after `exec_shell` returns `exit_code=0`.";

/// Capability tier used to dynamically calibrate harness scaffolding vs. autonomy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelTier {
    /// Top-tier reasoning/coding models: thin harness + free Ralph Loop (minimal Harness Tax).
    Frontier,
    /// Mid-size models: guided Ralph Loop with moderate context compaction.
    #[default]
    Standard,
    /// Small / local edge models (<=14B): strict scaffolding, tight compaction, extra verification nudges.
    Compact,
}

impl ModelTier {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "frontier" | "high" | "pro" | "strong" => Some(Self::Frontier),
            "standard" | "mid" | "medium" | "balanced" => Some(Self::Standard),
            "compact" | "small" | "edge" | "local" | "strict" => Some(Self::Compact),
            _ => None,
        }
    }

    /// Infers a model's capability tier from its identifier string.
    pub fn infer(model_name: &str) -> Self {
        let lower = model_name.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return Self::Standard;
        }
        // 1. Detect compact / small parameter models first (e.g. qwen3.5:0.8b, qwen2.5:7b, llama-3.2-3b).
        let compact_markers = [
            "0.5b", "0.6b", "0.8b", "1.5b", "1.7b", "1b", "2b", "3b", "4b", "7b", "8b", "9b",
            "12b", "14b", "nano", "tiny", "phi-3", "phi-4-mini", "llama-3.2", "gemma-2-2b",
            "gemma-2-9b", "haiku-3", "ministral",
        ];
        if compact_markers.iter().any(|m| lower.contains(m)) {
            return Self::Compact;
        }
        // 2. Detect frontier coding/reasoning models.
        let frontier_markers = [
            "opus",
            "sonnet-4",
            "claude-4",
            "claude-3-7",
            "claude-3.7",
            "gpt-5",
            "gpt-4.1",
            "o3",
            "o4-mini",
            "gemini-2.5-pro",
            "gemini-3",
            "deepseek-r1",
            "deepseek-reasoner",
            "deepseek-v3",
            "deepseek-chat",
            "qwen3-235b",
            "qwen3-coder",
            "kimi-k2",
            "glm-5",
            "glm-4.5",
            "grok-4",
        ];
        if frontier_markers.iter().any(|m| lower.contains(m)) {
            return Self::Frontier;
        }
        Self::Standard
    }

    pub fn downgrade(self) -> Self {
        match self {
            Self::Frontier => Self::Standard,
            Self::Standard | Self::Compact => Self::Compact,
        }
    }
}

/// Concrete harness parameters derived from a [`ModelTier`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessStrategy {
    pub tier: ModelTier,
    pub max_tool_output_bytes: usize,
    pub compaction_threshold_bytes: usize,
    pub max_consecutive_stagnation: u32,
    pub max_verification_nudges: u32,
    pub strict_guardrails: bool,
}

impl HarnessStrategy {
    pub const fn for_tier(tier: ModelTier) -> Self {
        match tier {
            ModelTier::Frontier => Self {
                tier,
                max_tool_output_bytes: 24 * 1024,
                compaction_threshold_bytes: 360 * 1024,
                max_consecutive_stagnation: 3,
                max_verification_nudges: 1,
                strict_guardrails: false,
            },
            ModelTier::Standard => Self {
                tier,
                max_tool_output_bytes: 16 * 1024,
                compaction_threshold_bytes: 192 * 1024,
                max_consecutive_stagnation: 2,
                max_verification_nudges: 1,
                strict_guardrails: false,
            },
            ModelTier::Compact => Self {
                tier,
                max_tool_output_bytes: 8 * 1024,
                compaction_threshold_bytes: 48 * 1024,
                max_consecutive_stagnation: 2,
                max_verification_nudges: 2,
                strict_guardrails: true,
            },
        }
    }

    pub const fn system_prompt(self) -> &'static str {
        match self.tier {
            ModelTier::Frontier => CODING_SYSTEM_PROMPT,
            ModelTier::Standard => GUIDED_CODING_SYSTEM_PROMPT,
            ModelTier::Compact => COMPACT_CODING_SYSTEM_PROMPT,
        }
    }
}

/// Tracks runtime tool-use competence and dynamically tightens harness guardrails if
/// a model repeatedly produces malformed tool calls or edit mismatches.
#[derive(Clone, Debug)]
pub struct AdaptiveStrategy {
    initial_tier: ModelTier,
    current: HarnessStrategy,
    misuse_errors: u32,
    downgraded: bool,
}

impl AdaptiveStrategy {
    pub fn new(initial_tier: ModelTier) -> Self {
        Self {
            initial_tier,
            current: HarnessStrategy::for_tier(initial_tier),
            misuse_errors: 0,
            downgraded: false,
        }
    }

    pub fn initial_tier(&self) -> ModelTier {
        self.initial_tier
    }

    pub fn current(&self) -> HarnessStrategy {
        self.current
    }

    pub fn downgraded(&self) -> bool {
        self.downgraded
    }

    /// Observes a tool outcome; if tool-misuse errors reach 3, tightens guardrails one tier
    /// and returns a corrective guidance note to append to the tool result.
    pub fn observe_tool_outcome(
        &mut self,
        tool: &str,
        outcome: &ToolOutcome,
    ) -> Option<String> {
        if outcome.ok {
            return None;
        }
        let is_misuse = outcome.output.starts_with("Invalid JSON")
            || outcome.output.starts_with("Tool error (edit_file)")
            || outcome.output.starts_with("Tool error (read_file)")
            || outcome.output.contains("unknown tool:");
        if !is_misuse {
            return None;
        }
        self.misuse_errors += 1;
        if self.misuse_errors >= 3 && self.current.tier != ModelTier::Compact {
            let next_tier = self.current.tier.downgrade();
            self.current = HarnessStrategy::for_tier(next_tier);
            self.downgraded = true;
            self.misuse_errors = 0;
            return Some(format!(
                "\n\n[Harness Adaptive Guardrail] Multiple `{tool}` parameter/match errors detected; switching to stricter scaffolding ({next_tier:?}). Always call `read_file` to inspect exact lines before `edit_file`, and make one small verified edit at a time."
            ));
        }
        None
    }
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    "dist",
    "build",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CodingHarnessConfig {
    pub workspace_root: PathBuf,
    pub max_rounds: usize,
    pub max_tool_calls: usize,
    pub default_shell_timeout_secs: u64,
    pub max_shell_timeout_secs: u64,
    pub max_tool_output_bytes: usize,
    pub compaction_threshold_bytes: usize,
    pub max_consecutive_stagnation: u32,
}

impl CodingHarnessConfig {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            max_rounds: 96,
            max_tool_calls: 240,
            default_shell_timeout_secs: 120,
            max_shell_timeout_secs: 600,
            max_tool_output_bytes: 24 * 1024,
            compaction_threshold_bytes: 160 * 1024,
            max_consecutive_stagnation: 3,
        }
    }
}

/// Returns `true` for pure read-only tools that can safely execute concurrently in a batch.
pub fn is_readonly_tool(name: &str) -> bool {
    matches!(name, "read_file" | "search_files" | "list_dir")
}

/// OpenAI-compatible tool schemas (automatically translated by `model-gateway` for Anthropic/Gemini/Responses).
pub fn coding_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "exec_shell",
                "description": "Execute a shell command (or parallel `commands` batch) inside the workspace (bash on Unix, PowerShell on Windows). Includes orphan-pipe protection so background daemons do not hang.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "description": "Single shell command to run."},
                        "commands": {
                            "type": "array",
                            "description": "Optional batch of up to 12 independent shell commands to execute in parallel in one turn.",
                            "items": {"type": "string"}
                        },
                        "cwd": {"type": "string", "description": "Optional working directory relative to workspace root."},
                        "timeout_secs": {"type": "integer", "description": "Optional timeout in seconds (default 120, max 600)."}
                    },
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 file with 1-indexed line numbers. Use start_line and end_line for large files.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Path relative to workspace root."},
                        "start_line": {"type": "integer", "description": "1-indexed start line (inclusive, default 1)."},
                        "end_line": {"type": "integer", "description": "1-indexed end line (inclusive, default start_line + 249)."}
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace exact text in an existing file. Pass either (old_text, new_text) for one edit or edits:[{old_text, new_text, replace_all?}] for multiple atomic edits in one call.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Path relative to workspace root."},
                        "old_text": {"type": "string", "description": "Exact existing text to replace (single-edit mode)."},
                        "new_text": {"type": "string", "description": "Replacement text (single-edit mode)."},
                        "replace_all": {"type": "boolean", "description": "Replace every occurrence of old_text (default false)."},
                        "edits": {
                            "type": "array",
                            "description": "Optional list of sequential atomic edits applied to the file.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "old_text": {"type": "string"},
                                    "new_text": {"type": "string"},
                                    "replace_all": {"type": "boolean"}
                                },
                                "required": ["old_text", "new_text"],
                                "additionalProperties": false
                            }
                        }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a file in the workspace (creates parent directories automatically).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Path relative to workspace root."},
                        "content": {"type": "string", "description": "Full UTF-8 file contents."}
                    },
                    "required": ["path", "content"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "search_files",
                "description": "Search UTF-8 files in the workspace for a literal substring (case-sensitive by default).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Literal text to search for."},
                        "path": {"type": "string", "description": "Optional subdirectory or file relative to workspace root."},
                        "file_pattern": {"type": "string", "description": "Optional wildcard filter on filename or relative path (e.g. '*.py', '*.rs', 'src/*.ts')."},
                        "case_insensitive": {"type": "boolean", "description": "Match case-insensitively (default false)."},
                        "max_matches": {"type": "integer", "description": "Maximum matching lines to return (default 50, max 200)."}
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and directories under the workspace root or a relative subdirectory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Optional subdirectory relative to workspace root."},
                        "max_depth": {"type": "integer", "description": "Maximum recursion depth (default 3, max 6)."}
                    },
                    "additionalProperties": false
                }
            }
        }),
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolOutcome {
    pub ok: bool,
    pub output: String,
    pub exit_code: Option<i32>,
    pub truncated: bool,
}

#[derive(Clone, Debug)]
pub struct CodingWorkspace {
    root: PathBuf,
    config: CodingHarnessConfig,
    spill_dir: PathBuf,
    spill_seq: Arc<AtomicUsize>,
}

impl CodingWorkspace {
    pub fn new(config: CodingHarnessConfig) -> Result<Self> {
        let root = fs::canonicalize(&config.workspace_root).with_context(|| {
            format!(
                "workspace root does not exist: {}",
                config.workspace_root.display()
            )
        })?;
        ensure!(
            root.is_dir(),
            "workspace root is not a directory: {}",
            root.display()
        );
        let spill_dir = std::env::temp_dir().join(format!("mocon-tool-logs-{}", std::process::id()));
        Ok(Self {
            root,
            config,
            spill_dir,
            spill_seq: Arc::new(AtomicUsize::new(0)),
        })
    }

    fn spill_output(&self, tool_name: &str, raw_output: &str) -> Option<(PathBuf, usize)> {
        fs::create_dir_all(&self.spill_dir).ok()?;
        let seq = self.spill_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let safe_tool: String = tool_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect();
        let file_path = self.spill_dir.join(format!("{seq:04}-{safe_tool}.log"));
        fs::write(&file_path, raw_output).ok()?;
        let total_lines = raw_output.lines().count();
        Some((file_path, total_lines))
    }

    fn resolve_spill_read_path(&self, raw: &str) -> Option<PathBuf> {
        let candidate = Path::new(raw.trim());
        if !candidate.is_absolute() || !self.spill_dir.exists() {
            return None;
        }
        let canonical_dir = fs::canonicalize(&self.spill_dir).ok()?;
        let canonical_file = fs::canonicalize(candidate).ok()?;
        if canonical_file.starts_with(&canonical_dir) && canonical_file.is_file() {
            Some(canonical_file)
        } else {
            None
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config(&self) -> &CodingHarnessConfig {
        &self.config
    }

    /// Generates a compact pre-flight environment & repository overview for Turn 1
    /// so the model skips exploratory `ls`/`pwd` turns on Terminal-Bench and SWE-bench.
    pub fn preflight_snapshot(&self) -> String {
        let markers = [
            ("Cargo.toml", "Rust/Cargo"),
            ("pyproject.toml", "Python/pyproject"),
            ("setup.py", "Python/setuptools"),
            ("package.json", "Node/JS"),
            ("go.mod", "Go"),
            ("Makefile", "Make"),
            ("CMakeLists.txt", "CMake"),
            ("Dockerfile", "Docker"),
            (".git", "Git"),
        ];
        let detected: Vec<&str> = markers
            .iter()
            .filter(|(file, _)| self.root.join(file).exists())
            .map(|(_, label)| *label)
            .collect();

        let tree = self
            .list_dir(&json!({"max_depth": 2}))
            .map(|(_, text, _)| {
                let mut lines: Vec<&str> = text.lines().take(60).collect();
                if text.lines().count() > 60 {
                    lines.push("[... more entries; use list_dir or search_files]");
                }
                lines.join("\n")
            })
            .unwrap_or_default();

        let cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let shell_info = if cfg!(windows) {
            "powershell-5.1 (do not use && or ||; use ; and $LASTEXITCODE)"
        } else {
            "bash"
        };
        let mut out = format!(
            "[Workspace Snapshot]\nos={} arch={} cpus={cpus} shell={shell_info}\nroot={}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.root.display()
        );
        if !detected.is_empty() {
            out.push_str(&format!("detected={}\n", detected.join(", ")));
        }
        if !tree.is_empty() {
            out.push_str("files (depth<=2):\n");
            out.push_str(&tree);
            out.push('\n');
        }
        out
    }

    /// Resolves a workspace-relative path and guarantees it cannot escape `self.root`.
    pub fn resolve_path(&self, raw: &str, must_exist: bool) -> Result<PathBuf> {
        let trimmed = raw.trim();
        ensure!(!trimmed.is_empty(), "path must not be empty");
        ensure!(!trimmed.contains('\0'), "path contains NUL byte");
        let candidate = Path::new(trimmed);
        ensure!(
            !candidate.is_absolute(),
            "path must be relative to workspace root: {trimmed}"
        );

        let mut normalized = self.root.clone();
        for comp in candidate.components() {
            match comp {
                Component::CurDir => {}
                Component::Normal(part) => normalized.push(part),
                Component::ParentDir => {
                    ensure!(
                        normalized != self.root && normalized.pop() && normalized.starts_with(&self.root),
                        "path escapes workspace root: {trimmed}"
                    );
                }
                Component::Prefix(_) | Component::RootDir => {
                    bail!("path must be relative to workspace root: {trimmed}");
                }
            }
        }

        if must_exist {
            let canonical = fs::canonicalize(&normalized)
                .with_context(|| format!("path does not exist: {trimmed}"))?;
            ensure!(
                canonical.starts_with(&self.root),
                "path escapes workspace root via symlink: {trimmed}"
            );
            Ok(canonical)
        } else {
            // Check nearest existing ancestor to block symlink escapes on writes.
            let mut ancestor = normalized.as_path();
            while !ancestor.exists() {
                let Some(parent) = ancestor.parent() else {
                    break;
                };
                ancestor = parent;
            }
            if ancestor.exists() {
                let canonical_ancestor = fs::canonicalize(ancestor)?;
                ensure!(
                    canonical_ancestor.starts_with(&self.root),
                    "target parent escapes workspace root via symlink: {trimmed}"
                );
            }
            Ok(normalized)
        }
    }

    pub async fn execute_tool(&self, name: &str, args: &Value) -> ToolOutcome {
        let max_bytes = self.config.max_tool_output_bytes;
        let result = match name {
            "exec_shell" => self.exec_shell(args).await,
            "read_file" => {
                let ws = self.clone();
                let args = args.clone();
                tokio::task::spawn_blocking(move || ws.read_file(&args))
                    .await
                    .unwrap_or_else(|err| Err(anyhow::anyhow!("read_file task failed: {err}")))
            }
            "edit_file" => {
                let ws = self.clone();
                let args = args.clone();
                tokio::task::spawn_blocking(move || ws.edit_file(&args))
                    .await
                    .unwrap_or_else(|err| Err(anyhow::anyhow!("edit_file task failed: {err}")))
            }
            "write_file" => {
                let ws = self.clone();
                let args = args.clone();
                tokio::task::spawn_blocking(move || ws.write_file(&args))
                    .await
                    .unwrap_or_else(|err| Err(anyhow::anyhow!("write_file task failed: {err}")))
            }
            "search_files" => {
                let ws = self.clone();
                let args = args.clone();
                tokio::task::spawn_blocking(move || ws.search_files(&args))
                    .await
                    .unwrap_or_else(|err| Err(anyhow::anyhow!("search_files task failed: {err}")))
            }
            "list_dir" => {
                let ws = self.clone();
                let args = args.clone();
                tokio::task::spawn_blocking(move || ws.list_dir(&args))
                    .await
                    .unwrap_or_else(|err| Err(anyhow::anyhow!("list_dir task failed: {err}")))
            }
            other => Err(anyhow::anyhow!("unknown tool: {other}")),
        };

        match result {
            Ok((ok, raw_output, exit_code)) => {
                let truncated = raw_output.len() > max_bytes;
                let output = if truncated {
                    let mut out = truncate_head_tail(&raw_output, max_bytes);
                    if let Some((spill_path, total_lines)) = self.spill_output(name, &raw_output) {
                        out.push_str(&format!(
                            "\n[Full output ({} bytes, {} lines) saved to: {} — use read_file(path, start_line, end_line) to inspect omitted middle]",
                            raw_output.len(),
                            total_lines,
                            spill_path.display()
                        ));
                    }
                    out
                } else {
                    raw_output
                };
                ToolOutcome {
                    ok,
                    output,
                    exit_code,
                    truncated,
                }
            }
            Err(err) => ToolOutcome {
                ok: false,
                output: format!("Tool error ({name}): {err:#}"),
                exit_code: None,
                truncated: false,
            },
        }
    }

    async fn exec_shell(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let cwd = match args.get("cwd").and_then(Value::as_str) {
            Some(rel) if !rel.trim().is_empty() => {
                let resolved = self.resolve_path(rel, true)?;
                ensure!(resolved.is_dir(), "cwd is not a directory: {rel}");
                resolved
            }
            _ => self.root.clone(),
        };
        let timeout_secs = args
            .get("timeout_secs")
            .and_then(Value::as_u64)
            .unwrap_or(self.config.default_shell_timeout_secs)
            .clamp(1, self.config.max_shell_timeout_secs);

        if let Some(batch) = args.get("commands").and_then(Value::as_array) {
            ensure!(
                !batch.is_empty() && batch.len() <= 12,
                "'commands' batch must contain 1..=12 commands"
            );
            let mut cmds = Vec::with_capacity(batch.len());
            for (idx, item) in batch.iter().enumerate() {
                let text = item
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .with_context(|| format!("commands[{idx}] must be a non-empty string"))?;
                cmds.push(text.to_owned());
            }
            let mut join_set = tokio::task::JoinSet::new();
            for (idx, cmd_str) in cmds.iter().cloned().enumerate() {
                let dir = cwd.clone();
                join_set.spawn(async move {
                    let res = run_single_shell(&cmd_str, &dir, timeout_secs).await;
                    (idx, cmd_str, res)
                });
            }
            let mut ordered: Vec<Option<(String, Result<(bool, String, Option<i32>)>)>> =
                (0..cmds.len()).map(|_| None).collect();
            while let Some(joined) = join_set.join_next().await {
                if let Ok((idx, cmd_str, res)) = joined {
                    ordered[idx] = Some((cmd_str, res));
                }
            }
            let mut all_ok = true;
            let mut first_fail_code = None;
            let mut combined = String::new();
            for (idx, slot) in ordered.into_iter().enumerate() {
                let Some((cmd_str, res)) = slot else {
                    all_ok = false;
                    combined.push_str(&format!("=== [{}] task panicked ===\n", idx + 1));
                    continue;
                };
                match res {
                    Ok((ok, out, code)) => {
                        if !ok {
                            all_ok = false;
                            if first_fail_code.is_none() {
                                first_fail_code = code;
                            }
                        }
                        combined.push_str(&format!("=== [{}] {cmd_str} ===\n{out}\n", idx + 1));
                    }
                    Err(err) => {
                        all_ok = false;
                        combined.push_str(&format!("=== [{}] {cmd_str} ===\nerror: {err:#}\n", idx + 1));
                    }
                }
            }
            return Ok((
                all_ok,
                combined,
                if all_ok { Some(0) } else { first_fail_code },
            ));
        }

        let command = args["command"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("missing non-empty 'command' string (or 'commands' array)")?;
        run_single_shell(command, &cwd, timeout_secs).await
    }

    fn read_file(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let rel = args["path"].as_str().context("missing 'path' string")?;
        let path = match self.resolve_spill_read_path(rel) {
            Some(spill) => spill,
            None => self.resolve_path(rel, true)?,
        };
        ensure!(path.is_file(), "not a regular file: {rel}");
        let metadata = fs::metadata(&path)?;
        ensure!(
            metadata.len() <= 8 * 1024 * 1024,
            "file exceeds 8 MiB limit: {rel}"
        );
        let text = fs::read_to_string(&path)
            .with_context(|| format!("file is not valid UTF-8: {rel}"))?;
        let lines: Vec<&str> = text.lines().collect();
        let total = lines.len();
        if total == 0 {
            return Ok((true, format!("{rel}: (empty file, 0 lines)"), None));
        }
        let start = args
            .get("start_line")
            .and_then(Value::as_u64)
            .map(|n| n.max(1) as usize)
            .unwrap_or(1);
        let default_end = start.saturating_add(249).min(total);
        let end = args
            .get("end_line")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(start, total))
            .unwrap_or(default_end);
        ensure!(
            start <= total,
            "start_line {start} exceeds total lines ({total}) in {rel}"
        );

        let mut out = format!("{rel} (lines {start}-{end} of {total}):\n");
        for (idx, line) in lines[start - 1..end].iter().enumerate() {
            out.push_str(&format!("L{}: {line}\n", start + idx));
        }
        Ok((true, out, None))
    }

    fn edit_file(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let rel = args["path"].as_str().context("missing 'path' string")?;
        let mut hunks: Vec<(&str, &str, bool)> = Vec::new();
        if let Some(arr) = args.get("edits").and_then(Value::as_array) {
            ensure!(!arr.is_empty(), "'edits' array must not be empty");
            for (idx, item) in arr.iter().enumerate() {
                let old_text = item["old_text"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .with_context(|| format!("edits[{idx}] missing non-empty 'old_text'"))?;
                let new_text = item["new_text"]
                    .as_str()
                    .with_context(|| format!("edits[{idx}] missing 'new_text'"))?;
                let replace_all = item
                    .get("replace_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                hunks.push((old_text, new_text, replace_all));
            }
        } else {
            let old_text = args["old_text"]
                .as_str()
                .filter(|s| !s.is_empty())
                .context("missing non-empty 'old_text' string (or 'edits' array)")?;
            let new_text = args["new_text"]
                .as_str()
                .context("missing 'new_text' string")?;
            let replace_all = args
                .get("replace_all")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            hunks.push((old_text, new_text, replace_all));
        }

        let path = self.resolve_path(rel, true)?;
        ensure!(path.is_file(), "not a regular file: {rel}");
        let original = fs::read_to_string(&path)
            .with_context(|| format!("file is not valid UTF-8: {rel}"))?;
        let mut current = original.clone();
        let mut total_replacements = 0usize;
        let mut last_edit_span: Option<(usize, usize)> = None;

        for (hunk_idx, (old_text, new_text, replace_all)) in hunks.iter().enumerate() {
            let mut effective_old = (*old_text).to_owned();
            let mut effective_new = (*new_text).to_owned();
            let mut matches: Vec<usize> = current
                .match_indices(&effective_old)
                .map(|(i, _)| i)
                .collect();
            // Transparent CRLF fallback when file uses CRLF and model emits LF.
            if matches.is_empty() && current.contains("\r\n") && !old_text.contains("\r\n") {
                let crlf_old = old_text.replace('\n', "\r\n");
                let crlf_matches: Vec<usize> =
                    current.match_indices(&crlf_old).map(|(i, _)| i).collect();
                if !crlf_matches.is_empty() {
                    effective_old = crlf_old;
                    effective_new = new_text.replace('\n', "\r\n");
                    matches = crlf_matches;
                }
            }
            // Level-3 fallback: trailing-whitespace-tolerant unique line-span match.
            if matches.is_empty() && !*replace_all {
                if let Some((span_start, span_end)) =
                    find_unique_trailing_ws_match(&current, old_text)
                {
                    let matched_slice = &current[span_start..span_end];
                    effective_old = matched_slice.to_owned();
                    effective_new = if matched_slice.contains("\r\n") && !new_text.contains("\r\n")
                    {
                        new_text.replace('\n', "\r\n")
                    } else {
                        (*new_text).to_owned()
                    };
                    matches = vec![span_start];
                }
            }
            if matches.is_empty() {
                let hint = old_text
                    .lines()
                    .map(str::trim)
                    .find(|line| line.len() >= 6)
                    .map(|needle| {
                        let near: Vec<String> = current
                            .lines()
                            .enumerate()
                            .filter(|(_, line)| line.trim().contains(needle))
                            .take(5)
                            .map(|(idx, _)| format!("L{}", idx + 1))
                            .collect();
                        if near.is_empty() {
                            String::new()
                        } else {
                            format!(" Closest matching line(s) for `{needle}`: {}.", near.join(", "))
                        }
                    })
                    .unwrap_or_default();
                let prefix = if hunks.len() > 1 {
                    format!("edit #{}: ", hunk_idx + 1)
                } else {
                    String::new()
                };
                bail!(
                    "{prefix}old_text not found in {rel} ({} lines).{hint} Use read_file to inspect exact lines.",
                    current.lines().count()
                );
            }
            if !replace_all && matches.len() > 1 {
                let line_nums: Vec<String> = matches
                    .iter()
                    .take(8)
                    .map(|&offset| {
                        (current[..offset].bytes().filter(|&b| b == b'\n').count() + 1).to_string()
                    })
                    .collect();
                bail!(
                    "old_text matched {} times in {rel} (lines: {}). Provide more surrounding context or set replace_all=true.",
                    matches.len(),
                    line_nums.join(", ")
                );
            }

            current = if *replace_all {
                total_replacements += matches.len();
                last_edit_span = matches.first().map(|&offset| (offset, effective_new.len()));
                current.replace(&effective_old, &effective_new)
            } else {
                total_replacements += 1;
                let offset = matches[0];
                last_edit_span = Some((offset, effective_new.len()));
                let mut next = String::with_capacity(
                    current.len().saturating_sub(effective_old.len()) + effective_new.len(),
                );
                next.push_str(&current[..offset]);
                next.push_str(&effective_new);
                next.push_str(&current[offset + effective_old.len()..]);
                next
            };
        }

        fs::write(&path, &current)?;
        let mut msg = format!(
            "Edited {rel}: applied {} hunk(s), replaced {} occurrence(s) ({} -> {} bytes).",
            hunks.len(),
            total_replacements,
            original.len(),
            current.len()
        );
        if let Some((offset, new_len)) = last_edit_span {
            let safe_offset = offset.min(current.len());
            let start_line = current[..safe_offset].bytes().filter(|&b| b == b'\n').count() + 1;
            let end_offset = safe_offset.saturating_add(new_len).min(current.len());
            let end_line = current[..end_offset].bytes().filter(|&b| b == b'\n').count() + 1;
            let lines: Vec<&str> = current.lines().collect();
            if !lines.is_empty() {
                let ctx_start = start_line.saturating_sub(2).max(1);
                let ctx_end = end_line.saturating_add(2).min(lines.len()).min(ctx_start + 11);
                msg.push('\n');
                for idx in ctx_start..=ctx_end {
                    msg.push_str(&format!("L{idx}: {}\n", lines[idx - 1]));
                }
            }
        }
        Ok((true, msg, None))
    }

    fn write_file(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let rel = args["path"].as_str().context("missing 'path' string")?;
        let content = args["content"]
            .as_str()
            .context("missing 'content' string")?;
        let path = self.resolve_path(rel, false)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, content)?;
        Ok((
            true,
            format!(
                "Wrote {rel} ({} bytes, {} lines).",
                content.len(),
                content.lines().count()
            ),
            None,
        ))
    }

    fn search_files(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let query = args["query"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("missing non-empty 'query' string")?;
        let file_pattern = args
            .get("file_pattern")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let case_insensitive = args
            .get("case_insensitive")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let max_matches = args
            .get("max_matches")
            .and_then(Value::as_u64)
            .map(|n| n.clamp(1, 200) as usize)
            .unwrap_or(50);
        let start_path = match args.get("path").and_then(Value::as_str) {
            Some(rel) if !rel.trim().is_empty() => self.resolve_path(rel, true)?,
            _ => self.root.clone(),
        };

        // Fast path: delegate to ripgrep (`rg`) when available on PATH for SIMD + .gitignore speed.
        if let Some(rg_out) =
            self.try_search_with_rg(query, &start_path, file_pattern, case_insensitive, max_matches)
        {
            return Ok((true, rg_out, None));
        }

        let needle = if case_insensitive {
            query.to_ascii_lowercase()
        } else {
            query.to_owned()
        };
        let mut results = Vec::new();
        let mut stack = vec![start_path];
        let mut truncated = false;

        while let Some(current) = stack.pop() {
            if current.is_dir() {
                if let Some(name) = current.file_name().and_then(|n| n.to_str())
                    && current != self.root
                    && SKIP_DIRS.contains(&name)
                {
                    continue;
                }
                let Ok(entries) = fs::read_dir(&current) else {
                    continue;
                };
                let mut children: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                children.sort();
                for child in children.into_iter().rev() {
                    stack.push(child);
                }
            } else if current.is_file() {
                let Ok(meta) = fs::metadata(&current) else {
                    continue;
                };
                if meta.len() > 2 * 1024 * 1024 {
                    continue;
                }
                let rel = current
                    .strip_prefix(&self.root)
                    .unwrap_or(&current)
                    .to_string_lossy()
                    .replace('\\', "/");
                if let Some(pattern) = file_pattern {
                    let filename = current
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&rel);
                    let target = if pattern.contains('/') { &rel } else { filename };
                    if !wildcard_match(pattern, target) {
                        continue;
                    }
                }
                let Ok(text) = fs::read_to_string(&current) else {
                    continue;
                };
                for (idx, line) in text.lines().enumerate() {
                    let matched = if case_insensitive {
                        line.to_ascii_lowercase().contains(&needle)
                    } else {
                        line.contains(&needle)
                    };
                    if matched {
                        let snippet: String = line.chars().take(240).collect();
                        results.push(format!("{rel}:{}: {snippet}", idx + 1));
                        if results.len() >= max_matches {
                            truncated = true;
                            break;
                        }
                    }
                }
                if truncated {
                    break;
                }
            }
        }

        if results.is_empty() {
            Ok((true, format!("No matches for '{query}'."), None))
        } else {
            let mut body = results.join("\n");
            if truncated {
                body.push_str(&format!("\n[... truncated at {max_matches} matches]"));
            }
            Ok((true, body, None))
        }
    }

    fn list_dir(&self, args: &Value) -> Result<(bool, String, Option<i32>)> {
        let max_depth = args
            .get("max_depth")
            .and_then(Value::as_u64)
            .map(|n| n.clamp(1, 6) as usize)
            .unwrap_or(3);
        let start_path = match args.get("path").and_then(Value::as_str) {
            Some(rel) if !rel.trim().is_empty() => self.resolve_path(rel, true)?,
            _ => self.root.clone(),
        };
        ensure!(start_path.is_dir(), "path is not a directory");

        let mut lines = Vec::new();
        let mut stack = vec![(start_path.clone(), 0usize)];
        let max_entries = 250;
        let mut truncated = false;

        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut children: Vec<PathBuf> =
                entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
            children.sort();
            for child in children.into_iter().rev() {
                let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if child.is_dir() && SKIP_DIRS.contains(&name) {
                    continue;
                }
                let rel = child
                    .strip_prefix(&self.root)
                    .unwrap_or(&child)
                    .to_string_lossy()
                    .replace('\\', "/");
                let suffix = if child.is_dir() { "/" } else { "" };
                lines.push(format!("{rel}{suffix}"));
                if lines.len() >= max_entries {
                    truncated = true;
                    break;
                }
                if child.is_dir() && depth + 1 < max_depth {
                    stack.push((child, depth + 1));
                }
            }
            if truncated {
                break;
            }
        }
        lines.sort();
        if truncated {
            lines.push(format!("[... truncated at {max_entries} entries]"));
        }
        Ok((true, lines.join("\n"), None))
    }

    fn try_search_with_rg(
        &self,
        query: &str,
        start_path: &Path,
        file_pattern: Option<&str>,
        case_insensitive: bool,
        max_matches: usize,
    ) -> Option<String> {
        let mut cmd = std::process::Command::new("rg");
        cmd.current_dir(&self.root)
            .args([
                "--no-heading",
                "--line-number",
                "--fixed-strings",
                "--color",
                "never",
                "--max-filesize",
                "2M",
            ]);
        if case_insensitive {
            cmd.arg("-i");
        }
        if let Some(glob) = file_pattern {
            cmd.args(["-g", glob]);
        }
        cmd.arg("--").arg(query).arg(start_path);

        let output = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let code = output.status.code()?;
        if code != 0 && code != 1 {
            return None;
        }
        if code == 1 || output.stdout.is_empty() {
            return Some(format!("No matches for '{query}'."));
        }
        let raw = String::from_utf8_lossy(&output.stdout);
        let mut lines = Vec::new();
        let mut truncated = false;
        for line in raw.lines() {
            let normalized = line.replace('\\', "/");
            let trimmed = normalized
                .strip_prefix(&format!("{}/", self.root.to_string_lossy().replace('\\', "/")))
                .unwrap_or(&normalized);
            let snippet: String = trimmed.chars().take(260).collect();
            lines.push(snippet);
            if lines.len() >= max_matches {
                truncated = true;
                break;
            }
        }
        if lines.is_empty() {
            return Some(format!("No matches for '{query}'."));
        }
        let mut body = lines.join("\n");
        if truncated {
            body.push_str(&format!("\n[... truncated at {max_matches} matches]"));
        }
        Some(body)
    }
}

/// Executes a single shell command with a fastsh-inspired Pipe Guard:
/// once the main shell process exits, pipe readers get a 200ms drain window so
/// orphaned background daemons holding stdout/stderr open never stall the agent.
async fn run_single_shell(
    command: &str,
    cwd: &Path,
    timeout_secs: u64,
) -> Result<(bool, String, Option<i32>)> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
        c
    } else {
        let mut c = Command::new("bash");
        c.args(["-lc", command]);
        c
    };
    cmd.current_dir(cwd)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .env("MANPAGER", "cat")
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().context("failed to spawn shell command")?;
    let stdout_buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let stderr_buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));

    let stdout_task = child.stdout.take().map(|mut pipe| {
        let buf = std::sync::Arc::clone(&stdout_buf);
        tokio::spawn(async move {
            let mut chunk = [0u8; 8192];
            while let Ok(n) = pipe.read(&mut chunk).await {
                if n == 0 {
                    break;
                }
                if let Ok(mut guard) = buf.lock() {
                    if guard.len() < 512 * 1024 {
                        guard.extend_from_slice(&chunk[..n]);
                    }
                }
            }
        })
    });
    let stderr_task = child.stderr.take().map(|mut pipe| {
        let buf = std::sync::Arc::clone(&stderr_buf);
        tokio::spawn(async move {
            let mut chunk = [0u8; 8192];
            while let Ok(n) = pipe.read(&mut chunk).await {
                if n == 0 {
                    break;
                }
                if let Ok(mut guard) = buf.lock() {
                    if guard.len() < 512 * 1024 {
                        guard.extend_from_slice(&chunk[..n]);
                    }
                }
            }
        })
    });

    let waited = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await;

    let drain = |task: Option<tokio::task::JoinHandle<()>>| async move {
        if let Some(handle) = task {
            if tokio::time::timeout(Duration::from_millis(200), handle)
                .await
                .is_err()
            {
                // Orphaned child still holds the pipe open; do not stall waiting for EOF.
            }
        }
    };

    match waited {
        Ok(Ok(status)) => {
            tokio::join!(drain(stdout_task), drain(stderr_task));
            let exit_code = status.code();
            let stdout_bytes = stdout_buf.lock().map(|g| g.clone()).unwrap_or_default();
            let stderr_bytes = stderr_buf.lock().map(|g| g.clone()).unwrap_or_default();
            let mut combined = String::new();
            if !stdout_bytes.is_empty() {
                combined.push_str(&String::from_utf8_lossy(&stdout_bytes));
            }
            if !stderr_bytes.is_empty() {
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                combined.push_str(&String::from_utf8_lossy(&stderr_bytes));
            }
            let header = match exit_code {
                Some(code) => format!("exit_code={code}\n"),
                None => "exit_code=terminated_by_signal\n".to_owned(),
            };
            let cleaned = clean_terminal_output(&combined);
            Ok((status.success(), format!("{header}{cleaned}"), exit_code))
        }
        Ok(Err(err)) => {
            if let Some(h) = stdout_task {
                h.abort();
            }
            if let Some(h) = stderr_task {
                h.abort();
            }
            bail!("shell execution failed: {err}")
        }
        Err(_) => {
            let _ = child.kill().await;
            let short_drain = |task: Option<tokio::task::JoinHandle<()>>| async move {
                if let Some(handle) = task {
                    let _ = tokio::time::timeout(Duration::from_millis(100), handle).await;
                }
            };
            tokio::join!(short_drain(stdout_task), short_drain(stderr_task));
            let stdout_bytes = stdout_buf.lock().map(|g| g.clone()).unwrap_or_default();
            let stderr_bytes = stderr_buf.lock().map(|g| g.clone()).unwrap_or_default();
            let mut combined = String::new();
            if !stdout_bytes.is_empty() {
                combined.push_str(&String::from_utf8_lossy(&stdout_bytes));
            }
            if !stderr_bytes.is_empty() {
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                combined.push_str(&String::from_utf8_lossy(&stderr_bytes));
            }
            let cleaned = clean_terminal_output(&combined);
            let mut msg = format!("exit_code=timeout\nCommand timed out after {timeout_secs}s.");
            if !cleaned.trim().is_empty() {
                let tail = truncate_head_tail(&cleaned, 4096);
                msg.push_str("\n[Partial output before timeout]\n");
                msg.push_str(&tail);
            }
            Ok((false, msg, None))
        }
    }
}

/// Strips ANSI CSI/OSC escape codes, collapses `\r` progress-bar overwrites to the final
/// visible line content, and compresses runs of >2 blank lines to reduce token bloat.
pub fn clean_terminal_output(raw: &str) -> String {
    let mut no_ansi = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'[' => {
                    // CSI sequence: ESC [ ... final byte in 0x40..=0x7E
                    i += 2;
                    while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                    continue;
                }
                b']' => {
                    // OSC sequence: ESC ] ... BEL or ST (ESC \)
                    i += 2;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                    continue;
                }
                _ => {}
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        no_ansi.push(ch);
        i += ch.len_utf8();
    }

    let mut out = String::with_capacity(no_ansi.len());
    let mut blank_run = 0usize;
    for raw_line in no_ansi.split('\n') {
        // Handle CRLF cleanly and collapse carriage-return progress-bar overwrites.
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let visible = line.rsplit('\r').next().unwrap_or(line);
        if visible.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 2 {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(visible);
            out.push('\n');
        }
    }
    if !raw.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Optional System-1 decision verdict returned by a lightweight local classifier
/// such as `SonicDecision-Nano` (~63 MiB, ~9ms P50) with calibrated confidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SonicDecisionVerdict {
    pub label: String,
    pub confidence: f32,
    #[serde(default)]
    pub should_continue: bool,
    #[serde(default)]
    pub needs_escalation: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

impl SonicDecisionVerdict {
    /// Parses either a native `{label, confidence, should_continue, needs_escalation}` payload
    /// or a generic `{label, score}` classifier payload.
    pub fn from_json(value: &Value) -> Option<Self> {
        let label = value["label"]
            .as_str()
            .or_else(|| value["decision"].as_str())
            .or_else(|| value["choice"].as_str())?
            .to_owned();
        let confidence = value["confidence"]
            .as_f64()
            .or_else(|| value["score"].as_f64())
            .unwrap_or(0.0) as f32;
        let should_continue = value["should_continue"].as_bool().unwrap_or_else(|| {
            matches!(
                label.to_ascii_lowercase().as_str(),
                "incomplete"
                    | "incomplete_or_deflecting"
                    | "deflecting"
                    | "needs_verification"
                    | "looping"
                    | "stagnated"
            )
        });
        let needs_escalation = value["needs_escalation"].as_bool().unwrap_or(false);
        let reason = value["reason"].as_str().map(str::to_owned);
        Some(Self {
            label,
            confidence,
            should_continue,
            needs_escalation,
            reason,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StagnationAction {
    Continue,
    Nudge(String),
    Halt(String),
}

/// Detects repeated identical failing tool invocations and prolonged shell no-progress streaks,
/// injecting corrective nudges or halting hopeless spin loops early to save latency and tokens.
#[derive(Clone, Debug)]
pub struct StagnationTracker {
    max_consecutive: u32,
    last_signature: Option<String>,
    streak: u32,
    shell_fail_streak: u32,
}

impl StagnationTracker {
    pub fn new(max_consecutive: u32) -> Self {
        Self {
            max_consecutive: max_consecutive.max(2),
            last_signature: None,
            streak: 0,
            shell_fail_streak: 0,
        }
    }

    pub fn record(&mut self, tool: &str, args: &str, outcome: &ToolOutcome) -> StagnationAction {
        if tool == "exec_shell" {
            if outcome.ok {
                self.shell_fail_streak = 0;
            } else {
                self.shell_fail_streak = self.shell_fail_streak.saturating_add(1);
            }
        }
        if outcome.ok {
            self.last_signature = None;
            self.streak = 0;
            return StagnationAction::Continue;
        }
        let mut hasher = Sha256::new();
        hasher.update(tool.as_bytes());
        hasher.update(b"\0");
        hasher.update(args.trim().as_bytes());
        hasher.update(b"\0");
        hasher.update(outcome.exit_code.unwrap_or(-1).to_le_bytes());
        let sig = format!("{:x}", hasher.finalize());

        if self.last_signature.as_deref() == Some(sig.as_str()) {
            self.streak += 1;
        } else {
            self.last_signature = Some(sig);
            self.streak = 1;
        }

        if self.streak > self.max_consecutive {
            StagnationAction::Halt(format!(
                "Stagnation breaker: tool '{tool}' failed with the same arguments {} consecutive times.",
                self.streak
            ))
        } else if self.streak >= 2 {
            StagnationAction::Nudge(format!(
                "\n\n[Harness Hint] You repeated the exact same failing `{tool}` call ({}x). Inspect the error output carefully and change your approach before retrying.",
                self.streak
            ))
        } else if tool == "exec_shell" && self.shell_fail_streak >= 14 {
            StagnationAction::Halt(format!(
                "No-progress breaker: {} consecutive failing `exec_shell` commands without a passing run.",
                self.shell_fail_streak
            ))
        } else if tool == "exec_shell" && matches!(self.shell_fail_streak, 6 | 10) {
            StagnationAction::Nudge(format!(
                "\n\n[Harness Strategy Shift] {} consecutive `exec_shell` commands have failed. Stop making small blind tweaks; step back, re-read the root error and core requirements, and try a fundamentally different diagnosis or approach.",
                self.shell_fail_streak
            ))
        } else {
            StagnationAction::Continue
        }
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn floor_char_boundary(text: &str, max_bytes: usize) -> usize {
    let mut end = max_bytes.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

/// Truncates long output while preserving 30% head (context) and 70% tail (errors/summaries).
pub fn truncate_head_tail(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    if max_bytes <= 128 {
        return text[..floor_char_boundary(text, max_bytes)].to_owned();
    }
    let marker_reserve = 96;
    let usable = max_bytes.saturating_sub(marker_reserve);
    let head_budget = usable * 3 / 10;
    let tail_budget = usable.saturating_sub(head_budget);

    let mut head_end = floor_char_boundary(text, head_budget);
    if let Some(nl) = text[..head_end].rfind('\n')
        && nl >= head_budget / 2
    {
        head_end = nl;
    }

    let mut tail_start = text.len().saturating_sub(tail_budget);
    while tail_start < text.len() && !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    if let Some(nl) = text[tail_start..].find('\n')
        && nl <= tail_budget / 2
    {
        tail_start += nl + 1;
    }

    if head_end >= tail_start {
        return text[..floor_char_boundary(text, max_bytes)].to_owned();
    }

    let omitted = tail_start - head_end;
    let marker = format!("\n\n[... omitted {omitted} bytes; showing head + tail ...]\n\n");
    let total = head_end + marker.len() + (text.len() - tail_start);
    if total > max_bytes {
        let excess = total - max_bytes;
        head_end = floor_char_boundary(text, head_end.saturating_sub(excess));
    }

    let mut out = String::with_capacity(max_bytes);
    out.push_str(&text[..head_end]);
    out.push_str(&marker);
    out.push_str(&text[tail_start..]);
    out
}

/// Compacts older large `role == "tool"` messages when total trajectory exceeds `threshold_bytes`,
/// keeping the system prompt, initial task, and the 4 most recent assistant tool batches intact.
pub fn compact_trajectory(messages: &mut [Value], threshold_bytes: usize) -> usize {
    let total_bytes: usize = messages
        .iter()
        .filter_map(|m| m["content"].as_str())
        .map(str::len)
        .sum();
    if total_bytes <= threshold_bytes {
        return 0;
    }
    let Some((keep_from, _)) = messages
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, m)| m["role"] == "assistant" && m["tool_calls"].is_array())
        .nth(3)
    else {
        return 0;
    };

    let mut compacted_count = 0;
    for msg in &mut messages[..keep_from] {
        if msg["role"] != "tool" {
            continue;
        }
        let Some(content) = msg["content"].as_str() else {
            continue;
        };
        if content.len() <= 1024 {
            continue;
        }
        let orig_bytes = content.len();
        let orig_lines = content.lines().count();
        let shrunk = truncate_head_tail(content, 512);
        msg["content"] = json!(format!(
            "[compacted from {orig_bytes} bytes, {orig_lines} lines]\n{shrunk}"
        ));
        compacted_count += 1;
    }
    compacted_count
}

/// Finds a unique contiguous line-span match in `haystack` where each line matches `needle`
/// after trimming trailing whitespace (`trim_end()`). Returns byte range `(start, end)` only
/// when there is exactly one match to prevent ambiguous edits.
fn find_unique_trailing_ws_match(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    let needle_lines: Vec<&str> = needle.lines().map(str::trim_end).collect();
    if needle_lines.is_empty() {
        return None;
    }
    let mut hay_spans: Vec<(usize, usize, &str)> = Vec::new();
    let mut offset = 0usize;
    for segment in haystack.split_inclusive('\n') {
        let end = offset + segment.len();
        let body = segment.trim_end_matches(['\r', '\n']);
        hay_spans.push((offset, offset + body.len(), body.trim_end()));
        offset = end;
    }
    if hay_spans.len() < needle_lines.len() {
        return None;
    }
    let mut found: Option<(usize, usize)> = None;
    for start_idx in 0..=hay_spans.len() - needle_lines.len() {
        let all_match = needle_lines
            .iter()
            .enumerate()
            .all(|(i, n)| hay_spans[start_idx + i].2 == *n);
        if all_match {
            if found.is_some() {
                // Ambiguous (>1 match) -> bail out safely.
                return None;
            }
            let byte_start = hay_spans[start_idx].0;
            let byte_end = hay_spans[start_idx + needle_lines.len() - 1].1;
            found = Some((byte_start, byte_end));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_workspace() -> (PathBuf, CodingWorkspace) {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mocon-coding-test-{}-{}-{id}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let ws = CodingWorkspace::new(CodingHarnessConfig::new(dir.clone())).unwrap();
        (dir, ws)
    }

    #[tokio::test]
    async fn workspace_tools_read_edit_search_list_and_block_escape() {
        let (dir, ws) = temp_workspace();

        let written = ws
            .execute_tool(
                "write_file",
                &json!({"path": "src/lib.rs", "content": "pub fn add(a: i32, b: i32) -> i32 {\n    a - b\n}\n"}),
            )
            .await;
        assert!(written.ok, "{}", written.output);

        let read = ws
            .execute_tool("read_file", &json!({"path": "src/lib.rs"}))
            .await;
        assert!(read.ok);
        assert!(read.output.contains("L2:     a - b"));

        let edited = ws
            .execute_tool(
                "edit_file",
                &json!({"path": "src/lib.rs", "old_text": "a - b", "new_text": "a + b"}),
            )
            .await;
        assert!(edited.ok, "{}", edited.output);

        let searched = ws
            .execute_tool("search_files", &json!({"query": "a + b"}))
            .await;
        assert!(searched.ok);
        assert!(searched.output.contains("src/lib.rs:2:"));

        let listed = ws.execute_tool("list_dir", &json!({})).await;
        assert!(listed.ok);
        assert!(listed.output.contains("src/lib.rs"));

        let escaped = ws
            .execute_tool("read_file", &json!({"path": "../secret.txt"}))
            .await;
        assert!(!escaped.ok);
        assert!(escaped.output.contains("escapes workspace root"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn exec_shell_runs_command_and_enforces_timeout() {
        let (dir, ws) = temp_workspace();

        let ok = ws
            .execute_tool("exec_shell", &json!({"command": "echo harness-ok"}))
            .await;
        assert!(ok.ok, "{}", ok.output);
        assert_eq!(ok.exit_code, Some(0));
        assert!(ok.output.contains("harness-ok"));

        let batch = ws
            .execute_tool(
                "exec_shell",
                &json!({"commands": ["echo batch-one", "echo batch-two"]}),
            )
            .await;
        assert!(batch.ok, "{}", batch.output);
        assert!(batch.output.contains("batch-one"));
        assert!(batch.output.contains("batch-two"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stagnation_tracker_nudges_then_halts_and_resets_on_success() {
        let mut tracker = StagnationTracker::new(3);
        let fail = ToolOutcome {
            ok: false,
            output: "err".into(),
            exit_code: Some(1),
            truncated: false,
        };
        let pass = ToolOutcome {
            ok: true,
            output: "ok".into(),
            exit_code: Some(0),
            truncated: false,
        };

        assert_eq!(
            tracker.record("exec_shell", "{\"command\":\"pytest\"}", &fail),
            StagnationAction::Continue
        );
        assert!(matches!(
            tracker.record("exec_shell", "{\"command\":\"pytest\"}", &fail),
            StagnationAction::Nudge(_)
        ));
        assert!(matches!(
            tracker.record("exec_shell", "{\"command\":\"pytest\"}", &fail),
            StagnationAction::Nudge(_)
        ));
        assert!(matches!(
            tracker.record("exec_shell", "{\"command\":\"pytest\"}", &fail),
            StagnationAction::Halt(_)
        ));

        assert_eq!(
            tracker.record("exec_shell", "{\"command\":\"pytest\"}", &pass),
            StagnationAction::Continue
        );
    }

    #[test]
    fn compact_trajectory_preserves_recent_four_batches() {
        let big = format!("START\n{}\nEND_FAIL", "a".repeat(4096));
        let mut messages = vec![
            json!({"role": "system", "content": CODING_SYSTEM_PROMPT}),
            json!({"role": "user", "content": "fix tests"}),
        ];
        for i in 0..5 {
            messages.push(json!({"role": "assistant", "content": "", "tool_calls": [{"id": format!("c{i}")}]}));
            messages.push(json!({"role": "tool", "tool_call_id": format!("c{i}"), "content": big.clone()}));
        }

        let compacted = compact_trajectory(&mut messages, 1024);
        assert_eq!(compacted, 1);
        let first_tool = messages[3]["content"].as_str().unwrap();
        assert!(first_tool.len() <= 1024);
        assert!(first_tool.contains("START"));
        assert!(first_tool.contains("END_FAIL"));
        // Recent 4 batches untouched
        assert_eq!(messages[5]["content"].as_str().unwrap().len(), big.len());
    }

    #[tokio::test]
    async fn preflight_snapshot_and_crlf_edit_diagnostics_work() {
        let (dir, ws) = temp_workspace();
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
        fs::write(
            dir.join("win.rs"),
            "fn demo() {\r\n    let x = 1;\r\n}\r\n",
        )
        .unwrap();

        let snap = ws.preflight_snapshot();
        assert!(snap.contains("Rust/Cargo"));
        assert!(snap.contains("Cargo.toml"));
        assert!(snap.contains("win.rs"));

        // LF old_text transparently edits CRLF file
        let edited = ws
            .execute_tool(
                "edit_file",
                &json!({"path": "win.rs", "old_text": "fn demo() {\n    let x = 1;\n}", "new_text": "fn demo() {\n    let x = 2;\n}"}),
            )
            .await;
        assert!(edited.ok, "{}", edited.output);
        assert_eq!(
            fs::read_to_string(dir.join("win.rs")).unwrap(),
            "fn demo() {\r\n    let x = 2;\r\n}\r\n"
        );

        // Mismatch reports nearest matching line number
        let miss = ws
            .execute_tool(
                "edit_file",
                &json!({"path": "win.rs", "old_text": "let x = 2;\n    let y = 99;", "new_text": "let x = 3;"}),
            )
            .await;
        assert!(!miss.ok);
        assert!(miss.output.contains("L2"), "{}", miss.output);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn multi_hunk_atomic_edit_and_file_pattern_search_work() {
        let (dir, ws) = temp_workspace();
        fs::write(dir.join("a.rs"), "let a = 1;\nlet b = 2;\n").unwrap();
        fs::write(dir.join("a.md"), "let a = 1;\n").unwrap();

        // Filter search to *.rs only
        let searched = ws
            .execute_tool(
                "search_files",
                &json!({"query": "let a = 1", "file_pattern": "*.rs"}),
            )
            .await;
        assert!(searched.ok);
        assert!(searched.output.contains("a.rs:1:"));
        assert!(!searched.output.contains("a.md"));

        // Atomic multi-hunk failure must NOT partially modify file
        let bad = ws
            .execute_tool(
                "edit_file",
                &json!({
                    "path": "a.rs",
                    "edits": [
                        {"old_text": "let a = 1;", "new_text": "let a = 10;"},
                        {"old_text": "nonexistent", "new_text": "x"}
                    ]
                }),
            )
            .await;
        assert!(!bad.ok);
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "let a = 1;\nlet b = 2;\n");

        // Atomic multi-hunk success applies both edits in 1 turn
        let good = ws
            .execute_tool(
                "edit_file",
                &json!({
                    "path": "a.rs",
                    "edits": [
                        {"old_text": "let a = 1;", "new_text": "let a = 10;"},
                        {"old_text": "let b = 2;", "new_text": "let b = 20;"}
                    ]
                }),
            )
            .await;
        assert!(good.ok, "{}", good.output);
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "let a = 10;\nlet b = 20;\n");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_tier_inference_and_adaptive_downgrade_work() {
        assert_eq!(ModelTier::infer("claude-sonnet-4-6"), ModelTier::Frontier);
        assert_eq!(ModelTier::infer("deepseek-chat"), ModelTier::Frontier);
        assert_eq!(ModelTier::infer("gpt-5.4"), ModelTier::Frontier);
        assert_eq!(ModelTier::infer("qwen2.5:7b"), ModelTier::Compact);
        assert_eq!(ModelTier::infer("qwen3.5-0.8b"), ModelTier::Compact);
        assert_eq!(ModelTier::infer("custom-mid-model"), ModelTier::Standard);

        let mut adaptive = AdaptiveStrategy::new(ModelTier::Frontier);
        assert!(!adaptive.downgraded());
        let bad_edit = ToolOutcome {
            ok: false,
            output: "Tool error (edit_file): old_text not found".into(),
            exit_code: None,
            truncated: false,
        };
        assert!(adaptive.observe_tool_outcome("edit_file", &bad_edit).is_none());
        assert!(adaptive.observe_tool_outcome("edit_file", &bad_edit).is_none());
        let hint = adaptive.observe_tool_outcome("edit_file", &bad_edit);
        assert!(hint.is_some());
        assert!(adaptive.downgraded());
        assert_eq!(adaptive.current().tier, ModelTier::Standard);
    }

    #[test]
    fn clean_terminal_output_strips_ansi_and_progress_bars() {
        let raw = "\x1b[32mCompiling\x1b[0m foo\r\nloading 10%\rloading 50%\rloading 100%\n\n\n\n\x1b[31merror\x1b[0m: boom";
        let cleaned = clean_terminal_output(raw);
        assert_eq!(cleaned, "Compiling foo\nloading 100%\n\n\nerror: boom");
    }

    #[test]
    fn sonic_decision_verdict_parses_calibrated_payloads() {
        let v = SonicDecisionVerdict::from_json(&json!({
            "label": "incomplete",
            "confidence": 0.92,
            "reason": "model proposed a fix without editing files"
        }))
        .unwrap();
        assert_eq!(v.label, "incomplete");
        assert!(v.should_continue);
        assert!(v.confidence > 0.9);
    }

    #[tokio::test]
    async fn tool_output_spills_to_file_and_is_readable_via_read_file() {
        let dir = std::env::temp_dir().join(format!(
            "mocon-spill-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let mut cfg = CodingHarnessConfig::new(dir.clone());
        cfg.max_tool_output_bytes = 512;
        let ws = CodingWorkspace::new(cfg).unwrap();

        let mut big = String::new();
        for i in 1..=120 {
            big.push_str(&format!("line {i:03}: payload_marker_{i}\n"));
        }
        fs::write(dir.join("big.txt"), &big).unwrap();

        let outcome = ws
            .execute_tool("read_file", &json!({"path": "big.txt", "start_line": 1, "end_line": 120}))
            .await;
        assert!(outcome.ok);
        assert!(outcome.truncated);
        assert!(outcome.output.contains("saved to: "));
        // Extract saved spill path and inspect omitted middle via read_file
        let marker = "saved to: ";
        let start = outcome.output.find(marker).unwrap() + marker.len();
        let end = outcome.output[start..].find(" — ").unwrap() + start;
        let spill_path = &outcome.output[start..end];

        let middle = ws
            .execute_tool(
                "read_file",
                &json!({"path": spill_path, "start_line": 55, "end_line": 65}),
            )
            .await;
        assert!(middle.ok, "{}", middle.output);
        assert!(middle.output.contains("payload_marker_60"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn edit_file_falls_back_to_unique_trailing_whitespace_match() {
        let (dir, ws) = temp_workspace();
        fs::write(dir.join("py.py"), "def foo():   \n    return 1  \n").unwrap();

        // Model omits trailing spaces -> Level-3 fallback should uniquely match and replace.
        let edited = ws
            .execute_tool(
                "edit_file",
                &json!({
                    "path": "py.py",
                    "old_text": "def foo():\n    return 1",
                    "new_text": "def foo():\n    return 42"
                }),
            )
            .await;
        assert!(edited.ok, "{}", edited.output);
        assert_eq!(
            fs::read_to_string(dir.join("py.py")).unwrap(),
            "def foo():\n    return 42\n"
        );

        // Ambiguous trailing-whitespace match must still fail safely.
        fs::write(dir.join("dup.py"), "x = 1  \nx = 1   \n").unwrap();
        let dup = ws
            .execute_tool(
                "edit_file",
                &json!({
                    "path": "dup.py",
                    "old_text": "x = 1",
                    "new_text": "x = 2"
                }),
            )
            .await;
        assert!(!dup.ok);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn timeout_preserves_captured_partial_output() {
        let (dir, ws) = temp_workspace();
        let cmd = if cfg!(windows) {
            "Write-Output 'BEFORE_HANG_MARKER'; Start-Sleep -Seconds 5"
        } else {
            "echo BEFORE_HANG_MARKER; sleep 5"
        };
        let outcome = ws
            .execute_tool("exec_shell", &json!({"command": cmd, "timeout_secs": 1}))
            .await;
        assert!(!outcome.ok);
        assert!(outcome.output.contains("exit_code=timeout"));
        assert!(outcome.output.contains("BEFORE_HANG_MARKER"), "{}", outcome.output);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn edit_file_returns_surrounding_numbered_context_snippet() {
        let (dir, ws) = temp_workspace();
        fs::write(
            dir.join("ctx.rs"),
            "fn a() {}\nfn b() {\n    let x = 1;\n}\nfn c() {}\n",
        )
        .unwrap();

        let edited = ws
            .execute_tool(
                "edit_file",
                &json!({"path": "ctx.rs", "old_text": "let x = 1;", "new_text": "let x = 99;"}),
            )
            .await;
        assert!(edited.ok, "{}", edited.output);
        assert!(edited.output.contains("L3:     let x = 99;"), "{}", edited.output);
        assert!(edited.output.contains("L2: fn b() {"), "{}", edited.output);
        assert!(edited.output.contains("L4: }"), "{}", edited.output);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_progress_shell_detector_nudges_at_six_and_halts_at_fourteen() {
        let mut tracker = StagnationTracker::new(3);
        let fail = ToolOutcome {
            ok: false,
            output: "exit_code=1\nfail".into(),
            exit_code: Some(1),
            truncated: false,
        };
        let pass = ToolOutcome {
            ok: true,
            output: "exit_code=0\nok".into(),
            exit_code: Some(0),
            truncated: false,
        };

        for i in 1..=5 {
            assert_eq!(
                tracker.record("exec_shell", &format!("{{\"command\":\"try {i}\"}}"), &fail),
                StagnationAction::Continue
            );
        }
        assert!(matches!(
            tracker.record("exec_shell", "{\"command\":\"try 6\"}", &fail),
            StagnationAction::Nudge(msg) if msg.contains("[Harness Strategy Shift]")
        ));
        for i in 7..=13 {
            let act = tracker.record("exec_shell", &format!("{{\"command\":\"try {i}\"}}"), &fail);
            if i == 10 {
                assert!(matches!(act, StagnationAction::Nudge(_)));
            } else {
                assert_eq!(act, StagnationAction::Continue);
            }
        }
        assert!(matches!(
            tracker.record("exec_shell", "{\"command\":\"try 14\"}", &fail),
            StagnationAction::Halt(msg) if msg.contains("No-progress breaker")
        ));
        // A passing shell run resets the streak cleanly.
        assert_eq!(
            tracker.record("exec_shell", "{\"command\":\"ok\"}", &pass),
            StagnationAction::Continue
        );
        assert_eq!(
            tracker.record("exec_shell", "{\"command\":\"try 15\"}", &fail),
            StagnationAction::Continue
        );
    }
}
