use crate::run::{self, Artifact, Turn};
use anyhow::{Context, Result, ensure};
use std::{
    fmt::{Display, Write as _},
    path::{Path, PathBuf},
    time::Instant,
};

const ARTIFACT_NAME: &str = "mocon-plate.dxf";
const EXAMPLE: &str = "请输入「生成矩形板：120×80 mm，四角孔直径 5 mm，孔中心距相邻边 10 mm」";

pub(super) struct Plate {
    pub(super) width: u32,
    pub(super) height: u32,
    radius: u32,
    holes: Option<Holes>,
    pub(super) cutout: Option<Cutout>,
}

pub(super) type Point = (u32, u32);

pub(super) struct Corner {
    pub(super) start: Point,
    pub(super) centre: Point,
    pub(super) end: Point,
}

pub(super) struct Cutout {
    pub(super) lower_left: Point,
    pub(super) upper_right: Point,
}

struct Holes {
    diameter: u32,
    inset: u32,
}

fn without_unit(text: &str) -> Option<&str> {
    let text = text.trim();
    ["毫米", "mm", "MM"]
        .iter()
        .find_map(|unit| text.strip_suffix(unit))
        .map(str::trim_end)
}

fn micrometres(text: &str) -> Result<u32> {
    let parsed = || {
        let number = |text: &str| {
            text.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| text.parse::<u32>().ok())
                .flatten()
        };
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let scaled = match fraction.len() {
            0 if !text.contains('.') => 0,
            1..=3 => number(fraction)? * 10u32.pow(3 - fraction.len() as u32),
            _ => return None,
        };
        number(whole)?
            .checked_mul(1000)?
            .checked_add(scaled)
            .filter(|value| *value > 0)
    };
    parsed().with_context(|| format!("尺寸 {text} 无效。填写大于零的毫米数，最多三位小数。"))
}

pub(super) fn millimetres(text: &str) -> Result<u32> {
    micrometres(without_unit(text).context("请用 mm 或毫米填写尺寸")?)
}

fn dimensions(width: &str, height: &str) -> Result<Point> {
    Ok((
        micrometres(without_unit(width).unwrap_or(width.trim()))?,
        millimetres(height)?,
    ))
}

pub(super) fn command(label: &str) -> bool {
    let label = label.trim();
    ["生成矩形板", "绘制矩形板"]
        .iter()
        .filter_map(|verb| label.strip_prefix(verb))
        .map(str::trim)
        .any(|suffix| suffix.is_empty() || suffix.eq_ignore_ascii_case("dxf"))
        || label
            .strip_prefix("生成板件")
            .is_some_and(|suffix| suffix.trim().eq_ignore_ascii_case("dxf"))
}

impl Plate {
    fn parse(instruction: &str) -> Result<Self> {
        ensure!(
            instruction.len() <= run::MAX_PROMPT,
            "矩形板请求超过 16 KiB"
        );
        let text = instruction.trim();
        let text = text.strip_prefix('请').unwrap_or(text).trim_start();
        let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
        let fields = text
            .split_once(['：', ':'])
            .filter(|(label, _)| command(label))
            .map_or(text, |(_, fields)| fields);
        Self::from_fields(fields, EXAMPLE)
    }

    pub(super) fn from_fields(fields: &str, example: &str) -> Result<Self> {
        let fields = fields.trim().trim_end_matches(['。', '！', '!']);
        let mut fields = fields.split(['，', ',', '；', ';']).map(str::trim);
        let dimension = fields.next().with_context(|| example.to_owned())?;
        let (width, height) = if let Some((width, height)) = dimension.split_once(['×', 'x', 'X'])
        {
            dimensions(width, height)?
        } else {
            let width = dimension
                .strip_prefix('宽')
                .with_context(|| example.to_owned())?;
            let height = fields
                .next()
                .and_then(|field| field.strip_prefix('高'))
                .with_context(|| example.to_owned())?;
            (millimetres(width)?, millimetres(height)?)
        };

        let (mut radius, mut diameter, mut inset) = (None, None, None);
        let (mut opening, mut left, mut bottom) = (None, None, None);
        for field in fields {
            if let Some(size) = field.strip_prefix("矩形开窗") {
                ensure!(opening.is_none(), "请只填写一次矩形开窗尺寸");
                let (w, h) = size
                    .trim_start_matches(['：', ':', ' '])
                    .split_once(['×', 'x', 'X'])
                    .context("请填写矩形开窗宽×高，单位 mm")?;
                opening = Some(dimensions(w, h)?);
                continue;
            }
            let entries = [
                (&["四角圆角半径", "圆角半径"][..], &mut radius),
                (&["四角孔直径"][..], &mut diameter),
                (&["孔中心距相邻边", "孔中心距边"][..], &mut inset),
                (&["开窗距左边"][..], &mut left),
                (&["开窗距下边"][..], &mut bottom),
            ];
            let (value, slot) = entries
                .into_iter()
                .find_map(|(prefixes, slot)| {
                    prefixes
                        .iter()
                        .find_map(|prefix| field.strip_prefix(prefix))
                        .map(|value| (value, slot))
                })
                .with_context(|| format!("无法识别板件尺寸「{field}」"))?;
            ensure!(slot.is_none(), "请只填写一次尺寸「{field}」");
            *slot = Some(millimetres(value)?);
        }
        let radius = radius.unwrap_or(0);
        ensure!(
            u64::from(radius) * 2 < u64::from(width.min(height)),
            "圆角半径须小于板宽和板高的一半"
        );
        let holes = match (diameter, inset) {
            (Some(diameter), Some(inset)) => {
                ensure!(
                    u64::from(inset) * 2 > u64::from(diameter),
                    "孔中心距边须大于孔半径"
                );
                ensure!(
                    u64::from(width.min(height)) > u64::from(inset) * 2 + u64::from(diameter),
                    "当前尺寸的四角孔会相交或相切，请调整板宽、板高、孔径或孔距"
                );
                if inset < radius {
                    let offset = u128::from(radius - inset) * 2;
                    let clearance = u128::from(radius) * 2 - u128::from(diameter);
                    ensure!(
                        2 * offset.pow(2) < clearance.pow(2),
                        "四角孔会与圆角边相交或相切"
                    );
                }
                Some(Holes { diameter, inset })
            }
            (None, None) => None,
            _ => anyhow::bail!("请同时填写四角孔直径和孔中心距两条相邻边的距离"),
        };
        let cutout = match (opening, left, bottom) {
            (Some((w, h)), Some(left), Some(bottom)) => Some(Cutout {
                lower_left: (left, bottom),
                upper_right: (
                    left.checked_add(w).context("开窗宽度超出板件尺寸")?,
                    bottom.checked_add(h).context("开窗高度超出板件尺寸")?,
                ),
            }),
            (None, None, None) => None,
            _ => anyhow::bail!("请同时填写矩形开窗宽高，以及开窗距左边和下边的距离"),
        };
        let plate = Self {
            width,
            height,
            radius,
            holes,
            cutout,
        };
        plate.check_cutout()?;
        Ok(plate)
    }

    fn check_cutout(&self) -> Result<()> {
        let Some(window) = &self.cutout else {
            return Ok(());
        };
        let (left, bottom) = window.lower_left;
        let (right, top) = window.upper_right;
        for (x, y) in [(left, bottom), (left, top), (right, bottom), (right, top)] {
            ensure!(
                x > 0 && x < self.width && y > 0 && y < self.height,
                "开窗须完全位于板内"
            );
            if self.radius > 0 {
                let dx = self.radius.saturating_sub(x.min(self.width - x));
                let dy = self.radius.saturating_sub(y.min(self.height - y));
                ensure!(
                    u128::from(dx).pow(2) + u128::from(dy).pow(2) < u128::from(self.radius).pow(2),
                    "开窗与圆角边相交或相切"
                );
            }
        }
        if let Some((diameter, centres)) = self.hole_layout() {
            for (x, y) in centres {
                let dx = left.saturating_sub(x).max(x.saturating_sub(right));
                let dy = bottom.saturating_sub(y).max(y.saturating_sub(top));
                ensure!(
                    4 * (u128::from(dx).pow(2) + u128::from(dy).pow(2))
                        > u128::from(diameter).pow(2),
                    "开窗与安装孔相交或相切"
                );
            }
        }
        Ok(())
    }

    pub(super) fn corners(&self) -> Option<[Corner; 4]> {
        let (w, h, r) = (self.width, self.height, self.radius);
        (r > 0).then_some([
            Corner {
                start: (w - r, 0),
                centre: (w - r, r),
                end: (w, r),
            },
            Corner {
                start: (w, h - r),
                centre: (w - r, h - r),
                end: (w - r, h),
            },
            Corner {
                start: (r, h),
                centre: (r, h - r),
                end: (0, h - r),
            },
            Corner {
                start: (0, r),
                centre: (r, r),
                end: (r, 0),
            },
        ])
    }

    pub(super) fn profile_notes(&self) -> String {
        let mut description = String::new();
        if self.radius > 0 {
            description.push_str(&format!("四角圆角半径 {} 毫米。", mm(self.radius)));
        }
        if let Some(window) = &self.cutout {
            let (left, bottom) = window.lower_left;
            let (right, top) = window.upper_right;
            description.push_str(&format!(
                "矩形开窗 {}×{} 毫米，距左边 {} 毫米、距下边 {} 毫米。",
                mm(right - left),
                mm(top - bottom),
                mm(left),
                mm(bottom)
            ));
        }
        description
    }

    pub(super) fn hole_layout(&self) -> Option<(u32, [(u32, u32); 4])> {
        let holes = self.holes.as_ref()?;
        let i = holes.inset;
        Some((
            holes.diameter,
            [
                (i, i),
                (self.width - i, i),
                (self.width - i, self.height - i),
                (i, self.height - i),
            ],
        ))
    }

    fn dxf(&self) -> String {
        let mut dxf = String::new();
        tags(
            &mut dxf,
            &[
                (0, "SECTION"),
                (2, "HEADER"),
                (9, "$ACADVER"),
                (1, "AC1015"),
                (9, "$INSUNITS"),
                (70, "4"),
                (9, "$MEASUREMENT"),
                (70, "1"),
                (9, "$HANDSEED"),
                (5, "100"),
                (0, "ENDSEC"),
                (0, "SECTION"),
                (2, "TABLES"),
                (0, "TABLE"),
                (2, "LTYPE"),
                (5, "10"),
                (330, "0"),
                (100, "AcDbSymbolTable"),
                (70, "1"),
                (0, "LTYPE"),
                (5, "11"),
                (330, "10"),
                (100, "AcDbSymbolTableRecord"),
                (100, "AcDbLinetypeTableRecord"),
                (2, "CONTINUOUS"),
                (70, "0"),
                (3, "Solid line"),
                (72, "65"),
                (73, "0"),
                (40, "0"),
                (0, "ENDTAB"),
                (0, "TABLE"),
                (2, "LAYER"),
                (5, "20"),
                (330, "0"),
                (100, "AcDbSymbolTable"),
            ],
        );
        tag(&mut dxf, 70, 3 + usize::from(self.cutout.is_some()));
        let layers = [
            ("21", "0", "7", "25"),
            ("22", "OUTLINE", "7", "25"),
            ("23", "HOLES", "4", "18"),
        ];
        for (handle, name, colour, lineweight) in layers
            .into_iter()
            .chain(self.cutout.as_ref().map(|_| ("24", "CUTOUTS", "1", "18")))
        {
            tags(
                &mut dxf,
                &[
                    (0, "LAYER"),
                    (5, handle),
                    (330, "20"),
                    (100, "AcDbSymbolTableRecord"),
                    (100, "AcDbLayerTableRecord"),
                    (2, name),
                    (70, "0"),
                    (62, colour),
                    (6, "CONTINUOUS"),
                    (370, lineweight),
                ],
            );
        }
        tags(
            &mut dxf,
            &[
                (0, "ENDTAB"),
                (0, "ENDSEC"),
                (0, "SECTION"),
                (2, "ENTITIES"),
            ],
        );
        if let Some(corners) = self.corners() {
            let vertices: Vec<_> = corners
                .into_iter()
                .flat_map(|corner| [(corner.start, true), (corner.end, false)])
                .collect();
            polyline(&mut dxf, "30", "OUTLINE", &vertices);
        } else {
            polyline(
                &mut dxf,
                "30",
                "OUTLINE",
                &[
                    ((0, 0), false),
                    ((self.width, 0), false),
                    ((self.width, self.height), false),
                    ((0, self.height), false),
                ],
            );
        }
        if let Some(window) = &self.cutout {
            let (left, bottom) = window.lower_left;
            let (right, top) = window.upper_right;
            polyline(
                &mut dxf,
                "35",
                "CUTOUTS",
                &[
                    ((left, bottom), false),
                    ((left, top), false),
                    ((right, top), false),
                    ((right, bottom), false),
                ],
            );
        }
        if let Some((diameter, centres)) = self.hole_layout() {
            for (handle, (x, y)) in ["31", "32", "33", "34"].into_iter().zip(centres) {
                tags(
                    &mut dxf,
                    &[
                        (0, "CIRCLE"),
                        (5, handle),
                        (100, "AcDbEntity"),
                        (8, "HOLES"),
                        (100, "AcDbCircle"),
                    ],
                );
                tag(&mut dxf, 10, mm(x));
                tag(&mut dxf, 20, mm(y));
                tag(&mut dxf, 30, 0);
                tag(&mut dxf, 40, decimal(u64::from(diameter) * 5));
            }
        }
        tags(&mut dxf, &[(0, "ENDSEC"), (0, "EOF")]);
        dxf
    }
}

pub(super) fn mm(value: u32) -> String {
    decimal(u64::from(value) * 10)
}

fn polyline(dxf: &mut String, handle: &str, layer: &str, vertices: &[(Point, bool)]) {
    tags(
        dxf,
        &[
            (0, "LWPOLYLINE"),
            (5, handle),
            (100, "AcDbEntity"),
            (8, layer),
            (100, "AcDbPolyline"),
        ],
    );
    tag(dxf, 90, vertices.len());
    tag(dxf, 70, 1);
    for &((x, y), quarter_arc) in vertices {
        tag(dxf, 10, mm(x));
        tag(dxf, 20, mm(y));
        if quarter_arc {
            // DXF stores the tangent of one quarter of the included angle.
            tag(dxf, 42, std::f64::consts::SQRT_2 - 1.0);
        }
    }
}

pub(super) fn decimal(tenths_of_micrometres: u64) -> String {
    let value = format!(
        "{}.{:04}",
        tenths_of_micrometres / 10_000,
        tenths_of_micrometres % 10_000
    );
    value.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn tag(dxf: &mut String, group: u16, value: impl Display) {
    write!(dxf, "{group}\r\n{value}\r\n").expect("writing to a string cannot fail");
}

fn tags(dxf: &mut String, pairs: &[(u16, &str)]) {
    for &(group, value) in pairs {
        tag(dxf, group, value);
    }
}

pub(super) fn generate(instruction: &str, kind: &super::native_file::Kind) -> Result<Turn> {
    let started = Instant::now();
    let plate = Plate::parse(instruction)?;
    let width = mm(plate.width);
    let height = mm(plate.height);
    let holes = plate.holes.as_ref().map_or_else(String::new, |holes| {
        format!(
            "四角各有一个直径 {} 毫米的孔，孔中心距两条相邻边均为 {} 毫米。",
            mm(holes.diameter),
            mm(holes.inset),
        )
    });
    let profile = plate.profile_notes();
    Ok(kind.finish(
        instruction,
        ARTIFACT_NAME,
        plate.dxf(),
        format!("已生成宽 {width} 毫米、高 {height} 毫米的板件 DXF。{profile}{holes}"),
        started,
    ))
}

pub(crate) fn save(instruction: &str, directory: &Path) -> Result<PathBuf> {
    let content = Plate::parse(instruction)?.dxf();
    super::native_file::save_file(directory, "cad-plate-", "dxf", content.as_bytes())
}

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    artifact
        .text_file()
        .filter(|_| artifact.name == ARTIFACT_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_drawing_encodes_units_and_checks_hole_clearance() -> Result<()> {
        let plate = Plate::parse(
            "请帮我生成矩形板 DXF：宽 120 毫米，高 80 mm，四角孔直径 5.001 mm，孔中心距边 10 mm。",
        )?;
        let dxf = plate.dxf();
        assert!(dxf.contains("9\r\n$INSUNITS\r\n70\r\n4\r\n"));
        assert!(dxf.contains("90\r\n4\r\n70\r\n1\r\n"));
        assert_eq!(dxf.matches("40\r\n2.5005\r\n").count(), 4);
        assert!(dxf.contains("10\r\n110\r\n20\r\n70\r\n"));
        assert!(!Plate::parse("120×80 mm")?.dxf().contains("0\r\nCIRCLE\r\n"));
        for invalid in [
            "生成矩形板：120×80，四角孔直径 5 mm，孔中心距边 10 mm",
            "生成矩形板：120×80 mm，四角孔直径 5 mm",
            "生成矩形板：120×80 mm，四角孔直径 5 mm，孔中心距边 2.5 mm",
            "生成矩形板：25×80 mm，四角孔直径 5 mm，孔中心距边 10 mm",
        ] {
            assert!(Plate::parse(invalid).is_err(), "{invalid}");
        }
        Ok(())
    }

    #[test]
    fn rounded_plate_and_window_check_actual_edges_and_drill_clearance() -> Result<()> {
        let drawing = Plate::parse(
            "生成矩形板：96.125×60 mm，圆角半径 6 mm，四角孔直径 3.2 mm，孔中心距边 6.1 mm，矩形开窗 18×9 mm，开窗距左边 31.5 mm，开窗距下边 14.75 mm",
        )?.dxf();
        assert!(drawing.contains("90\r\n8\r\n70\r\n1\r\n"));
        assert!(drawing.contains("8\r\nCUTOUTS\r\n100\r\nAcDbPolyline\r\n90\r\n4\r\n"));
        assert_eq!(drawing.matches("42\r\n0.414213").count(), 4);
        assert!(drawing.contains("10\r\n31.5\r\n20\r\n23.75\r\n"));
        for invalid in [
            "40×30 mm，圆角半径 15 mm",
            "40×30 mm，圆角半径 10 mm，四角孔直径 2 mm，孔中心距边 3 mm",
            "40×30 mm，圆角半径 10 mm，矩形开窗 5×4 mm，开窗距左边 2 mm，开窗距下边 4 mm",
            "40×30 mm，四角孔直径 2 mm，孔中心距边 5 mm，矩形开窗 5×4 mm，开窗距左边 6 mm，开窗距下边 4 mm",
            "40×30 mm，矩形开窗 10×4 mm，开窗距左边 30 mm，开窗距下边 4 mm",
            "40×30 mm，矩形开窗 10×4 mm，开窗距左边 4 mm",
        ] {
            assert!(Plate::parse(invalid).is_err(), "{invalid}");
        }
        Ok(())
    }
}
