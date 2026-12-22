use super::{
    cad_plate::{Plate, Point, millimetres, mm},
    native_file,
};
use crate::run::{self, Artifact, Turn};
use anyhow::{Result, ensure};
use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    time::Instant,
};

const NAME: &str = "mocon-board.kicad_pcb";
const EXAMPLE: &str =
    "请输入「生成 PCB 板框：120×80 mm，四角孔直径 5 mm，孔中心距相邻边 10 mm，板厚 1.6 mm」";
const DEFAULT_THICKNESS: u32 = 1600;

struct Board {
    plate: Plate,
    thickness: u32,
}

pub(super) fn command(label: &str) -> bool {
    [
        "生成 PCB 板框",
        "生成PCB板框",
        "绘制 PCB 板框",
        "绘制PCB板框",
        "生成 KiCad 板框",
        "生成KiCad板框",
    ]
    .iter()
    .any(|verb| label.trim().eq_ignore_ascii_case(verb))
}

impl Board {
    fn parse(instruction: &str) -> Result<Self> {
        ensure!(instruction.len() <= run::MAX_PROMPT, "板框请求超过 16 KiB");
        let text = instruction.trim();
        let text = text.strip_prefix('请').unwrap_or(text).trim_start();
        let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
        let fields = text
            .split_once(['：', ':'])
            .filter(|(label, _)| command(label))
            .map_or(text, |(_, fields)| fields);
        let mut dimensions = Vec::new();
        let mut thickness = None;
        for field in fields
            .trim()
            .trim_end_matches(['。', '！', '!'])
            .split(['，', ',', '；', ';'])
        {
            if let Some(value) = field.trim().strip_prefix("板厚") {
                ensure!(thickness.is_none(), "请只填写一次板厚");
                thickness = Some(millimetres(value)?);
            } else {
                dimensions.push(field);
            }
        }
        let plate = Plate::from_fields(&dimensions.join("，"), EXAMPLE)?;
        let thickness = thickness.unwrap_or(DEFAULT_THICKNESS);
        // KiCad stores board coordinates in signed 32-bit nanometres.
        ensure!(
            plate.width.max(plate.height).max(thickness) <= 2_000_000,
            "板宽、板高和板厚至多为 2000 mm"
        );
        Ok(Self { plate, thickness })
    }

    fn kicad_pcb(&self) -> String {
        let mut board = format!(
            r#"(kicad_pcb (version 20221018) (generator mocon)
  (general (thickness {}))
  (paper "A4")
  (layers
    (0 "F.Cu" signal)
    (31 "B.Cu" signal)
    (36 "B.SilkS" user "B.Silkscreen")
    (37 "F.SilkS" user "F.Silkscreen")
    (38 "B.Mask" user)
    (39 "F.Mask" user)
    (44 "Edge.Cuts" user)
    (47 "F.CrtYd" user "F.Courtyard")
    (49 "F.Fab" user)
  )
  (setup (pad_to_mask_clearance 0))
"#,
            mm(self.thickness),
        );
        self.write_outline(&mut board);
        if let Some((diameter, centres)) = self.plate.hole_layout() {
            let drill = mm(diameter);
            for (index, (x, y)) in centres.into_iter().enumerate() {
                writeln!(
                    board,
                    r#"  (footprint "MoconMountingHole" (layer "F.Cu") (at {} {})
    (attr board_only exclude_from_pos_files exclude_from_bom)
    (fp_text reference "H{}" (at 0 0) (layer "F.Fab") hide
      (effects (font (size 1 1) (thickness 0.15))))
    (fp_text value "NPTH Mounting Hole" (at 0 0) (layer "F.Fab") hide
      (effects (font (size 1 1) (thickness 0.15))))
    (pad "1" np_thru_hole circle (at 0 0)
      (size {drill} {drill}) (drill {drill}) (layers "*.Cu" "*.Mask"))
  )"#,
                    mm(x),
                    mm(y),
                    index + 1
                )
                .expect("writing to a string cannot fail");
            }
        }
        board.push_str(")\n");
        board
    }

    fn board_position(&self, (x, y): Point) -> String {
        // The mechanical drawing measures up from the bottom. KiCad coordinates increase down.
        format!("{} {}", mm(x), mm(self.plate.height - y))
    }

    fn write_outline(&self, board: &mut String) {
        const STROKE: &str = "(stroke (width 0.05) (type solid))";
        const EDGE: &str = r#"(layer "Edge.Cuts")"#;
        let rectangle = |board: &mut String, start: &str, end: &str| {
            writeln!(
                board,
                "  (gr_rect (start {start}) (end {end}) {STROKE} (fill none) {EDGE})"
            )
            .expect("writing to a string cannot fail");
        };
        if let Some(corners) = self.plate.corners() {
            let mut previous = corners[3].end;
            for corner in corners {
                let midpoint = |start: u32, centre: u32, end: u32| {
                    let centre = f64::from(centre);
                    centre
                        + (f64::from(start) + f64::from(end) - 2.0 * centre)
                            * std::f64::consts::FRAC_1_SQRT_2
                };
                let x = midpoint(corner.start.0, corner.centre.0, corner.end.0) / 1000.0;
                let y = (f64::from(self.plate.height)
                    - midpoint(corner.start.1, corner.centre.1, corner.end.1))
                    / 1000.0;
                let start = self.board_position(corner.start);
                let end = self.board_position(corner.end);
                writeln!(
                    board,
                    "  (gr_line (start {}) (end {start}) {STROKE} {EDGE})\n  (gr_arc (start {start}) (mid {x:.6} {y:.6}) (end {end}) {STROKE} {EDGE})",
                    self.board_position(previous)
                )
                .expect("writing to a string cannot fail");
                previous = corner.end;
            }
        } else {
            rectangle(
                board,
                "0 0",
                &format!("{} {}", mm(self.plate.width), mm(self.plate.height)),
            );
        }
        if let Some(cutout) = &self.plate.cutout {
            let (left, bottom) = cutout.lower_left;
            let (right, top) = cutout.upper_right;
            rectangle(
                board,
                &self.board_position((left, top)),
                &self.board_position((right, bottom)),
            );
        }
    }
}

pub(super) fn generate(instruction: &str, kind: &native_file::Kind) -> Result<Turn> {
    let started = Instant::now();
    let board = Board::parse(instruction)?;
    let mounting = board
        .plate
        .hole_layout()
        .map_or_else(String::new, |(diameter, _)| {
            format!("四角各有一个直径 {} 毫米的非金属化安装孔。", mm(diameter))
        });
    let profile = board.plate.profile_notes();
    Ok(kind.finish(
        instruction,
        NAME,
        board.kicad_pcb(),
        format!(
            "已生成 {}×{} 毫米、板厚 {} 毫米的双层 KiCad 板框。{profile}{mounting}",
            mm(board.plate.width),
            mm(board.plate.height),
            mm(board.thickness)
        ),
        started,
    ))
}

pub(crate) fn save(instruction: &str, directory: &Path) -> Result<PathBuf> {
    let content = Board::parse(instruction)?.kicad_pcb();
    native_file::save_file(directory, "pcb-board-", "kicad_pcb", content.as_bytes())
}

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    artifact.text_file().filter(|_| artifact.name == NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_uses_edge_cuts_and_unplated_drill_geometry() -> Result<()> {
        let board = Board::parse(
            "请生成 PCB 板框：80.025×50 mm，四角孔直径 3.2 mm，孔中心距边 5 mm，板厚 1.2 mm",
        )?;
        let text = board.kicad_pcb();
        assert!(text.contains("(thickness 1.2)"));
        assert!(text.contains("(end 80.025 50)"));
        assert!(text.contains("(layer \"Edge.Cuts\")"));
        assert_eq!(text.matches("np_thru_hole circle").count(), 4);
        assert_eq!(text.matches("(drill 3.2)").count(), 4);
        assert!(text.contains("(at 75.025 45)"));
        assert!(
            !Board::parse("80×50 mm")?
                .kicad_pcb()
                .contains("(footprint ")
        );
        assert!(
            Board::parse("生成 PCB 板框：13×50 mm，四角孔直径 3.2 mm，孔中心距边 5 mm").is_err()
        );
        assert!(Board::parse("生成 PCB 板框：2100×50 mm").is_err());
        let shaped = Board::parse(
            "生成 kicad 板框：96.125×60 mm，板厚 1.2 mm，四角圆角半径 6 mm，四角孔直径 3.2 mm，孔中心距边 6.1 mm，矩形开窗 18×9 mm，开窗距左边 31.5 mm，开窗距下边 14.75 mm",
        )?.kicad_pcb();
        assert_eq!(shaped.matches("(gr_arc ").count(), 4);
        assert_eq!(shaped.matches("(gr_line ").count(), 4);
        assert_eq!(shaped.matches("(drill 3.2)").count(), 4);
        assert!(shaped.contains("(gr_rect (start 31.5 36.25) (end 49.5 45.25)"));
        Ok(())
    }
}
