use eframe::egui::{self, Color32, FontId, Shadow, Stroke, TextStyle};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use super::{CODE_SIZE, CONTROL_SIZE, DETAIL_SIZE};

static DARK_MODE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub(in crate::ui) fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub(in crate::ui) fn label(self) -> &'static str {
        match self {
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

pub(in crate::ui) fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub(in crate::ui) fn mode() -> ThemeMode {
    if is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    }
}

pub(in crate::ui) fn set_mode(mode: ThemeMode) {
    DARK_MODE.store(mode == ThemeMode::Dark, Ordering::Relaxed);
}

pub(in crate::ui) fn load_preference(root: &Path) -> ThemeMode {
    let path = root.join("appearance.txt");
    match fs::read_to_string(path).ok().as_deref().map(str::trim) {
        Some("dark") => ThemeMode::Dark,
        _ => ThemeMode::Light,
    }
}

pub(in crate::ui) fn save_preference(root: &Path, mode: ThemeMode) {
    let value = match mode {
        ThemeMode::Light => "light\n",
        ThemeMode::Dark => "dark\n",
    };
    let _ = fs::write(root.join("appearance.txt"), value);
}

// WorkBuddy Light × ChatGPT Dark semantic color tokens
pub(in crate::ui) fn canvas() -> Color32 {
    if is_dark() {
        Color32::from_rgb(22, 24, 23)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

pub(in crate::ui) fn workspace() -> Color32 {
    if is_dark() {
        Color32::from_rgb(29, 33, 31)
    } else {
        Color32::from_rgb(245, 247, 246)
    }
}

pub(in crate::ui) fn paper() -> Color32 {
    if is_dark() {
        Color32::from_rgb(33, 37, 35)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

pub(in crate::ui) fn surface() -> Color32 {
    if is_dark() {
        Color32::from_rgb(39, 44, 42)
    } else {
        Color32::from_rgb(241, 245, 243)
    }
}

pub(in crate::ui) fn ink() -> Color32 {
    if is_dark() {
        Color32::from_rgb(243, 246, 244)
    } else {
        Color32::from_rgb(17, 26, 23)
    }
}

pub(in crate::ui) fn muted() -> Color32 {
    if is_dark() {
        Color32::from_rgb(154, 166, 161)
    } else {
        Color32::from_rgb(89, 105, 99)
    }
}

pub(in crate::ui) fn line() -> Color32 {
    if is_dark() {
        Color32::from_rgb(47, 53, 50)
    } else {
        Color32::from_rgb(226, 234, 230)
    }
}

pub(in crate::ui) fn input_line() -> Color32 {
    if is_dark() {
        Color32::from_rgb(62, 70, 66)
    } else {
        Color32::from_rgb(208, 220, 214)
    }
}

pub(in crate::ui) fn accent() -> Color32 {
    if is_dark() {
        Color32::from_rgb(46, 200, 150)
    } else {
        Color32::from_rgb(21, 88, 68)
    }
}

pub(in crate::ui) fn action_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgb(244, 246, 245)
    } else {
        Color32::from_rgb(20, 45, 39)
    }
}

pub(in crate::ui) fn action_ink() -> Color32 {
    if is_dark() {
        Color32::from_rgb(20, 25, 23)
    } else {
        Color32::WHITE
    }
}

pub(in crate::ui) fn tint() -> Color32 {
    if is_dark() {
        Color32::from_rgb(29, 53, 44)
    } else {
        Color32::from_rgb(230, 242, 236)
    }
}

pub(in crate::ui) fn rail() -> Color32 {
    if is_dark() {
        Color32::from_rgb(17, 19, 18)
    } else {
        Color32::from_rgb(247, 248, 247)
    }
}

pub(in crate::ui) fn rail_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgb(33, 37, 35)
    } else {
        Color32::from_rgb(236, 241, 238)
    }
}

pub(in crate::ui) fn rail_ink() -> Color32 {
    if is_dark() {
        Color32::from_rgb(243, 246, 244)
    } else {
        Color32::from_rgb(17, 26, 23)
    }
}

pub(in crate::ui) fn rail_muted() -> Color32 {
    if is_dark() {
        Color32::from_rgb(138, 150, 145)
    } else {
        Color32::from_rgb(96, 112, 106)
    }
}

pub(in crate::ui) fn rail_selected() -> Color32 {
    if is_dark() {
        Color32::from_rgb(36, 42, 39)
    } else {
        Color32::from_rgb(229, 241, 236)
    }
}

pub(in crate::ui) fn red() -> Color32 {
    if is_dark() {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(180, 48, 56)
    }
}

pub(in crate::ui) fn error_surface() -> Color32 {
    if is_dark() {
        Color32::from_rgb(59, 30, 32)
    } else {
        Color32::from_rgb(253, 236, 236)
    }
}

pub(in crate::ui) fn online() -> Color32 {
    if is_dark() {
        Color32::from_rgb(34, 197, 94)
    } else {
        Color32::from_rgb(22, 163, 74)
    }
}

pub(in crate::ui) fn card_shadow() -> Shadow {
    Shadow {
        offset: [0, 3],
        blur: if is_dark() { 14 } else { 12 },
        spread: 0,
        color: if is_dark() {
            Color32::from_black_alpha(64)
        } else {
            Color32::from_rgba_unmultiplied(17, 36, 30, 14)
        },
    }
}

pub(in crate::ui) fn composer_shadow() -> Shadow {
    Shadow {
        offset: [0, 5],
        blur: if is_dark() { 22 } else { 18 },
        spread: 0,
        color: if is_dark() {
            Color32::from_black_alpha(96)
        } else {
            Color32::from_rgba_unmultiplied(17, 36, 30, 20)
        },
    }
}

pub(in crate::ui) fn apply_visuals(ctx: &egui::Context) {
    let dark = is_dark();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(ink());
    visuals.weak_text_color = Some(muted());
    visuals.hyperlink_color = accent();
    visuals.code_bg_color = surface();
    visuals.error_fg_color = red();
    visuals.extreme_bg_color = paper();
    visuals.selection.bg_fill = tint();
    visuals.selection.stroke = Stroke::new(1.0, accent());
    visuals.window_fill = paper();
    visuals.window_stroke = Stroke::new(1.0, line());
    visuals.window_corner_radius = 14.into();
    visuals.window_shadow = composer_shadow();
    visuals.panel_fill = canvas();
    visuals.faint_bg_color = surface();
    visuals.popup_shadow = card_shadow();

    visuals.widgets.inactive.weak_bg_fill = surface();
    visuals.widgets.inactive.bg_fill = surface();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, line());
    visuals.widgets.hovered.weak_bg_fill = tint();
    visuals.widgets.hovered.bg_fill = tint();
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, line());
    visuals.widgets.active.weak_bg_fill = tint();
    visuals.widgets.active.bg_fill = tint();
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    visuals.widgets.open.weak_bg_fill = tint();
    visuals.widgets.open.bg_fill = tint();
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, accent());
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line());

    visuals.widgets.inactive.corner_radius = 8.into();
    visuals.widgets.hovered.corner_radius = 8.into();
    visuals.widgets.active.corner_radius = 8.into();
    visuals.widgets.open.corner_radius = 8.into();

    let egui_theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(egui_theme);
    ctx.set_visuals_of(egui_theme, visuals);
    ctx.style_mut_of(egui_theme, |style| {
        style.text_styles.extend([
            (TextStyle::Body, FontId::proportional(CONTROL_SIZE)),
            (TextStyle::Button, FontId::proportional(CONTROL_SIZE)),
            (TextStyle::Small, FontId::proportional(DETAIL_SIZE)),
            (TextStyle::Monospace, FontId::monospace(CODE_SIZE)),
        ]);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.interact_size.y = 30.0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_preference_round_trips_and_switches_visuals() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_preference(dir.path()), ThemeMode::Light);

        save_preference(dir.path(), ThemeMode::Dark);
        assert_eq!(load_preference(dir.path()), ThemeMode::Dark);

        set_mode(ThemeMode::Dark);
        assert!(is_dark());
        let dark_canvas = canvas();
        let dark_ink = ink();

        set_mode(ThemeMode::Light);
        assert!(!is_dark());
        let light_canvas = canvas();
        let light_ink = ink();

        assert_ne!(dark_canvas, light_canvas);
        assert_ne!(dark_ink, light_ink);

        let ctx = egui::Context::default();
        set_mode(ThemeMode::Dark);
        apply_visuals(&ctx);
        assert!(ctx.style().visuals.dark_mode);

        set_mode(ThemeMode::Light);
        apply_visuals(&ctx);
        assert!(!ctx.style().visuals.dark_mode);
    }
}
