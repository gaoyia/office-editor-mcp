//! DrawingML `a:pattFill` 8x8 presets for `exportSlideImage`.
//!
//! The bitmaps follow the close-enough named-geometry cells already used for
//! chart pattern fills (an 8x8 tile in 96-dpi pixel space, scaled by the
//! requested DPI with pixel-center sampling). This is native DPI conversion,
//! not Excel 96-first column quantization. Residuals stay on the review page
//! and must not be auto-marked pass. `diagCross` is the one ST_PresetPatternVal
//! name the chart table did not list; it uses both diagonal families.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PatternPreset {
    LtHorz,
    Horz,
    DkHorz,
    NarHorz,
    DashHorz,
    LtVert,
    Vert,
    DkVert,
    NarVert,
    DashVert,
    Pct(u8),
    Cross,
    DiagCross,
    DnDiag,
    UpDiag,
    LtDnDiag,
    LtUpDiag,
    DkDnDiag,
    DkUpDiag,
    DashDnDiag,
    DashUpDiag,
    WdDnDiag,
    WdUpDiag,
    SmCheck,
    LgCheck,
    SmGrid,
    LgGrid,
    DotGrid,
    SmConfetti,
    LgConfetti,
    HorzBrick,
    DiagBrick,
    SolidDmnd,
    OpenDmnd,
    DotDmnd,
    Plaid,
    Sphere,
    Weave,
    Divot,
    Shingle,
    Wave,
    Trellis,
    ZigZag,
}

impl PatternPreset {
    pub(super) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "ltHorz" => Self::LtHorz,
            "horz" => Self::Horz,
            "dkHorz" => Self::DkHorz,
            "narHorz" => Self::NarHorz,
            "dashHorz" => Self::DashHorz,
            "ltVert" => Self::LtVert,
            "vert" => Self::Vert,
            "dkVert" => Self::DkVert,
            "narVert" => Self::NarVert,
            "dashVert" => Self::DashVert,
            "pct5" => Self::Pct(5),
            "pct10" => Self::Pct(10),
            "pct20" => Self::Pct(20),
            "pct25" => Self::Pct(25),
            "pct30" => Self::Pct(30),
            "pct40" => Self::Pct(40),
            "pct50" => Self::Pct(50),
            "pct60" => Self::Pct(60),
            "pct70" => Self::Pct(70),
            "pct75" => Self::Pct(75),
            "pct80" => Self::Pct(80),
            "pct90" => Self::Pct(90),
            "cross" => Self::Cross,
            "diagCross" => Self::DiagCross,
            "dnDiag" => Self::DnDiag,
            "upDiag" => Self::UpDiag,
            "ltDnDiag" => Self::LtDnDiag,
            "ltUpDiag" => Self::LtUpDiag,
            "dkDnDiag" => Self::DkDnDiag,
            "dkUpDiag" => Self::DkUpDiag,
            "dashDnDiag" => Self::DashDnDiag,
            "dashUpDiag" => Self::DashUpDiag,
            "wdDnDiag" => Self::WdDnDiag,
            "wdUpDiag" => Self::WdUpDiag,
            "smCheck" => Self::SmCheck,
            "lgCheck" => Self::LgCheck,
            "smGrid" => Self::SmGrid,
            "lgGrid" => Self::LgGrid,
            "dotGrid" => Self::DotGrid,
            "smConfetti" => Self::SmConfetti,
            "lgConfetti" => Self::LgConfetti,
            "horzBrick" => Self::HorzBrick,
            "diagBrick" => Self::DiagBrick,
            "solidDmnd" => Self::SolidDmnd,
            "openDmnd" => Self::OpenDmnd,
            "dotDmnd" => Self::DotDmnd,
            "plaid" => Self::Plaid,
            "sphere" => Self::Sphere,
            "weave" => Self::Weave,
            "divot" => Self::Divot,
            "shingle" => Self::Shingle,
            "wave" => Self::Wave,
            "trellis" => Self::Trellis,
            "zigZag" => Self::ZigZag,
            _ => return None,
        })
    }

    /// DrawingML 预设对应的公开 GDI＋ HatchStyle 编号。
    #[cfg(windows)]
    pub(super) fn hatch_style(self) -> Option<i32> {
        Some(match self {
            Self::Horz => 0,
            Self::Vert => 1,
            Self::DnDiag => 2,
            Self::UpDiag => 3,
            Self::Cross | Self::LgGrid => 4,
            Self::DiagCross => 5,
            Self::Pct(p) => {
                6 + [5, 10, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90]
                    .iter()
                    .position(|&n| n == p)? as i32
            }
            Self::LtDnDiag => 18,
            Self::LtUpDiag => 19,
            Self::DkDnDiag => 20,
            Self::DkUpDiag => 21,
            Self::WdDnDiag => 22,
            Self::WdUpDiag => 23,
            Self::LtVert => 24,
            Self::LtHorz => 25,
            Self::NarVert => 26,
            Self::NarHorz => 27,
            Self::DkVert => 28,
            Self::DkHorz => 29,
            Self::DashDnDiag => 30,
            Self::DashUpDiag => 31,
            Self::DashHorz => 32,
            Self::DashVert => 33,
            Self::SmConfetti => 34,
            Self::LgConfetti => 35,
            Self::ZigZag => 36,
            Self::Wave => 37,
            Self::DiagBrick => 38,
            Self::HorzBrick => 39,
            Self::Weave => 40,
            Self::Plaid => 41,
            Self::Divot => 42,
            Self::DotGrid => 43,
            Self::DotDmnd => 44,
            Self::Shingle => 45,
            Self::Trellis => 46,
            Self::Sphere => 47,
            Self::SmGrid => 48,
            Self::SmCheck => 49,
            Self::LgCheck => 50,
            Self::OpenDmnd => 51,
            Self::SolidDmnd => 52,
        })
    }

    fn bits(self) -> [u8; 8] {
        match self {
            Self::LtHorz => from_pred(|_x, y| y == 0 || y == 4),
            Self::Horz => from_pred(|_x, y| y % 4 < 2),
            Self::DkHorz => from_pred(|_x, y| y % 4 < 3),
            Self::NarHorz => from_pred(|_x, y| y % 2 == 0),
            Self::DashHorz => from_pred(|x, y| (y == 0 || y == 4) && (x % 8) < 4),
            Self::LtVert => from_pred(|x, _y| x == 0 || x == 4),
            Self::Vert => from_pred(|x, _y| x % 4 < 2),
            Self::DkVert => from_pred(|x, _y| x % 4 < 3),
            Self::NarVert => from_pred(|x, _y| x % 2 == 0),
            Self::DashVert => from_pred(|x, y| (x == 0 || x == 4) && (y % 8) < 4),
            Self::Pct(n) => bayer_pct(n),
            Self::Cross => from_pred(|x, y| y % 4 < 2 || x % 4 < 2),
            Self::DiagCross => from_pred(|x, y| (x + y) % 4 == 0 || (x - y).rem_euclid(4) == 0),
            Self::LtDnDiag => from_pred(|x, y| (x + y) % 8 == 0),
            Self::DnDiag => from_pred(|x, y| (x + y) % 4 == 0),
            Self::DkDnDiag => from_pred(|x, y| (x + y) % 4 <= 1),
            Self::WdDnDiag => from_pred(|x, y| (x + y) % 8 <= 2),
            Self::LtUpDiag => from_pred(|x, y| (x - y).rem_euclid(8) == 0),
            Self::UpDiag => from_pred(|x, y| (x - y).rem_euclid(4) == 0),
            Self::DkUpDiag => from_pred(|x, y| (x - y).rem_euclid(4) <= 1),
            Self::WdUpDiag => from_pred(|x, y| (x - y).rem_euclid(8) <= 2),
            Self::DashDnDiag => from_pred(|x, y| (x + y) % 8 == 0 && (x % 8) < 4),
            Self::DashUpDiag => from_pred(|x, y| (x - y).rem_euclid(8) == 0 && (x % 8) < 4),
            Self::SmCheck => from_pred(|x, y| ((x / 2) + (y / 2)) % 2 == 0),
            Self::LgCheck => from_pred(|x, y| ((x / 4) + (y / 4)) % 2 == 0),
            Self::SmGrid => from_pred(|x, y| x % 4 == 0 || y % 4 == 0),
            Self::LgGrid => from_pred(|x, y| x == 0 || y == 0),
            Self::DotGrid => {
                from_pred(|x, y| (x % 4 == 0 && y % 4 == 0) || (x % 4 == 2 && y % 4 == 2))
            }
            Self::SmConfetti => bayer_pct(20),
            Self::LgConfetti => {
                from_pred(|x, y| ((x * 3 + y * 5) % 8) == 0 || ((x * 5 + y * 3) % 8) == 3)
            }
            Self::HorzBrick => from_pred(|x, y| {
                if y % 4 == 0 {
                    true
                } else if y % 8 < 4 {
                    x % 8 == 0
                } else {
                    x % 8 == 4
                }
            }),
            Self::DiagBrick => from_pred(|x, y| (x + y) % 4 == 0 || (x + y) % 8 == 3),
            Self::SolidDmnd => from_pred(|x, y| {
                let t = (x - 4).abs() + (y - 4).abs();
                t <= 4
            }),
            Self::OpenDmnd => from_pred(|x, y| {
                let t = (x - 3).abs() + (y - 3).abs();
                t == 3 || t == 4
            }),
            Self::DotDmnd => from_pred(|x, y| (x + y) % 4 == 0 && (x % 2 == 0)),
            Self::Plaid => from_pred(|x, y| y % 4 < 2 || x % 4 < 2 || ((x / 2) + (y / 2)) % 2 == 0),
            Self::Sphere => from_pred(|x, y| {
                let dx = x - 3;
                let dy = y - 3;
                dx * dx + dy * dy <= 10
            }),
            Self::Weave => from_pred(|x, y| {
                let a = (x + y) % 8 == 0 || (x - y).rem_euclid(8) == 0;
                let b = (x % 4 == 0 && y % 2 == 0) || (y % 4 == 0 && x % 2 == 0);
                a || b
            }),
            Self::Divot => from_pred(|x, y| (x + 2 * y) % 8 == 0 || (2 * x + y) % 8 == 4),
            Self::Shingle => from_pred(|x, y| y % 4 == 0 || (x + y / 4) % 8 == 0),
            Self::Wave => from_pred(|x, y| {
                let w = match x % 8 {
                    0 | 4 => 0,
                    1 | 3 => 1,
                    2 => 2,
                    5 | 7 => -1,
                    _ => -2,
                };
                (y - w).rem_euclid(8) == 0
            }),
            Self::Trellis => from_pred(|x, y| (x + y) % 2 == 0 || (x % 2 == 0 && y % 2 == 0)),
            Self::ZigZag => from_pred(|x, y| {
                let row = y % 4;
                if row == 0 {
                    true
                } else if row == 1 {
                    x % 8 == 7 || x % 8 == 0
                } else if row == 2 {
                    true
                } else {
                    x % 8 == 3 || x % 8 == 4
                }
            }),
        }
    }

    pub(super) fn is_foreground(self, x: i32, y: i32, dpi: f64) -> bool {
        let scale = (dpi / 96.0).max(1e-9);
        let col = ((x as f64 + 0.5) / scale).floor() as i32;
        let row = ((y as f64 + 0.5) / scale).floor() as i32;
        let bits = self.bits();
        let cell_x = col.rem_euclid(8) as usize;
        let cell_y = row.rem_euclid(8) as usize;
        (bits[cell_y] & (0x80 >> cell_x)) != 0
    }
}

fn from_pred(pred: impl Fn(i32, i32) -> bool) -> [u8; 8] {
    let mut bits = [0u8; 8];
    for y in 0..8 {
        for x in 0..8 {
            if pred(x, y) {
                bits[y as usize] |= 0x80 >> x;
            }
        }
    }
    bits
}

fn bayer_pct(pct: u8) -> [u8; 8] {
    const BAYER: [[u8; 8]; 8] = [
        [0, 32, 8, 40, 2, 34, 10, 42],
        [48, 16, 56, 24, 50, 18, 58, 26],
        [12, 44, 4, 36, 14, 46, 6, 38],
        [60, 28, 52, 20, 62, 30, 54, 22],
        [3, 35, 11, 43, 1, 33, 9, 41],
        [51, 19, 59, 27, 49, 17, 57, 25],
        [15, 47, 7, 39, 13, 45, 5, 37],
        [63, 31, 55, 23, 61, 29, 53, 21],
    ];
    let threshold = ((pct as u16 * 64 + 50) / 100).min(64) as u8;
    from_pred(|x, y| BAYER[y as usize][x as usize] < threshold)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PatternFill {
    pub(super) prst: PatternPreset,
    pub(super) fg: [u8; 3],
    pub(super) bg: [u8; 3],
    pub(super) fg_a: u8,
    pub(super) bg_a: u8,
}

impl PatternFill {
    pub(super) fn color_alpha_at(&self, x: i32, y: i32, dpi: f64) -> ([u8; 3], u8) {
        if self.prst.is_foreground(x, y, dpi) {
            (self.fg, self.fg_a)
        } else {
            (self.bg, self.bg_a)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PatternPreset;

    #[test]
    fn lt_horz_marks_rows_zero_and_four_at_96_dpi() {
        let prst = PatternPreset::LtHorz;
        for x in 0..16 {
            assert!(prst.is_foreground(x, 0, 96.0), "row 0 x={x}");
            assert!(!prst.is_foreground(x, 1, 96.0), "row 1 x={x}");
            assert!(!prst.is_foreground(x, 2, 96.0), "row 2 x={x}");
            assert!(!prst.is_foreground(x, 3, 96.0), "row 3 x={x}");
            assert!(prst.is_foreground(x, 4, 96.0), "row 4 x={x}");
            assert!(prst.is_foreground(x, 8, 96.0), "row 8 repeats row 0");
        }
    }

    #[test]
    fn every_st_preset_pattern_val_parses() {
        for name in [
            "pct5",
            "pct10",
            "pct20",
            "pct25",
            "pct30",
            "pct40",
            "pct50",
            "pct60",
            "pct70",
            "pct75",
            "pct80",
            "pct90",
            "horz",
            "vert",
            "ltHorz",
            "ltVert",
            "dkHorz",
            "dkVert",
            "narHorz",
            "narVert",
            "dashHorz",
            "dashVert",
            "cross",
            "dnDiag",
            "upDiag",
            "ltDnDiag",
            "ltUpDiag",
            "dkDnDiag",
            "dkUpDiag",
            "wdDnDiag",
            "wdUpDiag",
            "dashDnDiag",
            "dashUpDiag",
            "diagCross",
            "smCheck",
            "lgCheck",
            "smGrid",
            "lgGrid",
            "dotGrid",
            "smConfetti",
            "lgConfetti",
            "horzBrick",
            "diagBrick",
            "solidDmnd",
            "openDmnd",
            "dotDmnd",
            "plaid",
            "sphere",
            "weave",
            "divot",
            "shingle",
            "wave",
            "trellis",
            "zigZag",
        ] {
            assert!(PatternPreset::parse(name).is_some(), "{name}");
        }
        assert!(PatternPreset::parse("not-a-pattern").is_none());
    }
}
