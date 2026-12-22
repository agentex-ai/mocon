use super::native_file::Kind;
use crate::run::{Artifact, Turn};
use anyhow::{Result, bail};
use std::{fmt::Write, time::Instant};

const SIZE: u32 = 17;

pub(super) fn requested_look(text: &str) -> Option<(&'static str, &'static str, bool)> {
    let text = text
        .trim()
        .trim_end_matches(['。', '！', '.', '!'])
        .trim_end();
    let text = text.strip_suffix("滤镜").unwrap_or(text).trim_end();
    let (text, suffix) = text.split_at_checked(text.len().checked_sub(3)?)?;
    if !suffix.eq_ignore_ascii_case("lut") {
        return None;
    }
    let text = text.to_ascii_lowercase();
    let text = text.strip_prefix('请').unwrap_or(&text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let rest = ["生成", "制作", "做", "generate ", "create "]
        .into_iter()
        .find_map(|verb| text.strip_prefix(verb))?
        .trim();
    let look = ["一个", "一份", "个", "a ", "an "]
        .into_iter()
        .find_map(|prefix| rest.strip_prefix(prefix))
        .unwrap_or(rest)
        .trim();
    // ponytail: fixed looks for normalized display RGB. Add a color model for custom looks or Log input.
    match look {
        "黑白" | "monochrome" | "black and white" | "grayscale" => {
            Some(("mocon-monochrome.cube", "Mocon Monochrome", true))
        }
        "暖调" | "暖色" | "暖色调" | "warm" => {
            Some(("mocon-warm.cube", "Mocon Warm", false))
        }
        _ => None,
    }
}

pub(super) fn generate(instruction: &str, kind: &Kind) -> Result<Turn> {
    let started = Instant::now();
    let Some((name, title, monochrome)) = requested_look(instruction) else {
        bail!("请指定一种已支持的风格，例如「生成黑白 LUT」或「生成暖调 LUT」");
    };
    let mut content = format!(
        "TITLE \"{title}\"\nLUT_3D_SIZE {SIZE}\nDOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 1.0 1.0 1.0\n"
    );
    // .cube advances red fastest, followed by green and blue.
    for blue in 0..SIZE {
        for green in 0..SIZE {
            for red in 0..SIZE {
                let [r, g, b] =
                    [red, green, blue].map(|index| f64::from(index) / f64::from(SIZE - 1));
                let [r, g, b] = if monochrome {
                    [0.2126 * r + 0.7152 * g + 0.0722 * b; 3]
                } else {
                    [
                        r + 0.32 * r * (1.0 - r),
                        g + 0.05 * g * (1.0 - g),
                        b - 0.32 * b * (1.0 - b),
                    ]
                };
                writeln!(content, "{r:.6} {g:.6} {b:.6}")?;
            }
        }
    }
    Ok(kind.finish(
        instruction,
        name,
        content,
        format!("已生成 `{name}`，适用于归一化的显示 RGB 素材。"),
        started,
    ))
}

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    let content = artifact.text_file()?;
    artifact.name.ends_with(".cube").then_some(content)
}
