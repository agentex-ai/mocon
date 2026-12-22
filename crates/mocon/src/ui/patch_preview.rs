use super::{Artifact, CODE_SIZE, egui};
use std::ops::Range;

pub(super) fn supports(artifact: &Artifact) -> bool {
    artifact.name.rsplit_once('.').is_some_and(|(_, ext)| {
        ext.eq_ignore_ascii_case("patch") || ext.eq_ignore_ascii_case("diff")
    }) && artifact.content.starts_with("diff --git ")
}

pub(super) fn open_button(ui: &mut egui::Ui, name: &str) -> egui::Response {
    ui.add(egui::Button::new(format!("查看代码改动 · {name}")).truncate())
        .on_hover_text(name)
}

pub(super) struct Patch {
    files: Vec<File>,
    current: usize,
    added: usize,
    removed: usize,
}

struct File {
    path: String,
    rows: Vec<Row>,
    added: usize,
    removed: usize,
    digits: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct Row {
    old: Option<u32>,
    new: Option<u32>,
    text: String,
}

impl Patch {
    pub(super) fn skill_change(before: &str, after: &str) -> Option<Self> {
        if before == after {
            return None;
        }
        let old: Vec<_> = before.split_inclusive('\n').collect();
        let new: Vec<_> = after.split_inclusive('\n').collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let mut rows = Vec::new();
        let mut push = |old: Option<usize>, new: Option<usize>, line: &str| {
            rows.push(Row {
                old: old.map(|index| index as u32 + 1),
                new: new.map(|index| index as u32 + 1),
                text: line.trim_end_matches(['\r', '\n']).into(),
            });
        };
        for (index, line) in old[..prefix].iter().enumerate() {
            push(Some(index), Some(index), line);
        }
        let old_change = &old[prefix..old.len() - suffix];
        let new_change = &new[prefix..new.len() - suffix];
        let width = new_change.len() + 1;
        // ponytail: align ordinary skill documents with bounded LCS. Very large
        // changed ranges show removals/additions together without allocating a larger matrix.
        let mut remaining = vec![
            0_u16;
            (old_change.len() + 1)
                .checked_mul(width)
                .filter(|cells| *cells <= 1_000_000)
                .unwrap_or_default()
        ];
        if !remaining.is_empty() {
            for i in (0..old_change.len()).rev() {
                for j in (0..new_change.len()).rev() {
                    remaining[i * width + j] = if old_change[i] == new_change[j] {
                        remaining[(i + 1) * width + j + 1] + 1
                    } else {
                        remaining[(i + 1) * width + j].max(remaining[i * width + j + 1])
                    };
                }
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < old_change.len() || j < new_change.len() {
            if i < old_change.len() && j < new_change.len() && old_change[i] == new_change[j] {
                push(Some(prefix + i), Some(prefix + j), old_change[i]);
                i += 1;
                j += 1;
            } else if i < old_change.len()
                && (j == new_change.len()
                    || remaining.is_empty()
                    || remaining[(i + 1) * width + j] >= remaining[i * width + j + 1])
            {
                push(Some(prefix + i), None, old_change[i]);
                i += 1;
            } else {
                push(None, Some(prefix + j), new_change[j]);
                j += 1;
            }
        }
        for offset in 0..suffix {
            let previous = old.len() - suffix + offset;
            push(
                Some(previous),
                Some(new.len() - suffix + offset),
                old[previous],
            );
        }
        let added = rows.iter().filter(|row| row.old.is_none()).count();
        let removed = rows.iter().filter(|row| row.new.is_none()).count();
        let file = File {
            path: "SKILL.md".into(),
            rows,
            added,
            removed,
            digits: old.len().max(new.len()).to_string().len(),
        };
        Some(Self {
            files: vec![file],
            current: 0,
            added,
            removed,
        })
    }

    pub(super) fn parse(content: &str) -> Option<Self> {
        // ponytail: Git workflow patches are at most 24 KiB. Keep this reader bounded
        // for imported or older artifacts and use the existing plain preview above 64 KiB.
        if content.len() > 64 * 1024 {
            return None;
        }
        let files: Vec<_> = content
            .strip_prefix("diff --git ")?
            .split("\ndiff --git ")
            .map(File::parse)
            .collect::<Option<_>>()?;
        Some(Self {
            added: files.iter().map(|file| file.added).sum(),
            removed: files.iter().map(|file| file.removed).sum(),
            files,
            current: 0,
        })
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{} 个文件", self.files.len())).color(crate::ui::theme::muted()));
            ui.label(egui::RichText::new(format!("+{}", self.added)).color(crate::ui::theme::accent()));
            ui.label(egui::RichText::new(format!("−{}", self.removed)).color(crate::ui::theme::red()));
        });
        ui.add_space(7.0);
        if self.files.len() > 1 {
            egui::ComboBox::from_id_salt("patch-file")
                .selected_text(&self.files[self.current].path)
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| {
                    for (index, file) in self.files.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.current,
                            index,
                            format!("{}  +{} −{}", file.path, file.added, file.removed),
                        );
                    }
                });
        } else {
            let path = &self.files[0].path;
            ui.add(egui::Label::new(path).truncate())
                .on_hover_text(path);
        }
        ui.add_space(7.0);
        let file = &self.files[self.current];
        let height = 22.0;
        egui::ScrollArea::both()
            .id_salt(("patch-lines", self.current))
            .auto_shrink([false, false])
            .show_rows(ui, height, file.rows.len(), |ui, visible| {
                for row in &file.rows[visible] {
                    let (color, fill, sign) = match (row.old, row.new) {
                        (None, Some(_)) => (crate::ui::theme::accent(), crate::ui::theme::tint(), '+'),
                        (Some(_), None) => (crate::ui::theme::red(), crate::ui::theme::error_surface(), '-'),
                        (None, None) => (crate::ui::theme::muted(), crate::ui::theme::surface(), ' '),
                        (Some(_), Some(_)) => (crate::ui::theme::ink(), egui::Color32::TRANSPARENT, ' '),
                    };
                    let old = row.old.map_or_else(String::new, |value| value.to_string());
                    let new = row.new.map_or_else(String::new, |value| value.to_string());
                    let label = format!(
                        " {old:>width$} {new:>width$}  {sign} {}",
                        row.text,
                        width = file.digits,
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(ui.available_width(), height));
                            let background = ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(label)
                                        .monospace()
                                        .size(CODE_SIZE)
                                        .color(color),
                                )
                                .extend()
                                .selectable(true),
                            );
                            ui.painter().set(
                                background,
                                egui::Shape::rect_filled(ui.min_rect(), 0.0, fill),
                            );
                        },
                    );
                }
            });
    }
}

impl File {
    fn parse(section: &str) -> Option<Self> {
        let mut lines = section.lines().skip(1).peekable();
        while lines.peek().is_some_and(|line| {
            ["index ", "new file mode ", "deleted file mode "]
                .iter()
                .any(|prefix| line.starts_with(prefix))
        }) {
            lines.next();
        }
        let old_path = lines.next()?.strip_prefix("--- ")?;
        let new_path = lines.next()?.strip_prefix("+++ ")?;
        let path = if new_path == "/dev/null" {
            old_path.strip_prefix("a/")?
        } else {
            new_path.strip_prefix("b/")?
        };
        let mut file = Self {
            path: path.trim_end_matches('\t').to_owned(),
            rows: Vec::new(),
            added: 0,
            removed: 0,
            digits: 1,
        };
        while let Some(header) = lines.next() {
            let (ranges, _) = header.strip_prefix("@@ ")?.split_once(" @@")?;
            let (old, new) = ranges.split_once(' ')?;
            let mut old = line_range(old.strip_prefix('-')?)?;
            let mut new = line_range(new.strip_prefix('+')?)?;
            file.digits = file
                .digits
                .max(old.end.max(new.end).saturating_sub(1).to_string().len());
            file.rows.push(Row {
                old: None,
                new: None,
                text: header.to_owned(),
            });
            while !old.is_empty() || !new.is_empty() {
                let line = lines.next()?;
                let (older, newer, text) = if let Some(text) = line.strip_prefix(' ') {
                    (Some(old.next()?), Some(new.next()?), text)
                } else if let Some(text) = line.strip_prefix('+') {
                    file.added += 1;
                    (None, Some(new.next()?), text)
                } else if let Some(text) = line.strip_prefix('-') {
                    file.removed += 1;
                    (Some(old.next()?), None, text)
                } else {
                    return None;
                };
                file.rows.push(Row {
                    old: older,
                    new: newer,
                    text: text.to_owned(),
                });
                if lines.peek() == Some(&r"\ No newline at end of file") {
                    file.rows.push(Row {
                        old: None,
                        new: None,
                        text: lines.next()?.to_owned(),
                    });
                }
            }
        }
        (file.added + file.removed > 0).then_some(file)
    }
}

fn line_range(value: &str) -> Option<Range<u32>> {
    let (start, length) = value.split_once(',').unwrap_or((value, "1"));
    let start: u32 = start.parse().ok()?;
    let length = length.parse().ok()?;
    Some(start..start.checked_add(length)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_diff_aligns_unchanged_lines_between_separate_edits() {
        let patch = Patch::skill_change(
            "head\nold\nkept\nremoved\ntail\n",
            "head\nnew\nkept\ntail\n",
        )
        .expect("two edits");
        assert_eq!((patch.added, patch.removed), (1, 2));
        assert!(
            patch.files[0]
                .rows
                .iter()
                .any(|row| { row.old == Some(3) && row.new == Some(3) && row.text == "kept" })
        );
    }
    use anyhow::{Context, Result};
    use serde_json::json;

    const SAMPLE: &str = concat!(
        "diff --git a/src/app.rs b/src/app.rs\n",
        "index 92a8..9108 100644\n",
        "--- a/src/app.rs\n+++ b/src/app.rs\n",
        "@@ -9,2 +9,2 @@\n const CONTEXT: u8 = 9;\n--- old\n+++ new\n",
        "\\ No newline at end of file\n",
        "diff --git b/tests/check.rs b/tests/check.rs\n",
        "new file mode 100644\nindex 0000..91e8\n",
        "--- /dev/null\n+++ b/tests/check.rs\n@@ -0,0 +1,2 @@\n+first\n+\n",
    );

    #[test]
    fn patch_hunk_counts_preserve_header_like_lines_and_new_files() -> Result<()> {
        let patch = Patch::parse(SAMPLE).context("有效补丁未识别")?;
        assert_eq!((patch.files.len(), patch.added, patch.removed), (2, 3, 1));
        let file = &patch.files[0];
        assert_eq!(file.path, "src/app.rs");
        assert_eq!(
            file.rows[2],
            Row {
                old: Some(10),
                new: None,
                text: "-- old".into()
            }
        );
        assert_eq!(
            file.rows[3],
            Row {
                old: None,
                new: Some(10),
                text: "++ new".into()
            }
        );
        assert_eq!(file.rows[4].text, r"\ No newline at end of file");
        let file = &patch.files[1];
        assert_eq!(file.path, "tests/check.rs");
        assert_eq!(
            file.rows[2],
            Row {
                old: None,
                new: Some(2),
                text: String::new()
            }
        );
        assert!(Patch::parse(&SAMPLE.replace("+1,2", "+1,3")).is_none());
        Ok(())
    }

    fn painted(output: &egui::FullOutput, text: &str) -> bool {
        fn contains(shape: &egui::Shape, text: &str) -> bool {
            match shape {
                egui::Shape::Text(shape) => shape.galley.text().contains(text),
                egui::Shape::Vec(shapes) => shapes.iter().any(|shape| contains(shape, text)),
                _ => false,
            }
        }
        output
            .shapes
            .iter()
            .any(|shape| contains(&shape.shape, text))
    }

    #[test]
    fn installed_code_patch_opens_saved_diff_from_the_thread() -> Result<()> {
        use super::super::{App, PreviewSource};

        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/code-patch");
        std::fs::create_dir_all(&plugin)?;
        std::fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../plugins/code-patch/plugin.toml"),
        )?;
        let mut app = App::open(root.path().into())?;
        let turn = serde_json::from_value(json!({
            "prompt":"检查变更", "model":"fixture", "reply":"已保存补丁", "status":"Complete", "attachments":[],
            "artifacts":[{"name":"change.patch", "content":SAMPLE}],
            "activities":[{"elapsed_ms":0, "kind":{"Tool":{"title":"保存补丁", "ok":true, "preview":{"Artifact":0}}}}]
        }))?;
        let (task, record) = app.history.begin(None, turn, &[])?;
        app.select(Some(task));
        assert!(app.patch_preview_enabled());
        let ctx = egui::Context::default();
        super::super::install_style(&ctx, super::super::load_fonts());
        ctx.enable_accesskit();
        let render = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1024.0, 660.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    if !app.previews.is_empty() {
                        let enabled = app.patch_preview_enabled();
                        app.previews
                            .show(ctx, &mut app.markdown, crate::ui::theme::canvas(), false, enabled);
                    }
                    egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
                },
            )
        };
        let button = render(&mut app, Vec::new())
            .platform_output
            .accesskit_update
            .context("缺少可访问的界面记录")?
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some("查看代码改动 · change.patch"))
            .map(|(id, _)| id)
            .context("对话中缺少查看改动的入口")?;
        let _ = render(
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target: button,
                    data: None,
                },
            )],
        );
        assert!(app.previews.activate(PreviewSource::Artifact(record.id, 0)));
        let _ = render(&mut app, Vec::new());
        let diff = render(&mut app, Vec::new());
        assert!(painted(&diff, "2 个文件"));
        assert!(painted(&diff, "10  + ++ new"));

        std::fs::write(plugin.join(".mocon-disabled"), "")?;
        app.reload_plugins();
        assert!(!app.patch_preview_enabled());
        let raw = render(&mut app, Vec::new());
        assert!(painted(&raw, "diff --git a/src/app.rs"));
        assert!(!painted(&raw, "2 个文件"));
        assert!(!painted(&raw, "查看代码改动 · change.patch"));
        Ok(())
    }
}
