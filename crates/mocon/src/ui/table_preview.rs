use crate::plugins::interactive_table::{Cell, Table};
use crate::ui::theme;
use eframe::egui::{self, Frame, RichText, Stroke, Ui};
use std::time::{Duration, Instant};

pub(super) struct TablePreview {
    table: Table,
    filter: String,
    sort: Option<(usize, bool)>,
    page: usize,
    copied_at: Option<Instant>,
}

impl TablePreview {
    pub(super) fn new(table: Table) -> Self {
        Self {
            table,
            filter: String::new(),
            sort: None,
            page: 0,
            copied_at: None,
        }
    }

    fn markdown(&self, rows: &[&[Cell]]) -> String {
        if self.table.columns.is_empty() {
            return String::new();
        }
        let mut out = String::new();
        out.push_str("| ");
        out.push_str(&self.table.columns.join(" | "));
        out.push_str(" |\n| ");
        out.push_str(
            &self
                .table
                .columns
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | "),
        );
        out.push_str(" |");
        for row in rows {
            out.push_str("\n| ");
            let line = row
                .iter()
                .map(|cell| {
                    if matches!(cell, Cell::Empty) {
                        "—".to_string()
                    } else {
                        cell.text().replace('|', "\\|")
                    }
                })
                .collect::<Vec<_>>()
                .join(" | ");
            out.push_str(&line);
            out.push_str(" |");
        }
        out
    }

    pub(super) fn show(&mut self, ui: &mut Ui) {
        const PAGE_SIZE: usize = 25;
        let copied = self
            .copied_at
            .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
        if copied {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }

        ui.add_space(6.0);
        Frame::new()
            .fill(theme::paper())
            .stroke(Stroke::new(1.0, theme::line()))
            .shadow(theme::card_shadow())
            .corner_radius(14)
            .inner_margin(0)
            .show(ui, |ui| {
                // WorkBuddy-style table card header strip
                Frame::new()
                    .fill(theme::surface())
                    .corner_radius(egui::CornerRadius {
                        nw: 14,
                        ne: 14,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = ui.label(
                                RichText::new("表格").strong().color(theme::muted()),
                            );
                            let input_width = (ui.available_width() - 120.0).max(96.0);
                            let input = ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.filter)
                                        .hint_text("搜索单元格…")
                                        .desired_width(input_width)
                                        .char_limit(120),
                                )
                                .labelled_by(label.id);
                            if input.changed() {
                                self.page = 0;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let copy_label = if copied {
                                        "✓ 已复制"
                                    } else {
                                        "复制表格"
                                    };
                                    if ui.button(copy_label).clicked() {
                                        let rows = self.table.matching_rows(&self.filter, self.sort);
                                        ui.ctx().copy_text(self.markdown(&rows));
                                        self.copied_at = Some(Instant::now());
                                    }
                                },
                            );
                        });
                    });

                let mut count = 0;
                Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        egui::ScrollArea::both()
                            .auto_shrink([false, true])
                            .max_height((ui.available_height() - 56.0).max(80.0))
                            .show(ui, |ui| {
                                egui::Grid::new("interactive-table-grid")
                                    .striped(true)
                                    .spacing([14.0, 8.0])
                                    .min_col_width(96.0)
                                    .max_col_width(210.0)
                                    .show(ui, |ui| {
                                        for (index, title) in self.table.columns.iter().enumerate() {
                                            let ascending = self
                                                .sort
                                                .filter(|(column, _)| *column == index)
                                                .map(|(_, direction)| direction);
                                            let suffix = match ascending {
                                                Some(true) => " ↑",
                                                Some(false) => " ↓",
                                                None => "",
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!("{title}{suffix}"))
                                                            .color(theme::muted())
                                                            .strong(),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                self.sort =
                                                    Some((index, !ascending.unwrap_or(false)));
                                                self.page = 0;
                                            }
                                        }
                                        ui.end_row();
                                        let rows =
                                            self.table.matching_rows(&self.filter, self.sort);
                                        count = rows.len();
                                        self.page = self
                                            .page
                                            .min(count.div_ceil(PAGE_SIZE).saturating_sub(1));
                                        for row in rows
                                            .iter()
                                            .skip(self.page * PAGE_SIZE)
                                            .take(PAGE_SIZE)
                                        {
                                            for cell in *row {
                                                if matches!(cell, Cell::Empty) {
                                                    ui.label(
                                                        RichText::new("—").color(theme::muted()),
                                                    );
                                                } else {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(cell.text().as_ref())
                                                                .color(theme::ink()),
                                                        )
                                                        .wrap()
                                                        .selectable(true),
                                                    );
                                                }
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    });

                // Footer strip
                Frame::new()
                    .fill(theme::surface())
                    .corner_radius(egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 14,
                        se: 14,
                    })
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        if count == 0 {
                            ui.label(RichText::new("没有匹配行。").color(theme::muted()));
                        } else {
                            let pages = count.div_ceil(PAGE_SIZE);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("{count} / {} 行", self.table.rows.len()))
                                        .color(theme::muted()),
                                );
                                if pages > 1 {
                                    if ui
                                        .add_enabled(self.page > 0, egui::Button::new("上一页"))
                                        .clicked()
                                    {
                                        self.page -= 1;
                                    }
                                    ui.label(
                                        RichText::new(format!("第 {} / {pages} 页", self.page + 1))
                                            .color(theme::muted()),
                                    );
                                    if ui
                                        .add_enabled(
                                            self.page + 1 < pages,
                                            egui::Button::new("下一页"),
                                        )
                                        .clicked()
                                    {
                                        self.page += 1;
                                    }
                                }
                            });
                        }
                    });
            });
    }
}
