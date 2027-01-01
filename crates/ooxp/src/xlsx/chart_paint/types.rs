use super::axis;
use super::gradient;
use super::legend;
use super::stroke;

pub(super) const MAX_PX: u32 = 4096;

/// 图里没写字号时，标题、轴、类目、图例都是 10 磅。标题另用粗体。
/// 主分类轴和主数值轴若写出可解析的 defRPr sz，刻度标签改用该磅值。
/// 标题、图例、数据标签，以及没有这条 sz 的轴，仍用 10 磅。
pub(super) const LABEL_PT: f64 = 10.0;

pub(super) const INK: [u8; 3] = [0, 0, 0];

pub(super) const BORDER: [u8; 3] = [0x89, 0x89, 0x89];

/// 下列边距、刻度臂长和图例间距是 96 dpi 下的像素。出图时经 `RenderDpi::scale_px`，
/// 96 dpi 保持原值。圆角 `CORNER_R` 仍固定，圆角框另案处理。
/// 绘图区顶/底边距不用各自四舍五入：106 dpi 下 14→15.458、34→37.542，
/// 四舍五入得到 15+38，官方 Chart.Export 的网格顶/底却是 16 与 37（总边距同为 53）。
/// 起点边距向上取整、对边向下取整，96/144 等整倍数不变。
pub(super) const INSET_TOP: i32 = 14;

pub(super) const INSET_RIGHT: i32 = 60;

pub(super) const INSET_BOTTOM: i32 = 34;

pub(super) const TICK_OUT: i32 = 3;

/// 刻度字前进宽度的左缘。加上字宽和 `TICK_GAP` 就是轴线。
/// 缩放 100 的金样：字宽 7 → 27，字宽 17 → 37，字宽 28 → 48。
pub(super) const LABEL_EDGE: i32 = 9;

pub(super) const TICK_GAP: i32 = 11;

/// 色块、色块到字、绘图区到色块、字到右缘。短标签用不满 `INSET_RIGHT`。
pub(super) const LEGEND_SWATCH: i32 = 8;

pub(super) const LEGEND_GAP: i32 = 6;

/// Retired: non-96 filled-key gap now uses `px96_to_px_native(LEGEND_GAP)`.
/// Kept only so old review notes that mention the t200u value 2 still compile if
/// referenced from historical comments; prefer the native helper.
#[allow(dead_code)]
pub(super) const LEGEND_GAP_SCALED_DPI: i32 = 2;

pub(super) const LEGEND_PLOT_GAP: i32 = 22;

pub(super) const LEGEND_PAD: i32 = 4;

/// 有标题时，图例在这 30 像素标题带之下垂直居中。无标题的图不加这截。
pub(super) const LEGEND_TITLE_BAND: i32 = 30;

/// 标题墨迹比布局顶低 7 像素。Excel 的绘图区仍从布局顶往下排。
/// PowerPoint 幻灯片把这 7 像素算进绘图区，网格才和导出的页对齐。
pub(super) const TITLE_DROP: f64 = 7.0;

/// Excel 16.0 图表外框圆角。576、384、647 三档都是 14 像素。
pub(super) const CORNER_R: i32 = 14;

pub(super) const CAT_MAJOR: i32 = 4;

pub(super) const CAT_MAJOR_IN: i32 = 3;

pub(super) const CAT_MINOR: i32 = 3;

pub(super) const CAT_MINOR_IN: i32 = 2;

/// 数值轴一个主刻度分成 5 段，中间 4 道次刻度。实心部分向两侧各 2 像素。
#[cfg(test)]
pub(super) const VAL_MINOR_PARTS: i32 = 5;

pub(super) const VAL_MINOR_ARM: i32 = 2;

/// 包里没有 theme 时，Excel 16.0 用当前 Office 主题给自动系列上色。这套是 2023 的 accent。
pub(super) const FALLBACK_ACCENTS: [[u8; 3]; 6] = [
    [0x15, 0x60, 0x82],
    [0xE9, 0x71, 0x32],
    [0x19, 0x6B, 0x24],
    [0x0F, 0x9E, 0xD5],
    [0xA0, 0x2B, 0x93],
    [0x4E, 0xA7, 0x2E],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LegendPos {
    Right,
    Left,
    Top,
    Bottom,
    TopRight,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlotKind {
    ClusteredColumn,
    ClusteredBar,
    StandardLine,
    StandardArea,
    Pie,
    Scatter { connect: bool },
}

/// Official Excel 16 grouping for barChart clustered / stacked / percentStacked,
/// and for lineChart / areaChart stacked / percentStacked (F23). `Clustered` also
/// means a standard (non-stacked) line or area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stacking {
    Clustered,
    Stacked,
    PercentStacked,
}

/// Excel default auto-marker cycle when `c:marker` is omitted or `symbol=auto`.
/// Locked from Excel 16.0 Chart.Export of a dedicated 10-series Temp workbook
/// (omitted `c:marker`) plus Series.MarkerSize=9: S1 diamond … S9 dash, S10 wraps
/// to diamond. Official 2-series line golds show the same S1 diamond / S2 square.
pub(super) const DEFAULT_MARKER_CYCLE: [MarkerSymbol; 9] = [
    MarkerSymbol::Diamond,
    MarkerSymbol::Square,
    MarkerSymbol::Triangle,
    MarkerSymbol::X,
    MarkerSymbol::Star,
    MarkerSymbol::Circle,
    MarkerSymbol::Plus,
    MarkerSymbol::Dot,
    MarkerSymbol::Dash,
];

/// Point size used when the series has no `c:marker` element. Unique lock:
/// Excel COM MarkerSize=9 and 13x13 px boxes at 106 dpi (9 * 106 / 72 = 13.25).
pub(super) const OMITTED_MARKER_SIZE_PT: f64 = 9.0;

/// OOXML default for `c:size` when a marker element is present but the size is omitted.
pub(super) const EXPLICIT_MARKER_DEFAULT_SIZE_PT: f64 = 5.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MarkerSymbol {
    Diamond,
    Square,
    Triangle,
    X,
    Star,
    Circle,
    Plus,
    Dot,
    Dash,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MarkerKind {
    None,
    Shaped { symbol: MarkerSymbol, size: f64 },
}

pub(super) struct LineSeriesStyle {
    pub(super) dash: Option<std::sync::Arc<stroke::DashPattern>>,
    pub(super) cap: stroke::Cap,
    pub(super) join: stroke::Join,
    pub(super) color: Option<[u8; 3]>,
    pub(super) visible: bool,
    pub(super) width: f64,
    pub(super) marker: MarkerKind,
    pub(super) marker_color: Option<[u8; 3]>,
    /// Slide-only official-like marker `a:noFill` (hollow stroke). Excel
    /// leftover still rejects marker noFill and skips the chart.
    pub(super) marker_hollow: bool,
    /// Official-like marker outline from `a:ln` (solid srgb, width in px).
    pub(super) marker_line: Option<MarkerLine>,
    /// Official-like series `c:smooth=1` (scatter, or a standard lineChart
    /// series; scatterStyle smooth / smoothMarker when the flag is omitted).
    /// Close-enough interpolating cubic; not a unique official-matrix lock.
    pub(super) smooth: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ValueLabel {
    OutsideEnd,
    /// 幻灯片普通饼图 `dLblPos=outEnd`。标签画在扇区外侧。Excel 仍走扇区中部。
    PieOutEnd,
    InsideEnd,
    /// Slide-only official-like dLblPos=inBase. Close-enough placement
    /// near the value-axis origin inside the mark. Excel leftover still
    /// rejects this position.
    InsideBase,
    Right,
    /// Slide-only official-like line or scatter dLblPos=l. Close-enough
    /// placement to the left of the marker. Excel leftover still rejects
    /// this position.
    Left,
    /// Slide-only official-like line dLblPos=b. Close-enough placement
    /// below the marker. Excel leftover still rejects this position.
    Bottom,
    /// Slide-only official-like line dLblPos=t. Close-enough placement
    /// above the marker. Excel leftover still rejects this position.
    Top,
    /// Area/pie showVal with omitted or ctr-like position. On a slide,
    /// column/bar dLblPos=ctr is the mid-mark and line dLblPos=ctr is
    /// on the point. Close-enough composition; not a unique official-matrix
    /// lock. Excel leftover still rejects column/bar/line ctr.
    Center,
}

/// Slide-only close-enough dLbl numFmt. Official PowerPoint 16 paints
/// formatCode=0.00 as two fixed decimal places and formatCode=0.0 as one,
/// including trailing zeros. Other formatCodes stay unsupported. Excel
/// leftover still rejects a non-General format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LabelNumFormat {
    General,
    FixedOne,
    FixedTwo,
    FixedThree,
}

/// Slide-only label content flags. Excel leftover paths keep showCatName
/// and showPercent rejected. Position is still `ValueLabel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ValueLabelSpec {
    pub(super) position: ValueLabel,
    pub(super) show_val: bool,
    pub(super) show_cat: bool,
    pub(super) show_percent: bool,
    pub(super) show_ser: bool,
    pub(super) show_legend_key: bool,
    pub(super) show_bubble_size: bool,
    pub(super) num_format: LabelNumFormat,
}

pub(super) struct Series {
    pub(super) name: String,
    pub(super) values: Vec<Option<f64>>,
    pub(super) color: Option<[u8; 3]>,
    pub(super) slot: usize,
    pub(super) line_visible: bool,
    pub(super) line_width: f64,
    pub(super) line_cap: stroke::Cap,
    pub(super) line_join: stroke::Join,
    pub(super) line_dash: Option<std::sync::Arc<stroke::DashPattern>>,
    pub(super) marker: MarkerKind,
    pub(super) marker_color: Option<[u8; 3]>,
    /// Slide-only official-like marker `a:noFill`. Excel leftover unchanged.
    pub(super) marker_hollow: bool,
    pub(super) marker_line: Option<MarkerLine>,
    /// Area stroke color when a solid outline is present. Lines keep this unset.
    pub(super) line_color: Option<[u8; 3]>,
    pub(super) x_values: Vec<Option<f64>>,
    /// c:barSer defaults to inversion; dPt can override individual values.
    pub(super) invert_if_negative: bool,
    pub(super) point_inversion: Vec<Option<bool>>,
    pub(super) negative_outline: Option<LineSeriesStyle>,
    pub(super) value_label: Option<ValueLabel>,
    pub(super) label_show_val: bool,
    pub(super) label_show_cat: bool,
    pub(super) label_show_percent: bool,
    pub(super) label_show_ser: bool,
    pub(super) label_show_legend_key: bool,
    /// Official PowerPoint typo: with showVal, showBubbleSize appends
    /// " {size}" (a single space). showBubbleSize alone is a no-op.
    pub(super) label_show_bubble_size: bool,
    /// Slide-only dLbl numFmt. Official PowerPoint 16 formatCode=0.00
    /// uses two fixed decimals. Excel leftover still rejects it.
    pub(super) label_num_format: LabelNumFormat,
    pub(super) deleted_label_points: Vec<usize>,
    /// Slide-only per-point show (wrapper or series c:dLbl showVal=1)
    /// when the series default is hidden. Empty means every non-deleted
    /// point uses the series flags. Excel leftover still rejects that
    /// combination.
    pub(super) shown_label_points: Vec<usize>,
    /// Distinguish explicit errors from omitted points for dispBlanksAs.
    pub(super) error_points: Vec<bool>,
    pub(super) unavailable_points: Vec<bool>,
    pub(super) span_blanks: bool,
    /// Official F21 secondary valAx: this series is in the second wrapper
    /// and is mapped with the secondary scale.
    pub(super) on_secondary: bool,
    /// Excel 主轴簇状柱加次轴折线时，图例按柱组、折线组内的成功解析序号。
    /// 其他图表为 None，图例索引仍是系列向量下标。
    pub(super) legend_source_order: Option<usize>,
    /// Wrapper kind for this series. Same as the chart kind except the official
    /// F21-8 column+line secondary combo, which paints each wrapper with its
    /// own existing path. Not a general F26 combo lock.
    pub(super) plot_kind: PlotKind,
    /// Bubble sizes (c:bubbleSize). Empty for other kinds.
    pub(super) bubble_sizes: Vec<Option<f64>>,
    /// Official-like series smoothing. Close-enough interpolating cubic,
    /// not a unique official-matrix or blank/endpoint lock.
    pub(super) smooth: bool,
    /// Official-like line/scatter dPt marker overrides, indexed by point.
    /// Missing slots keep the series marker. Not a unique default-color lock.
    pub(super) point_markers: Vec<Option<PointMarker>>,
    /// Official-like trendlines. A slide may have more than one. Close-enough
    /// least-squares stroke; not a unique official fit/style lock. Excel
    /// leftover still allows at most one, and still rejects c:name.
    pub(super) trendline: Vec<SeriesTrendline>,
    /// Official-like error bars. A slide may have one y-direction and one
    /// x-direction entry. Close-enough stems and caps; not a unique official
    /// cap/style table. Excel leftover still allows at most one y/fixedVal.
    pub(super) err_bars: Vec<SeriesErrBars>,
    /// Straight OOXML area fill alpha. 255 for opaque / non-area series.
    pub(super) fill_alpha: u8,
    /// Official-like area `a:noFill`, and slide-only official-like
    /// column/bar `a:noFill`. Excel leftover thresholds are unchanged.
    pub(super) area_no_fill: bool,
    /// Official-like area `a:pattFill`, and slide-only official-like
    /// column/bar `a:pattFill`. None otherwise.
    pub(super) area_pattern: Option<super::pattern::PatternFill>,
    /// Slide-only official-like area or column/bar series `a:gradFill`.
    /// Excel leftover F33 still rejects a series gradient.
    pub(super) area_linear: Option<LinearFrameGrad>,
    /// Slide-only official-like column/bar dPt fill (solid, linear, pattern, or
    /// noFill) sampled in that point's rectangle. Empty when the series has no
    /// such override. Excel leftover still ignores these fills.
    pub(super) point_bar_fill: Vec<Option<SlideColBarFill>>,
    /// Slide-only official-like column/bar series `a:ln` (opaque srgb solid,
    /// explicit width). Excel leftover does not paint this outline.
    pub(super) bar_outline: Option<FrameLine>,
    /// Per-point official-like column/bar `a:ln`. Empty when none.
    pub(super) point_bar_outline: Vec<Option<FrameLine>>,
}

/// Slide-only official-like column/bar fill, used for a series or a dPt.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SlideColBarFill {
    NoFill,
    Solid([u8; 3]),
    Pattern(super::pattern::PatternFill),
    Linear(LinearFrameGrad),
}

/// Slide-only official-like marker outline. Width is already in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MarkerLine {
    pub(super) color: [u8; 3],
    pub(super) width: f64,
}

/// Slide-only official-like explicit chartSpace or plotArea fill: opaque srgb
/// solid, official-like pattern, or official-like linear gradient. Color
/// transforms, sysClr, scheme, blip, path shade, and noFill are not invented.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SlideFrameFill {
    Solid([u8; 3]),
    Linear(LinearFrameGrad),
    Pattern(super::pattern::PatternFill),
}

/// Per-point marker from an official-like line/scatter dPt.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct PointMarker {
    pub(super) marker: MarkerKind,
    pub(super) color: Option<[u8; 3]>,
    pub(super) hollow: bool,
    pub(super) line: Option<MarkerLine>,
}

/// Official-like trendline kinds currently accepted for a slide export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TrendlineKind {
    Linear,
    Log,
    Exp,
    Power,
    Poly,
    MovingAvg,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SeriesTrendline {
    pub(super) kind: TrendlineKind,
    /// Polynomial order (2..=6). Unused for other kinds.
    pub(super) order: u32,
    /// Moving-average period (>=2). Unused for other kinds.
    pub(super) period: u32,
    pub(super) disp_eq: bool,
    pub(super) disp_r2: bool,
    /// Slide-only official-like c:forward / c:backward, in the same
    /// category or x units as the fit. Excel leftover still rejects these
    /// children. Unused for moving-average.
    pub(super) forward: f64,
    pub(super) backward: f64,
    /// Slide-only official-like c:intercept. None means the intercept is
    /// fitted. Excel leftover still rejects this child.
    pub(super) intercept: Option<f64>,
    /// Slide-only package-resident c:name. When present, a close-enough
    /// legend entry may use this text. Locale legend captions such as
    /// Linear (series) are not invented. Excel leftover still rejects this
    /// child.
    pub(super) name: Option<String>,
    /// Slide-only official-like trendline c:spPr solid line color. Excel
    /// leftover still rejects a styled trendline.
    pub(super) line_color: Option<[u8; 3]>,
    /// Slide-only official-like trendline a:ln width in EMU. None keeps
    /// the default 1px close-enough stroke. Converted at paint time.
    pub(super) line_width: Option<f64>,
}

/// Official-like error-bar direction from the data point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ErrBarType {
    Both,
    Plus,
    Minus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ErrValKind {
    Fixed,
    StdErr,
    StdDev,
    Percentage,
    Custom,
}

/// Official-like c:errDir. Omitted or val=y is Y. val=x is accepted only
/// on a slide; Excel leftover still rejects it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ErrBarDir {
    Y,
    X,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SeriesErrBars {
    pub(super) typ: ErrBarType,
    pub(super) kind: ErrValKind,
    /// fixedVal amount, percentage, or stdDev multiplier.
    pub(super) fixed_val: f64,
    pub(super) plus: Vec<f64>,
    pub(super) minus: Vec<f64>,
    pub(super) end_caps: bool,
    pub(super) dir: ErrBarDir,
    /// Slide-only official-like errBars c:spPr solid line color. Excel
    /// leftover still rejects a styled error bar.
    pub(super) line_color: Option<[u8; 3]>,
    /// Slide-only official-like errBars a:ln width in EMU. None keeps the
    /// default 1px stroke. Converted at paint time.
    pub(super) line_width: Option<f64>,
}

impl Default for Series {
    fn default() -> Self {
        Self {
            name: String::new(),
            values: Vec::new(),
            color: None,
            slot: 0,
            line_visible: false,
            line_width: 0.0,
            line_cap: stroke::Cap::Round,
            line_join: stroke::Join::Round,
            line_dash: None,
            marker: MarkerKind::None,
            marker_color: None,
            marker_hollow: false,
            marker_line: None,
            line_color: None,
            x_values: Vec::new(),
            invert_if_negative: true,
            point_inversion: Vec::new(),
            negative_outline: None,
            value_label: None,
            label_show_val: false,
            label_show_cat: false,
            label_show_percent: false,
            label_show_ser: false,
            label_show_legend_key: false,
            label_show_bubble_size: false,
            label_num_format: LabelNumFormat::General,
            deleted_label_points: Vec::new(),
            shown_label_points: Vec::new(),
            error_points: Vec::new(),
            unavailable_points: Vec::new(),
            span_blanks: false,
            on_secondary: false,
            legend_source_order: None,
            plot_kind: PlotKind::ClusteredColumn,
            bubble_sizes: Vec::new(),
            smooth: false,
            point_markers: Vec::new(),
            trendline: Vec::new(),
            err_bars: Vec::new(),
            fill_alpha: 255,
            area_no_fill: false,
            area_pattern: None,
            area_linear: None,
            point_bar_fill: Vec::new(),
            bar_outline: None,
            point_bar_outline: Vec::new(),
        }
    }
}

pub(super) struct ColumnChart {
    /// Word 内嵌图也使用 Excel 样式的画框，但不采用工作簿专用规则。
    pub(super) excel_workbook: bool,
    pub(super) categories: Vec<String>,
    pub(super) series: Vec<Series>,
    pub(super) gap_width: f64,
    pub(super) overlap: f64,
    pub(super) stacking: Stacking,
    pub(super) vary_points: bool,
    pub(super) grid: bool,
    pub(super) legend: Option<LegendPos>,
    pub(super) legend_spec: legend::Spec,
    pub(super) axis: axis::Spec,
    pub(super) axis_x: Option<axis::Spec>,
    /// Official F21 secondary valAx (column/line/area axPos=r, bar axPos=t,
    /// crosses=max). None for one axis.
    pub(super) axis_secondary: Option<axis::Spec>,
    /// Official F26-5: secondary valAx is on the right and the line is painted
    /// in column orientation, while the primary remains a clustered bar.
    /// Close-enough composition, not a general F26 combo lock.
    pub(super) secondary_line_on_right: bool,
    pub(super) grid_x: bool,
    /// 条形图类目轴：minMax 时第一类在下，maxMin 时第一类在上。系列 0 落在该类目轴方向的槽起点。柱形/折线不用。
    pub(super) cats_from_bottom: bool,
    pub(super) title: Option<String>,
    /// Explicit title typography (sz in points plus optional bold/italic/typeface).
    /// None means omitted defRPr/rPr, which stays on the legacy 10pt Face::open path
    /// because Excel Font.Size for that pattern is not a unique constant (10 vs 18).
    pub(super) title_typo: Option<TitleTypo>,
    /// 主分类轴或主日期轴刻度标签的显式字号（磅）。
    /// None 表示没有可解析的 defRPr sz，出图仍用 LABEL_PT。
    pub(super) cat_label_pt: Option<f64>,
    /// 唯一主数值轴刻度标签的显式字号（磅）。None 同上。
    pub(super) val_label_pt: Option<f64>,
    /// Close-enough category-axis title. Painted on a slide only.
    pub(super) cat_axis_title: Option<String>,
    /// Close-enough value-axis title. Painted on a slide only; the column-style
    /// painter rotates it 90° (bottom to top). Not invented on Excel leftover.
    pub(super) val_axis_title: Option<String>,
    pub(super) accents: [[u8; 3]; 6],
    pub(super) kind: PlotKind,
    /// Pie first slice angle in degrees, clockwise from up. Unused for other kinds.
    pub(super) first_slice_ang: f64,
    /// Pie per-point fill overrides (dPt). Empty for other kinds.
    pub(super) point_colors: Vec<Option<[u8; 3]>>,
    /// Official series-level pie fill. None when the series has no explicit fill.
    /// When present, it applies to every slice even if varyColors=1, and a dPt
    /// fill override still wins for that point.
    pub(super) series_fill: Option<SliceFill>,
    /// Pie per-point fill overrides, including noFill (alpha 0) and straight alpha.
    pub(super) point_fills: Vec<Option<SliceFill>>,
    /// Series-level pie explosion percent. Zero when omitted or explicitly 0.
    pub(super) pie_explosion: f64,
    /// Per-point pie explosion percent (dPt). Empty or all-zero when none.
    pub(super) point_explosions: Vec<f64>,
    /// Official Excel 16.0 area charts with omitted c:dispBlanksAs plot
    /// missing cells / omitted cache points as 0 (a V to the baseline).
    /// Explicit dispBlanksAs=gap still leaves a hole. Unused for other kinds.
    pub(super) area_missing_as_zero: bool,
    /// Official Excel 16 standard (and stacked) area valAx writes
    /// crossBetween=midCat: first and last categories sit on the plot edges.
    /// Unused for other kinds. The between path is unchanged.
    pub(super) area_midcat: bool,
    /// Close-enough 3D view (F24). None for 2D charts.
    pub(super) view3d: Option<View3D>,
    /// Which official 3D wrapper is being drawn. None for 2D charts.
    pub(super) chart3d: Option<Chart3DKind>,
    /// Doughnut hole as a percent of the outer diameter (ECMA default 50).
    /// None for a solid pie.
    pub(super) hole_size: Option<f64>,
    /// Close-enough F25 other-type paint path. None for ordinary 2D/3D kinds.
    pub(super) other: Option<OtherSpec>,
    /// Official-like empty c:dropLines on a standard line or area chart.
    /// Close-enough verticals to the axis crossing; not a unique style lock.
    pub(super) drop_lines: bool,
    /// Slide-only official-like dropLines c:spPr solid color / width (EMU).
    pub(super) drop_line_color: Option<[u8; 3]>,
    pub(super) drop_line_width: Option<f64>,
    /// Official-like empty c:hiLowLines on a standard line chart.
    /// Close-enough min-to-max stems per category; not a unique style lock.
    pub(super) hi_low_lines: bool,
    /// Slide-only official-like hiLowLines c:spPr solid color / width (EMU).
    pub(super) hi_low_line_color: Option<[u8; 3]>,
    pub(super) hi_low_line_width: Option<f64>,
    /// Official-like empty c:upDownBars on a standard line chart.
    pub(super) up_down_bars: bool,
    /// Slide-only official-like solid srgb fill on upBars / downBars.
    /// None keeps the official-like default white / black. Excel leftover
    /// F31 still rejects styled up/down bars.
    pub(super) up_bar_fill: Option<[u8; 3]>,
    pub(super) down_bar_fill: Option<[u8; 3]>,
    /// Slide-only close-enough wireframe for surfaceChart / surface3DChart.
    /// Excel leftover F24/F25 gold still keeps wireframe NI.
    pub(super) wireframe: bool,
    /// Slide-only empty c:serLines on a stacked column or bar. Close-enough
    /// polylines at each series' cumulative top; not a unique official lock.
    pub(super) stacked_ser_lines: bool,
    /// Slide-only official-like serLines c:spPr solid color / width (EMU).
    /// None keeps the existing 1 px ink. Excel leftover is unchanged.
    pub(super) ser_line_color: Option<[u8; 3]>,
    pub(super) ser_line_width: Option<f64>,
    /// Slide-only c:dispUnits built-in (or custom) multiplier applied to the
    /// value axis. Locale unit captions are not invented. Excel leftover
    /// still ignores this element.
    #[allow(dead_code)]
    pub(super) disp_unit: Option<f64>,
    /// Slide-only: hide category tick labels (catAx tickLblPos=none).
    pub(super) hide_cat_tick_labels: bool,
    /// Slide-only: category labels on the far side (tickLblPos=high).
    pub(super) cat_tick_lbl_high: bool,
    /// Slide-only: value labels on the far side (valAx tickLblPos=high).
    pub(super) val_tick_lbl_high: bool,
    /// Slide-only official-like catAx tickLblSkip (show every n-th label).
    pub(super) tick_lbl_skip: Option<u32>,
    /// Slide-only official-like solid a:ln on valAx. Fancy dashes stay unread.
    pub(super) val_axis_line: Option<FrameLine>,
    /// Slide-only official-like solid a:ln on catAx. Fancy dashes stay unread.
    pub(super) cat_axis_line: Option<FrameLine>,
    /// Slide-only valAx crosses=min/max. AutoZero is the default side.
    /// Excel leftover still rejects this encoding. crossesAt stays NI.
    pub(super) val_ax_crosses: axis::CatCrosses,
    /// valAx majorTickMark / minorTickMark (scatter and bubble X and Y, radar
    /// Y). An omitted element is the ECMA default cross, which official Excel
    /// Chart.Export paints as cross.
    pub(super) val_ticks: ValTicks,
    /// 主分类轴的刻线样式，供三维绘图和工作簿的柱与次轴折线组合使用。
    pub(super) cat_ticks: AxisTicks,
    /// 此二维组合的刻线已绑定到主分类轴，可按标记方向绘制。
    pub(super) workbook_combo_category_ticks: bool,
    /// 三维系列轴的刻线及标签可见性。缺少系列轴或轴被删除时为空。
    pub(super) series_axis: Option<SeriesAxis>,
    /// Slide-only official-like solid a:ln on valAx majorGridlines.
    /// Colors the existing 1px grid. Fancy dashes and width snapping are
    /// not invented. Excel leftover is unchanged.
    pub(super) val_grid_line: Option<FrameLine>,
    /// Slide-only catAx majorGridlines: 1px vertical grids at category
    /// centers on a clustered column, standard line, or standard area,
    /// and 1px horizontal grids at category centers on a clustered bar.
    /// An official-like solid a:ln only colors those existing 1px lines.
    /// Fancy dashes and width snapping are not invented.
    pub(super) cat_grid: bool,
    /// Slide-only official-like solid a:ln on catAx majorGridlines.
    pub(super) cat_grid_line: Option<FrameLine>,
    /// Slide-only catAx scaling orientation=maxMin on a clustered column,
    /// standard line, or standard area: reverse category order and place
    /// the value axis at the far end. Bar charts already use cats_from_bottom
    /// for this encoding. Excel leftover still ignores this encoding.
    pub(super) cat_reversed: bool,
    /// Slide-only catAx delete=1 on a clustered column, standard line,
    /// standard area, or clustered bar: hide the category axis line and
    /// labels. Distinct from tickLblPos=none, which keeps the axis line.
    /// Excel leftover still ignores or rejects this encoding.
    pub(super) cat_ax_deleted: bool,
    /// Slide-only column or standard-line valAx crossBetween=midCat
    /// (clustered, stacked, or percentStacked): first and last categories
    /// sit on the plot edges (reuse the area midCat slot). Excel leftover
    /// still rejects column midCat (and line midCat).
    pub(super) col_midcat: bool,
    /// Slide-only bar valAx crossBetween=midCat (clustered, stacked, or
    /// percentStacked): first and last
    /// categories sit on the plot edges and first/last bars clip. Excel
    /// leftover still rejects the encoding.
    pub(super) bar_midcat: bool,
    /// 幻灯片普通饼图的单标签覆盖，按点索引排序。Excel 与 Word 保持空。
    pub(super) slide_pie_point_labels: Vec<SlidePiePointLabel>,
    /// 幻灯片普通饼图系列是否打开 `c:showLeaderLines`。
    pub(super) slide_pie_leaders: bool,
}

/// 幻灯片饼图单点标签覆盖。位移是相对默认位置的图表框分数。
#[derive(Clone, Debug)]
pub(super) struct SlidePiePointLabel {
    pub(super) index: usize,
    pub(super) offset: Option<(f64, f64)>,
    pub(super) deleted: bool,
    pub(super) show_val: bool,
    pub(super) show_cat: bool,
    pub(super) show_percent: bool,
    pub(super) show_ser: bool,
    pub(super) show_legend_key: bool,
}

/// Close-enough official-like F25 encodings. Not unique official-matrix locks.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OtherSpec {
    pub(super) kind: OtherKind,
    pub(super) of_pie_gap: f64,
    pub(super) second_pie_size: f64,
    pub(super) ser_lines: bool,
    pub(super) split_last: usize,
    /// Slide-only of-pie splitType=val / percent threshold, or None.
    pub(super) split_threshold: Option<f64>,
    /// Slide-only of-pie split kind. Pos uses split_last; Val/Percent use
    /// split_threshold; Cust uses split_points.
    pub(super) split_kind: OfPieSplit,
    /// Slide-only of-pie custom second-pie category indices (and resolved
    /// val/percent indices after series values are known).
    pub(super) split_points: Vec<usize>,
    pub(super) bubble_scale: f64,
    pub(super) of_pie_bar: bool,
    pub(super) radar_style: RadarStyle,
    /// Slide-only official-like bubble3D. Excel leftover still rejects it.
    pub(super) bubble_3d: bool,
    /// Slide-only official-like `c:sizeRepresents=w`: bubble width (diameter)
    /// scales with `bubbleSize`. The default / `area` path keeps area scaling
    /// (`r ~ sqrt(size)`). Size labels are not invented when label flags are off.
    pub(super) bubble_size_width: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OfPieSplit {
    Pos,
    Val,
    Percent,
    Cust,
}

impl Default for OtherSpec {
    fn default() -> Self {
        Self {
            kind: OtherKind::Radar,
            of_pie_gap: 150.0,
            second_pie_size: 75.0,
            ser_lines: false,
            split_last: 3,
            split_threshold: None,
            split_kind: OfPieSplit::Pos,
            split_points: Vec::new(),
            bubble_scale: 100.0,
            of_pie_bar: false,
            radar_style: RadarStyle::Marker,
            bubble_3d: false,
            bubble_size_width: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OtherKind {
    OfPie,
    Radar,
    Bubble,
    Stock,
    SurfaceTop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RadarStyle {
    Marker,
    Standard,
    Filled,
}

/// 三维视图参数。高度缺省表示自动布局，不能与显式写入 100 混用。
#[derive(Clone, Copy, Debug)]
pub(super) struct View3D {
    pub(super) rot_x: f64,
    pub(super) rot_y: f64,
    pub(super) right_angle_axes: bool,
    pub(super) perspective: f64,
    pub(super) depth_percent: f64,
    pub(super) h_percent: Option<f64>,
    pub(super) gap_depth: f64,
}

impl Default for View3D {
    fn default() -> Self {
        Self {
            rot_x: 0.0,
            rot_y: 0.0,
            right_angle_axes: true,
            perspective: 30.0,
            depth_percent: 100.0,
            h_percent: None,
            gap_depth: 150.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chart3DKind {
    /// bar3DChart barDir=col grouping=clustered: series side-by-side on X.
    ColumnClustered,
    /// bar3DChart barDir=col grouping=stacked.
    ColumnStacked,
    /// bar3DChart barDir=col grouping=percentStacked.
    ColumnPercent,
    /// bar3DChart barDir=col grouping=standard: series along Z depth.
    Column,
    /// bar3DChart barDir=bar grouping=clustered.
    BarClustered,
    /// bar3DChart barDir=bar grouping=stacked.
    BarStacked,
    /// bar3DChart barDir=bar grouping=percentStacked.
    BarPercent,
    Line,
    /// area3DChart grouping=standard: series along Z.
    Area,
    /// area3DChart grouping=stacked: cumulative Y, single depth slab.
    AreaStacked,
    /// area3DChart grouping=percentStacked: percent Y, single depth slab.
    AreaPercent,
    Pie,
    Surface,
}

/// Two integer-thousandth opacity operands retain their exact product until
/// final 8-bit coverage conversion. Rounding to an intermediate percentage
/// loses the distinction between 50000*33333 and 50001*33333 at the 42/43 edge.
pub(super) const ALPHA_PRODUCT_DENOM: u64 = 100_000 * 100_000;

/// Supported frame styles are semantic fills and a round/rectangle switch.
/// Default (missing spPr) is white; explicit noFill is transparent; a solid
/// srgbClr with alpha other than 100000 is straight translucency, not a
/// flatten onto white.
/// `Linear` uses a stop table at the locked 0/90 geometry when that is what
/// the XML asks for. Other angles, path shades, alpha/missing/duplicate
/// stops, additional pattern presets, and blip tile/crop use documented
/// close-enough rules so Office-exportable fills produce an image. Residuals
/// stay on the review page; those rules are not unique official-matrix locks.
/// Theme/system solid colors, unmeasured solid transforms and custom strokes
/// still follow their existing parsers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FrameFill {
    Default,
    Solid([u8; 3]),
    /// Straight sRGB fill with DrawingML alpha in 0..=100000, excluding 100000
    /// (that case is `Solid`).
    Translucent([u8; 3], u32),
    /// Exact product of two percentage integers, denominator 100000^2.
    /// Only nonintegral-percent, nonopaque new alphaMod inputs use this path.
    AlphaProduct([u8; 3], u64),
    Linear(LinearFrameGrad),
    Pattern(super::pattern::PatternFill),
    Blip(super::pattern::BlipFill),
    NoFill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PathShade {
    Circle,
    Rect,
    Shape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LinearFrameGrad {
    pub(super) stops: gradient::StopTable,
    /// DrawingML `a:lin/@ang` in 60000ths of a degree. 0 (left to right)
    /// and 5_400_000 (top to bottom in y-down space) are the locked axis
    /// cases. Other angles use a close-enough bbox-scaled projection.
    pub(super) ang: i64,
    /// When set, `a:path` shade replaces the linear angle. Close-enough:
    /// circle is a normalized ellipse from the center; rect/shape use a
    /// Chebyshev (max-axis) radius. Not a unique official lock.
    pub(super) path: Option<PathShade>,
}

impl LinearFrameGrad {
    pub(super) fn is_axis_locked(&self) -> bool {
        self.path.is_none()
            && (self.ang == LINEAR_ANG_HORIZONTAL || self.ang == LINEAR_ANG_VERTICAL)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PlotPaint {
    Solid([u8; 3], u8),
    Linear(LinearFrameGrad),
    Pattern(super::pattern::PatternFill),
    Blip(super::pattern::BlipFill),
}

pub(super) const LINEAR_ANG_HORIZONTAL: i64 = 0;

pub(super) const LINEAR_ANG_VERTICAL: i64 = 5_400_000;

/// Visible chart or plot `a:ln`. Width stays in EMU and is converted at paint
/// time. This is a close-enough export path, not a unique official lock.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FrameLine {
    pub(super) color: [u8; 3],
    pub(super) alpha: u8,
    pub(super) width_emu: f64,
    /// Slide-only official-like valAx `a:prstDash`. Converted at paint
    /// time with the existing preset width-percent table. Solid or omitted
    /// stays None so the landed 1px solid axis typo is unchanged.
    pub(super) dash_preset: Option<String>,
}

/// Chart-area `a:outerShdw`. Dist/blur stay in EMU; `dir` is DrawingML
/// 1/60000 degree. Close-enough export, not a unique official lock.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OuterShadow {
    pub(super) color: [u8; 3],
    pub(super) alpha: u8,
    pub(super) blur_emu: f64,
    pub(super) dist_emu: f64,
    pub(super) dir: i64,
}

pub(super) struct FrameStyle {
    pub(super) rounded: bool,
    pub(super) border: bool,
    pub(super) fill: FrameFill,
    pub(super) plot_fill: FrameFill,
    pub(super) chart_line: Option<FrameLine>,
    pub(super) plot_line: Option<FrameLine>,
    pub(super) chart_shadow: Option<OuterShadow>,
}

pub(super) const OFFICE_GRAD_WEIGHT: [f64; 17] = [
    0.0, 0.0180, 0.0444, 0.0856, 0.1414, 0.2132, 0.2982, 0.3969, 0.5, 0.6031, 0.7018, 0.7868,
    0.8586, 0.9144, 0.9556, 0.9820, 1.0,
];

pub(super) const MAX_CUSTOM_DASH_PIECES: usize = 65_536; // Resource bound, not a visual period.

/// Locked only from explicit DrawingML `sz` (hundredths of a point). Omitted
/// typography is not filled in with a guessed default; Excel Font.Size on
/// empty defRPr / style 2 was 10pt on Chinese titles and 18pt on English ones.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TitleTypo {
    pub(super) pt: f64,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) name: Option<String>,
}

/// Official Excel 16 hidden-fill memory on a pie noFill. The remembered
/// solid is not painted; the visible fill is noFill.
pub(super) const PIE_HIDDEN_FILL_URI: &str = "{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SliceFill {
    pub(super) color: [u8; 3],
    pub(super) alpha: u8,
    /// Official-like two-stop linear `a:lin` sampled in the pie plot
    /// square, not the F06 chart-frame rectangle. Close-enough; not a
    /// unique official-matrix lock.
    pub(super) linear: Option<LinearFrameGrad>,
    /// Slide-only official-like `a:pattFill`. Sampled with the existing
    /// general 8x8 / DPI pattern RULE in canvas pixel space, clipped to
    /// the wedge. Official paints one field (or one dPt slice); slice
    /// outlines are not invented.
    pub(super) pattern: Option<super::pattern::PatternFill>,
}

impl SliceFill {
    pub(super) fn solid(color: [u8; 3], alpha: u8) -> Self {
        Self {
            color,
            alpha,
            linear: None,
            pattern: None,
        }
    }

    pub(super) fn from_linear(grad: LinearFrameGrad) -> Self {
        let (color, alpha) = grad.sample_rgba(0.0);
        Self {
            color,
            alpha,
            linear: Some(grad),
            pattern: None,
        }
    }

    pub(super) fn from_pattern(patt: super::pattern::PatternFill) -> Self {
        Self {
            color: patt.fg,
            alpha: 255,
            linear: None,
            pattern: Some(patt),
        }
    }
}

pub(super) struct AreaSeriesStyle {
    pub(super) fill: Option<[u8; 3]>,
    /// Straight OOXML alpha (100000 = opaque). 255 when the fill is opaque
    /// or omitted. Not a unique official-matrix alpha lock.
    pub(super) fill_alpha: u8,
    /// Official-like series `a:noFill` (optional hiddenFill memory). The
    /// area is not painted; the remembered solid is not a visible fill.
    pub(super) no_fill: bool,
    /// Official-like series `a:pattFill`. Sampled with the existing general
    /// 8x8 / DPI pattern RULE inside the area polygon, not as a frame rect.
    pub(super) pattern: Option<super::pattern::PatternFill>,
    /// Slide-only official-like series `a:gradFill`. None when the fill
    /// is solid, pattern, or omitted.
    pub(super) linear: Option<LinearFrameGrad>,
    pub(super) line_visible: bool,
    pub(super) line_width: f64,
    pub(super) line_color: Option<[u8; 3]>,
    /// Slide-only official-like area outline `a:prstDash`. Excel leftover
    /// still rejects a dashed area pen.
    pub(super) dash: Option<std::sync::Arc<stroke::DashPattern>>,
}

/// One axis tick-mark style (ECMA ST_TickMark).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TickMark {
    None,
    In,
    Out,
    Cross,
}

impl TickMark {
    /// ECMA ST_TickMark; an omitted element (or unknown value) is cross.
    pub(super) fn of(axis: Option<&crate::xml::Element>, name: &str) -> Self {
        match axis
            .and_then(|ax| ax.child_by_local(name))
            .and_then(|el| el.attr_local("val"))
            .unwrap_or("cross")
        {
            "none" => Self::None,
            "in" => Self::In,
            "out" => Self::Out,
            _ => Self::Cross,
        }
    }

    /// Outside (label side) and inside arm lengths for the given arm sizes.
    pub(super) fn arms(self, out: i32, inside: i32) -> (i32, i32) {
        match self {
            Self::None => (0, 0),
            Self::In => (0, inside),
            Self::Out => (out, 0),
            Self::Cross => (out, inside),
        }
    }
}

/// Major and minor tick marks of one value axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AxisTicks {
    pub(super) major: TickMark,
    pub(super) minor: TickMark,
}

impl Default for AxisTicks {
    fn default() -> Self {
        Self {
            major: TickMark::Cross,
            minor: TickMark::Cross,
        }
    }
}

impl AxisTicks {
    pub(super) fn of(axis: Option<&crate::xml::Element>) -> Self {
        Self {
            major: TickMark::of(axis, "majorTickMark"),
            minor: TickMark::of(axis, "minorTickMark"),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SeriesAxis {
    pub ticks: AxisTicks,
    pub hide_labels: bool,
}

impl SeriesAxis {
    pub(super) fn read(axis: &crate::xml::Element) -> Option<Self> {
        let attr = |name| {
            axis.child_by_local(name)
                .and_then(|el| el.attr_local("val"))
        };
        if attr("delete").is_some_and(|v| matches!(v, "1" | "true" | "on")) {
            return None;
        }
        Some(Self {
            ticks: AxisTicks::of(Some(axis)),
            hide_labels: attr("tickLblPos") == Some("none"),
        })
    }
}

/// Value-axis tick marks: x is the horizontal valAx (scatter / bubble), y
/// the vertical (or radar radial) valAx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ValTicks {
    pub(super) x: AxisTicks,
    pub(super) y: AxisTicks,
}

impl ValTicks {
    pub(super) fn of_plot(plot: &crate::xml::Element) -> Self {
        let mut horizontal = None;
        let mut vertical = None;
        for ax in plot
            .element_children()
            .filter(|el| el.local_name() == "valAx")
        {
            let pos = ax
                .child_by_local("axPos")
                .and_then(|p| p.attr_local("val"))
                .unwrap_or("l");
            if matches!(pos, "b" | "t") {
                horizontal.get_or_insert(ax);
            } else {
                vertical.get_or_insert(ax);
            }
        }
        // A lone valAx (radar) is the radial axis whatever its axPos.
        if vertical.is_none()
            && plot
                .element_children()
                .filter(|el| el.local_name() == "valAx")
                .count()
                == 1
        {
            vertical = horizontal.take();
        }
        Self {
            x: AxisTicks::of(horizontal),
            y: AxisTicks::of(vertical),
        }
    }
}
