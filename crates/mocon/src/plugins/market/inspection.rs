use super::{SkillArchive, SkillPreview};
use anyhow::Result;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub(crate) struct Inspection {
    pub(crate) text_files_checked: usize,
    pub(crate) operations: Vec<Operation>,
    pub(crate) shell_blocks: Vec<ShellBlock>,
    pub(crate) shell_blocks_total: usize,
}

#[derive(Serialize)]
pub(crate) struct Operation {
    pub(crate) name: String,
    pub(crate) mcp_bindings: BTreeSet<String>,
}

#[derive(Serialize)]
pub(crate) struct ShellBlock {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) language: String,
}

impl SkillPreview {
    pub(crate) fn inspect_details(&self) -> Result<Inspection> {
        let archive_references = self
            .package
            .archive
            .as_deref()
            .map(|raw| SkillArchive::read(raw)?.references())
            .transpose()?
            .flatten();
        let references = archive_references
            .as_ref()
            .or(self.package.references.as_ref());
        let document = std::str::from_utf8(&self.package.document)?;
        let texts = std::iter::once(("SKILL.md", document)).chain(
            references
                .into_iter()
                .flat_map(|pack| &pack.files)
                .map(|file| (file.name.as_str(), file.text.as_str())),
        );
        let mut text_files_checked = 0;
        let mut shell_blocks_total = 0;
        let mut shell_blocks = Vec::new();
        for (file, text) in texts {
            text_files_checked += 1;
            for (line, language) in shell_fences(text) {
                shell_blocks_total += 1;
                // ponytail: count every match and show the first 64 locations. Add paging if reviews need more.
                if shell_blocks.len() < 64 {
                    shell_blocks.push(ShellBlock {
                        file: file.to_owned(),
                        line,
                        language,
                    });
                }
            }
        }
        Ok(Inspection {
            text_files_checked,
            operations: self
                .package
                .operations
                .iter()
                .map(|operation| Operation {
                    name: operation.name(),
                    mcp_bindings: operation.required_bindings().map(str::to_owned).collect(),
                })
                .collect(),
            shell_blocks,
            shell_blocks_total,
        })
    }
}

fn shell_fences(text: &str) -> impl Iterator<Item = (usize, String)> {
    // ponytail: match top-level fenced blocks. Use a Markdown parser if nested fences need coverage.
    let mut open = None;
    text.lines().enumerate().filter_map(move |(line, raw)| {
        let trimmed = raw.trim_start_matches(' ');
        if raw.len() - trimmed.len() >= 4 {
            return None;
        }
        let mark = *trimmed.as_bytes().first()?;
        if !matches!(mark, b'`' | b'~') {
            return None;
        }
        let width = trimmed.bytes().take_while(|byte| *byte == mark).count();
        if width < 3 {
            return None;
        }
        let info = trimmed[width..].trim();
        if let Some((opening_mark, opening_width)) = open {
            if mark == opening_mark && width >= opening_width && info.is_empty() {
                open = None;
            }
            return None;
        }
        if mark == b'`' && info.contains('`') {
            return None;
        }
        open = Some((mark, width));
        let language = info.split_whitespace().next()?.to_ascii_lowercase();
        matches!(
            language.as_str(),
            "sh" | "shell"
                | "bash"
                | "zsh"
                | "fish"
                | "powershell"
                | "pwsh"
                | "ps1"
                | "cmd"
                | "bat"
        )
        .then_some((line + 1, language))
    })
}
