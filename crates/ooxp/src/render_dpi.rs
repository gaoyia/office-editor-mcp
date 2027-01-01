//! 库导出可选栅格化 DPI。省略时为 96，与现有出图像素一致。
//! 只影响本次 PNG，不改源包，也不改系统 DPI。
//! 坐标、字体、描边和间距按该 DPI 原生计算，不是先画 96 再拉伸位图。
//!
//! 这是每次出图请求上的参数，不是包级、create/apply 或进程全局开关。
//! PowerPoint 按请求 DPI 一次换算：twip×dpi/1440、EMU×dpi/914400、磅×dpi/72。
//! Word 绘制坐标仍按 twip×dpi/1440；Word PNG 画布宽高另走页图画布取整，不走本文件的 twip 四舍五入。
//! 四舍五入规则与现有 96 dpi 出图一致，使省略或 96 时像素不变。
//! Excel 画布与图表边距同样按请求 DPI 做一次 EMU 四舍五入（`px96_to_px_native` /
//! `emu_to_px_round`），不再对绘图区内边距做 ceil/floor 的 96-first。
//! `excel_row_px` 单独保留 Excel 16 实测行高映射（见该函数注释），不得套到 Word / PowerPoint。

use serde_json::Value;

use crate::error::{Error, ErrorKind, TypeName};

/// 与历史出图合同一致的缺省分辨率。
pub const DEFAULT_DPI: f64 = 96.0;
/// 允许的最小整数 DPI（含）。
pub const MIN_DPI: i64 = 24;
/// 允许的最大整数 DPI（含）。再高也仍受 1..=4096 像素边长与面积上限约束。
pub const MAX_DPI: i64 = 600;
const EMU_PER_INCH: f64 = 914_400.0;
const TWIP_PER_INCH: f64 = 1440.0;

/// 已校验的导出 DPI。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderDpi {
    value: f64,
}

impl Default for RenderDpi {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl RenderDpi {
    pub const DEFAULT: Self = Self { value: DEFAULT_DPI };

    pub const fn get(self) -> f64 {
        self.value
    }

    pub const fn is_default(self) -> bool {
        self.value == DEFAULT_DPI
    }

    /// 从导出请求读取可选 `dpi`。省略视为 96。
    pub fn from_request(obj: &serde_json::Map<String, Value>) -> Result<Self, Error> {
        match obj.get("dpi") {
            None => Ok(Self::DEFAULT),
            Some(value) => parse_dpi(value),
        }
    }

    pub fn scale_px(self, px96: i32) -> i32 {
        if self.is_default() {
            px96
        } else {
            (f64::from(px96) * self.value / DEFAULT_DPI).round() as i32
        }
    }

    /// 把 96 dpi 下的整像素长度按请求 DPI 做一次 EMU 四舍五入（EMU = px×9525）。
    /// 对整数字段与 `scale_px` 数值相同，语义是一次原生换算。
    /// Word/PPT 与 Excel 图表边距应调用本方法；`excel_row_px` 仍走实测行高映射。
    pub fn px96_to_px_native(self, px96: i32) -> i32 {
        self.emu_to_px_round(i64::from(px96) * 9_525) as i32
    }

    pub fn scale_f(self, px96: f64) -> f64 {
        if self.is_default() {
            px96
        } else {
            px96 * self.value / DEFAULT_DPI
        }
    }

    pub fn emu_to_px_round(self, emu: i64) -> i64 {
        (emu as f64 * self.value / EMU_PER_INCH).round() as i64
    }

    pub fn emu_to_px_f(self, emu: f64) -> f64 {
        emu * self.value / EMU_PER_INCH
    }

    pub fn pt_to_px_font(self, pt: f64) -> f64 {
        pt * self.value / 72.0
    }

    /// Word 绘制坐标 / 通用：twip 按请求 DPI 四舍五入成像素。
    /// 96 dpi 时与历史 `(twip + 7) / 15` 一致（15 为奇数，不会落在半数）。
    /// Word PNG 画布宽高不走本函数。
    /// 不得改成 Excel 那种先按 96 量化再放大。
    pub fn twip_to_px_round(self, twip: i64) -> i64 {
        (twip as f64 * self.value / TWIP_PER_INCH).round() as i64
    }

    /// Exact twip→px without rounding. Used for small-glyph Face origins so the
    /// XPS Glyphs Origin fractional phase survives into GDI+ rasterization.
    pub fn twip_to_px_f(self, twip: i64) -> f64 {
        twip as f64 * self.value / TWIP_PER_INCH
    }

    /// Excel 自定义行高：仍按 Excel 16 实测行框映射（先 96 像素格再映射到请求 dpi）。
    /// 96 合同：floor(round(pt*12700)/9525)，例如 14.25->19、15->20、20->26、23->30。
    /// 非 96：scale_px 放大该 96 格。历史窗口 DPI=106 的 CopyPicture 金样多数与此一致
    /// （14.25->21、15->22、20.05->29；dash 14.25/15/16/15 总高 89=88+1）。
    /// 直接 floor/round(emu*dpi/914400) 对不上上述 106 集合（14.25 floor=20；23 round=34）。
    /// 尚未锁到非 96-first 的原生通式：缺系统 106 下可复现的多样本行带；
    /// hist-off-rows-106.png 高 235 与官方 96 disc 行带相同，不能当 106 行高证据。
    /// 不得套到 Word / PowerPoint。
    pub fn excel_row_px(self, pt: f64) -> i32 {
        let emu = (pt * 12_700.0).round();
        let px96 = (emu / (EMU_PER_INCH / DEFAULT_DPI)).floor() as i32;
        self.scale_px(px96)
    }

    /// 迷你图宿主行高：与 `layout::row_height_px` 相同的四舍五入。
    pub fn layout_emu_to_px(self, emu: i64) -> u32 {
        let px = (emu as f64 * self.value / EMU_PER_INCH).round();
        if !px.is_finite() || px < 1.0 {
            0
        } else if px > f64::from(u32::MAX) {
            u32::MAX
        } else {
            px as u32
        }
    }
}

fn parse_dpi(value: &Value) -> Result<RenderDpi, Error> {
    let Some(number) = value.as_f64() else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "dpi".into(),
                expected: TypeName::Integer,
            },
            "dpi",
        ));
    };
    if !number.is_finite() || (number - number.round()).abs() > 0.0 {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "dpi".into(),
                expected: TypeName::Integer,
            },
            "dpi",
        ));
    }
    let dpi = number as i64;
    if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
        return Err(Error::with_path(
            ErrorKind::OutOfRange {
                field: "dpi".into(),
                min: MIN_DPI,
                max: MAX_DPI,
            },
            "dpi",
        ));
    }
    Ok(RenderDpi { value: dpi as f64 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Map};

    fn from_json(value: Value) -> Result<RenderDpi, Error> {
        let mut obj = Map::new();
        obj.insert("dpi".into(), value);
        RenderDpi::from_request(&obj)
    }

    #[test]
    fn omitted_is_96() {
        assert_eq!(
            RenderDpi::from_request(&Map::new()).unwrap(),
            RenderDpi::DEFAULT
        );
        assert_eq!(RenderDpi::DEFAULT.get(), 96.0);
        assert_eq!(RenderDpi::DEFAULT.scale_px(64), 64);
        assert_eq!(RenderDpi::DEFAULT.emu_to_px_round(5_486_400), 576);
        assert_eq!(RenderDpi::DEFAULT.excel_row_px(15.0), 20);
        assert_eq!(RenderDpi::DEFAULT.excel_row_px(14.25), 19);
        // A4 宽 11906 twip、高 16838 twip：96 dpi 为 794×1123。
        assert_eq!(RenderDpi::DEFAULT.twip_to_px_round(11906), 794);
        assert_eq!(RenderDpi::DEFAULT.twip_to_px_round(16838), 1123);
        for twip in 0..4000i64 {
            let hist = ((twip as u64 + 7) / 15) as i64;
            assert_eq!(
                RenderDpi::DEFAULT.twip_to_px_round(twip),
                hist,
                "twip={twip}"
            );
        }
    }

    #[test]
    fn integer_106_scales_emu_and_px() {
        let dpi = from_json(json!(106)).unwrap();
        assert_eq!(dpi.get(), 106.0);
        assert_eq!(dpi.emu_to_px_round(5_486_400), 636);
        assert_eq!(dpi.emu_to_px_round(3_200_400), 371);
        assert_eq!(dpi.scale_px(64), 71);
        // 整像素常量的原生 EMU 换算与 scale_px 数值相同，但 14/34 与 Excel
        // Chart.Export 的 ceil/floor 边距（16/37）不同。
        assert_eq!(dpi.px96_to_px_native(64), 71);
        assert_eq!(dpi.px96_to_px_native(14), 15);
        assert_eq!(dpi.px96_to_px_native(34), 38);
        assert_eq!(dpi.px96_to_px_native(2), 2);
        assert_eq!(RenderDpi::DEFAULT.px96_to_px_native(14), 14);
        assert_eq!(dpi.excel_row_px(15.0), 22);
        // Historical window-DPI 106 CopyPicture set: 14.25->21, 20->29, 23->33.
        assert_eq!(dpi.excel_row_px(14.25), 21);
        assert_eq!(dpi.excel_row_px(20.0), 29);
        assert_eq!(dpi.excel_row_px(23.0), 33);
        // Word 页宽按请求 DPI 原生换算，不是先得到 794 再放大。
        assert_eq!(dpi.twip_to_px_round(11906), 876);
        assert_eq!(dpi.twip_to_px_round(16838), 1239);
        assert_ne!(dpi.twip_to_px_round(11906), i64::from(dpi.scale_px(794)));
        assert_eq!(from_json(json!(96.0)).unwrap(), RenderDpi::DEFAULT);
    }

    #[test]
    fn illegal_values_are_rejected() {
        for value in [
            json!(0),
            json!(-1),
            json!(23),
            json!(601),
            json!(24.5),
            json!("96"),
            json!(true),
            json!(null),
            json!([]),
            json!({}),
        ] {
            assert!(from_json(value.clone()).is_err(), "{value}");
        }
        assert_eq!(from_json(json!(24)).unwrap().get(), 24.0);
        assert_eq!(from_json(json!(600)).unwrap().get(), 600.0);
    }
}
