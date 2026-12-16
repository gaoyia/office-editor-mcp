//! `c:chart` 部件（§21.2）：类型、标题、系列 cache、图例与标签。embedding 在 `embed`。不含 xlsx 锚点。

pub mod chartex;
pub mod embed;
pub mod fields;
pub mod series_decor;

use serde_json::{json, Map, Number, Value};

use crate::error::{Error, ErrorKind};
use crate::xlsx::a1::{self, CellRef};
use crate::xml::{self, Element, Node};

pub fn col_letters(col: u32) -> String {
    a1::col_to_letters(col)
}

pub const CHART_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
pub const CHARTEX_NS: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
pub const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const REL_CHART: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";
pub const REL_CHARTEX: &str = chartex::REL_CHARTEX;
pub const CT_CHART: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
pub const CT_CHARTEX: &str = chartex::CT_CHARTEX;

pub const DEFAULT_CX: i64 = 5_486_400;
pub const DEFAULT_CY: i64 = 3_200_400;

/// 画布 `graphicData` 里的图表指针：普通图是 `c:chart`，chartex 是 `cx:chart`。
pub fn graphic_chart_el(rid: &str, chartex: bool) -> Element {
    if chartex {
        Element::new("cx:chart")
            .with_attr("xmlns:cx", CHARTEX_NS)
            .with_attr("xmlns:r", REL_NS)
            .with_attr("r:id", rid)
    } else {
        Element::new("c:chart")
            .with_attr("xmlns:c", CHART_NS)
            .with_attr("xmlns:r", REL_NS)
            .with_attr("r:id", rid)
    }
}

pub fn part_stem(ty: ChartType) -> &'static str {
    if ty == ChartType::Chartex {
        "chartEx"
    } else {
        "chart"
    }
}

pub fn rel_and_ct(ty: ChartType) -> (&'static str, &'static str, &'static str) {
    if ty == ChartType::Chartex {
        (REL_CHARTEX, CT_CHARTEX, CHARTEX_NS)
    } else {
        (REL_CHART, CT_CHART, CHART_NS)
    }
}

pub const WRAPPERS: &[&str] = &[
    "barChart",
    "bar3DChart",
    "lineChart",
    "line3DChart",
    "pieChart",
    "pie3DChart",
    "ofPieChart",
    "doughnutChart",
    "areaChart",
    "area3DChart",
    "scatterChart",
    "bubbleChart",
    "radarChart",
    "stockChart",
    "surfaceChart",
    "surface3DChart",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartType {
    Bar,
    Col,
    Line,
    Pie,
    Area,
    Scatter,
    Doughnut,
    Radar,
    Bubble,
    Combo,
    Stock,
    Surface,
    OfPie,
    Chartex,
}

impl ChartType {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "bar" => Some(Self::Bar),
            "col" => Some(Self::Col),
            "line" => Some(Self::Line),
            "pie" => Some(Self::Pie),
            "area" => Some(Self::Area),
            "scatter" => Some(Self::Scatter),
            "doughnut" => Some(Self::Doughnut),
            "radar" => Some(Self::Radar),
            "bubble" => Some(Self::Bubble),
            "combo" => Some(Self::Combo),
            "stock" => Some(Self::Stock),
            "surface" => Some(Self::Surface),
            "ofPie" => Some(Self::OfPie),
            "chartex" => Some(Self::Chartex),
            _ => None,
        }
    }

    pub fn parse_combo_series(s: &str) -> Option<Self> {
        match s {
            "bar" => Some(Self::Bar),
            "col" => Some(Self::Col),
            "line" => Some(Self::Line),
            "area" => Some(Self::Area),
            "scatter" => Some(Self::Scatter),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Col => "col",
            Self::Line => "line",
            Self::Pie => "pie",
            Self::Area => "area",
            Self::Scatter => "scatter",
            Self::Doughnut => "doughnut",
            Self::Radar => "radar",
            Self::Bubble => "bubble",
            Self::Combo => "combo",
            Self::Stock => "stock",
            Self::Surface => "surface",
            Self::OfPie => "ofPie",
            Self::Chartex => "chartex",
        }
    }

    pub fn wrapper(self) -> &'static str {
        self.wrapper_for(false)
    }

    pub fn wrapper_for(self, is3d: bool) -> &'static str {
        match (self, is3d) {
            (Self::Bar | Self::Col, true) => "bar3DChart",
            (Self::Bar | Self::Col, false) => "barChart",
            (Self::Line, true) => "line3DChart",
            (Self::Line, false) => "lineChart",
            (Self::Pie, true) => "pie3DChart",
            (Self::Pie, false) => "pieChart",
            (Self::Area, true) => "area3DChart",
            (Self::Area, false) => "areaChart",
            (Self::Scatter, _) => "scatterChart",
            (Self::Doughnut, _) => "doughnutChart",
            (Self::Radar, _) => "radarChart",
            (Self::Bubble, _) => "bubbleChart",
            (Self::Combo | Self::Chartex, _) => "barChart",
            (Self::Stock, _) => "stockChart",
            (Self::Surface, _) => "surface3DChart",
            (Self::OfPie, _) => "ofPieChart",
        }
    }

    pub fn supports_3d(self) -> bool {
        matches!(
            self,
            Self::Bar | Self::Col | Self::Line | Self::Area | Self::Pie
        )
    }

    pub fn is_xy(self) -> bool {
        matches!(self, Self::Scatter | Self::Bubble)
    }

    pub fn no_axes(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut | Self::OfPie)
    }

    pub fn needs_one_series(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut | Self::OfPie)
    }

    pub fn needs_three_series(self) -> bool {
        matches!(self, Self::Surface)
    }
}

/// 股价写入变体。成交量股价（vhlc/vohlc）为 barChart+stockChart，inspect 报 stock。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockKind {
    Hlc,
    Ohlc,
    Vhlc,
    Vohlc,
}

impl StockKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "hlc" => Some(Self::Hlc),
            "ohlc" => Some(Self::Ohlc),
            "vhlc" => Some(Self::Vhlc),
            "vohlc" => Some(Self::Vohlc),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hlc => "hlc",
            Self::Ohlc => "ohlc",
            Self::Vhlc => "vhlc",
            Self::Vohlc => "vohlc",
        }
    }

    pub fn series_len(self) -> usize {
        match self {
            Self::Hlc => 3,
            Self::Ohlc | Self::Vhlc => 4,
            Self::Vohlc => 5,
        }
    }

    pub fn is_volume(self) -> bool {
        matches!(self, Self::Vhlc | Self::Vohlc)
    }
}

/// 曲面写入变体。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Surface3d,
    Wireframe,
    Contour,
    ContourWire,
}

impl SurfaceKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "surface3d" => Some(Self::Surface3d),
            "wireframe" => Some(Self::Wireframe),
            "contour" => Some(Self::Contour),
            "contourWire" => Some(Self::ContourWire),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Surface3d => "surface3d",
            Self::Wireframe => "wireframe",
            Self::Contour => "contour",
            Self::ContourWire => "contourWire",
        }
    }

    pub fn wrapper(self) -> &'static str {
        match self {
            Self::Surface3d | Self::Wireframe => "surface3DChart",
            Self::Contour | Self::ContourWire => "surfaceChart",
        }
    }

    pub fn wireframe(self) -> bool {
        matches!(self, Self::Wireframe | Self::ContourWire)
    }

    pub fn is_contour(self) -> bool {
        matches!(self, Self::Contour | Self::ContourWire)
    }
}

/// 柱/条/折线/面积的 c:grouping。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartGrouping {
    Clustered,
    Standard,
    Stacked,
    PercentStacked,
}

impl ChartGrouping {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "clustered" => Some(Self::Clustered),
            "standard" => Some(Self::Standard),
            "stacked" => Some(Self::Stacked),
            "percentStacked" => Some(Self::PercentStacked),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clustered => "clustered",
            Self::Standard => "standard",
            Self::Stacked => "stacked",
            Self::PercentStacked => "percentStacked",
        }
    }

    pub fn default_for(ty: ChartType) -> Option<Self> {
        match ty {
            ChartType::Bar | ChartType::Col => Some(Self::Clustered),
            ChartType::Line | ChartType::Area => Some(Self::Standard),
            _ => None,
        }
    }

    pub fn allowed_for(self, ty: ChartType, is3d: bool) -> bool {
        match ty {
            ChartType::Bar => {
                matches!(self, Self::Clustered | Self::Stacked | Self::PercentStacked)
            }
            ChartType::Col => {
                if is3d {
                    matches!(
                        self,
                        Self::Clustered | Self::Stacked | Self::PercentStacked | Self::Standard
                    )
                } else {
                    matches!(self, Self::Clustered | Self::Stacked | Self::PercentStacked)
                }
            }
            ChartType::Line | ChartType::Area => {
                matches!(self, Self::Standard | Self::Stacked | Self::PercentStacked)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScatterStyle {
    Marker,
    LineMarker,
    Line,
    SmoothMarker,
    Smooth,
}

impl ScatterStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "marker" => Some(Self::Marker),
            "lineMarker" => Some(Self::LineMarker),
            "line" => Some(Self::Line),
            "smoothMarker" => Some(Self::SmoothMarker),
            "smooth" => Some(Self::Smooth),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Marker => "marker",
            Self::LineMarker => "lineMarker",
            Self::Line => "line",
            Self::SmoothMarker => "smoothMarker",
            Self::Smooth => "smooth",
        }
    }

    /// 写入 c:scatterStyle 的 val（官方对仅标记也写 lineMarker）。
    pub fn xml_scatter_style(self) -> &'static str {
        match self {
            Self::Marker | Self::LineMarker | Self::Line => "lineMarker",
            Self::SmoothMarker | Self::Smooth => "smoothMarker",
        }
    }

    pub fn smooth(self) -> bool {
        matches!(self, Self::SmoothMarker | Self::Smooth)
    }

    pub fn show_marker(self) -> bool {
        matches!(self, Self::Marker | Self::LineMarker | Self::SmoothMarker)
    }

    pub fn line_no_fill(self) -> bool {
        matches!(self, Self::Marker)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadarStyle {
    Standard,
    Marker,
    Filled,
}

impl RadarStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "standard" => Some(Self::Standard),
            "marker" => Some(Self::Marker),
            "filled" => Some(Self::Filled),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Marker => "marker",
            Self::Filled => "filled",
        }
    }

    /// 官方仅线雷达仍写 radarStyle=marker，再靠 series marker=none 区分。
    pub fn xml_radar_style(self) -> &'static str {
        match self {
            Self::Standard | Self::Marker => "marker",
            Self::Filled => "filled",
        }
    }

    pub fn show_marker(self) -> bool {
        matches!(self, Self::Marker)
    }
}

#[derive(Debug, Clone)]
pub struct ChartExtra {
    pub stock: StockKind,
    pub stock_given: bool,
    pub surface: SurfaceKind,
    pub surface_given: bool,
    pub layout_id: Option<String>,
    pub grouping: ChartGrouping,
    pub grouping_given: bool,
    pub is3d: bool,
    pub is3d_given: bool,
    pub marker: bool,
    pub marker_given: bool,
    pub scatter_style: ScatterStyle,
    pub scatter_style_given: bool,
    pub radar_style: RadarStyle,
    pub radar_style_given: bool,
    pub bubble3d: bool,
    pub bubble3d_given: bool,
}

impl Default for ChartExtra {
    fn default() -> Self {
        Self {
            stock: StockKind::Hlc,
            stock_given: false,
            surface: SurfaceKind::Surface3d,
            surface_given: false,
            layout_id: None,
            grouping: ChartGrouping::Clustered,
            grouping_given: false,
            is3d: false,
            is3d_given: false,
            marker: true,
            marker_given: false,
            scatter_style: ScatterStyle::Marker,
            scatter_style_given: false,
            radar_style: RadarStyle::Standard,
            radar_style_given: false,
            bubble3d: false,
            bubble3d_given: false,
        }
    }
}

/// 哪一类图表 op，用来套分层限制。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartRestrict {
    Decorate,
    Data,
}

#[derive(Debug, Clone)]
pub struct NewSeries {
    pub name: Option<String>,
    pub categories: Option<Vec<Value>>,
    pub values: Vec<Value>,
    pub sizes: Option<Vec<Value>>,
    pub series_type: Option<ChartType>,
    pub secondary: bool,
    pub grouping: Option<ChartGrouping>,
}

#[derive(Debug, Clone)]
pub struct A1Ref {
    pub sheet: Option<String>,
    pub start: CellRef,
    pub end: CellRef,
}

#[derive(Debug, Clone)]
pub struct DefinedName {
    pub name: String,
    pub local_sheet: Option<u32>,
    pub formula: String,
}

/// 图表 `c:f` 解析结果。直接连续 A1 可以扩收；命名区域与并集不能改公式。
#[derive(Debug, Clone)]
pub enum FormulaTarget {
    DirectA1(A1Ref),
    NamedA1(A1Ref),
    Union(Vec<A1Ref>),
}

impl FormulaTarget {
    pub fn cells(&self) -> Vec<(Option<String>, CellRef)> {
        match self {
            Self::DirectA1(a) | Self::NamedA1(a) => walk_a1_on(a),
            Self::Union(parts) => parts.iter().flat_map(walk_a1_on).collect(),
        }
    }
}

fn walk_a1_on(refer: &A1Ref) -> Vec<(Option<String>, CellRef)> {
    walk_a1(refer)
        .into_iter()
        .map(|c| (refer.sheet.clone(), c))
        .collect()
}

pub fn inspect_type(space: &Element, _chartex: bool) -> String {
    let Some(plot) = plot_area(space) else {
        return "other".into();
    };
    if is_volume_stock_plot(plot) {
        return "stock".into();
    }
    let mut kinds = Vec::new();
    for c in plot.element_children() {
        if let Some(k) = wrapper_kind(c) {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
    }
    if kinds.len() > 1 {
        return "combo".into();
    }
    match kinds.first() {
        Some(k) => (*k).into(),
        None => "other".into(),
    }
}

fn is_volume_stock_plot(plot: &Element) -> bool {
    let mut has_bar = false;
    let mut has_stock = false;
    let mut other = false;
    for c in plot.element_children() {
        match c.local_name() {
            "barChart" | "bar3DChart" => has_bar = true,
            "stockChart" => has_stock = true,
            name if name.ends_with("Chart") => other = true,
            _ => {}
        }
    }
    has_bar && has_stock && !other
}

pub fn is_volume_stock(space: &Element) -> bool {
    plot_area(space).is_some_and(is_volume_stock_plot)
}

/// 复合饼的 `c:ofPieType`。缺或对不上当作 `pie`。
pub fn inspect_of_pie_type(space: &Element) -> Option<String> {
    let plot = plot_area(space)?;
    let wrap = plot
        .element_children()
        .find(|c| c.local_name() == "ofPieChart")?;
    let raw = wrap
        .child_by_local("ofPieType")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("pie");
    Some(if raw == "bar" {
        "bar".into()
    } else {
        "pie".into()
    })
}

/// chartex 的 `layoutId`：任一条 `paretoLine` 报 `pareto`，否则取第一条原文。
pub fn inspect_layout_id(space: &Element) -> Option<String> {
    let mut first = None;
    let mut pareto = false;
    for ser in descendants_local(space, "series") {
        let Some(id) = ser.attr_local("layoutId").filter(|s| !s.is_empty()) else {
            continue;
        };
        if id == "paretoLine" {
            pareto = true;
        }
        if first.is_none() {
            first = Some(id.to_string());
        }
    }
    if pareto {
        Some("pareto".into())
    } else {
        first
    }
}

pub fn inspect_stock_kind(space: &Element) -> String {
    if is_volume_stock(space) {
        let n = series_count(space);
        let has_ud = has_local(space, "upDownBars");
        return if n >= 5 || has_ud {
            StockKind::Vohlc.as_str().into()
        } else {
            StockKind::Vhlc.as_str().into()
        };
    }
    let n = series_count(space);
    let has_ud = has_local(space, "upDownBars");
    if n >= 4 || has_ud {
        StockKind::Ohlc.as_str().into()
    } else {
        StockKind::Hlc.as_str().into()
    }
}

pub fn inspect_surface_kind(space: &Element) -> String {
    let plot = match plot_area(space) {
        Some(p) => p,
        None => return SurfaceKind::Surface3d.as_str().into(),
    };
    let has_2d = plot
        .element_children()
        .any(|c| c.local_name() == "surfaceChart");
    let wf = plot.element_children().any(|w| {
        matches!(w.local_name(), "surfaceChart" | "surface3DChart")
            && w.child_by_local("wireframe")
                .and_then(|e| e.attr_local("val"))
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
    });
    match (has_2d, wf) {
        (true, true) => SurfaceKind::ContourWire.as_str().into(),
        (true, false) => SurfaceKind::Contour.as_str().into(),
        (false, true) => SurfaceKind::Wireframe.as_str().into(),
        _ => SurfaceKind::Surface3d.as_str().into(),
    }
}

/// 在 `type` 之后按契约插入 `ofPieType` / `stockKind` / `surfaceKind` / `layoutId`。
pub fn inspect_grouping(space: &Element) -> Option<String> {
    let plot = plot_area(space)?;
    let wrap = plot.element_children().find(|c| {
        matches!(
            c.local_name(),
            "barChart" | "bar3DChart" | "lineChart" | "line3DChart" | "areaChart" | "area3DChart"
        )
    })?;
    let raw = wrap
        .child_by_local("grouping")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or_else(|| match wrap.local_name() {
            "lineChart" | "line3DChart" | "areaChart" | "area3DChart" => "standard",
            _ => "clustered",
        });
    ChartGrouping::parse(raw).map(|g| g.as_str().to_string())
}

/// 三维包裹：bar3DChart / line3DChart / area3DChart / pie3DChart。
pub fn inspect_is3d(space: &Element) -> Option<bool> {
    let plot = plot_area(space)?;
    let is3d = plot.element_children().any(|c| {
        matches!(
            c.local_name(),
            "bar3DChart" | "line3DChart" | "area3DChart" | "pie3DChart"
        )
    });
    Some(is3d)
}

fn series_marker_none(space: &Element) -> bool {
    let sers = collect_sers(space);
    if sers.is_empty() {
        return false;
    }
    sers.iter().all(|ser| {
        ser.child_by_local("marker")
            .and_then(|m| m.child_by_local("symbol"))
            .and_then(|e| e.attr_local("val"))
            .map(|v| v == "none")
            .unwrap_or(false)
    })
}

fn series_line_no_fill(space: &Element) -> bool {
    let sers = collect_sers(space);
    if sers.is_empty() {
        return false;
    }
    sers.iter().any(|ser| {
        ser.child_by_local("spPr")
            .map(|sp| descendants_local(sp, "ln").any(|ln| ln.child_by_local("noFill").is_some()))
            .unwrap_or(false)
    })
}

fn series_smooth_on(space: &Element) -> bool {
    collect_sers(space).iter().any(|ser| {
        ser.child_by_local("smooth")
            .and_then(|e| e.attr_local("val"))
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    })
}

/// 折线：任一系列不是 symbol=none 则视为带标记。
pub fn inspect_marker(space: &Element) -> Option<bool> {
    let plot = plot_area(space)?;
    if !plot
        .element_children()
        .any(|c| matches!(c.local_name(), "lineChart" | "line3DChart"))
    {
        return None;
    }
    Some(!series_marker_none(space))
}

pub fn inspect_scatter_style(space: &Element) -> Option<String> {
    let plot = plot_area(space)?;
    let wrap = plot
        .element_children()
        .find(|c| c.local_name() == "scatterChart")?;
    let raw = wrap
        .child_by_local("scatterStyle")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("lineMarker");
    let smooth = series_smooth_on(space);
    let no_marker = series_marker_none(space);
    let no_fill = series_line_no_fill(space);
    let style = match (raw, smooth, no_marker, no_fill) {
        (_, true, true, _) => ScatterStyle::Smooth,
        (_, true, false, _) => ScatterStyle::SmoothMarker,
        ("lineMarker" | "marker", false, false, true) => ScatterStyle::Marker,
        (_, false, true, _) => ScatterStyle::Line,
        _ => ScatterStyle::LineMarker,
    };
    Some(style.as_str().into())
}

pub fn inspect_radar_style(space: &Element) -> Option<String> {
    let plot = plot_area(space)?;
    let wrap = plot
        .element_children()
        .find(|c| c.local_name() == "radarChart")?;
    let raw = wrap
        .child_by_local("radarStyle")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("marker");
    let style = match raw {
        "filled" => RadarStyle::Filled,
        _ if series_marker_none(space) => RadarStyle::Standard,
        _ => RadarStyle::Marker,
    };
    Some(style.as_str().into())
}

pub fn inspect_bubble3d(space: &Element) -> Option<bool> {
    let plot = plot_area(space)?;
    if !plot
        .element_children()
        .any(|c| c.local_name() == "bubbleChart")
    {
        return None;
    }
    let on = collect_sers(space).iter().any(|ser| {
        ser.child_by_local("bubble3D")
            .and_then(|e| e.attr_local("val"))
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    });
    Some(on)
}

pub fn insert_type_keys(m: &mut Map<String, Value>, ty: &str, space: &Element) {
    m.insert("type".into(), json!(ty));
    if matches!(ty, "bar" | "col" | "line" | "area" | "pie") {
        if let Some(v) = inspect_is3d(space) {
            m.insert("is3D".into(), json!(v));
        }
    }
    if matches!(ty, "bar" | "col" | "line" | "area") {
        if let Some(g) = inspect_grouping(space) {
            m.insert("grouping".into(), json!(g));
        }
    }
    if ty == "line" {
        if let Some(v) = inspect_marker(space) {
            m.insert("marker".into(), json!(v));
        }
    }
    if ty == "scatter" {
        if let Some(v) = inspect_scatter_style(space) {
            m.insert("scatterStyle".into(), json!(v));
        }
    }
    if ty == "radar" {
        if let Some(v) = inspect_radar_style(space) {
            m.insert("radarStyle".into(), json!(v));
        }
    }
    if ty == "bubble" {
        if let Some(v) = inspect_bubble3d(space) {
            m.insert("bubble3D".into(), json!(v));
        }
    }
    if ty == "ofPie" {
        m.insert(
            "ofPieType".into(),
            json!(inspect_of_pie_type(space).unwrap_or_else(|| "pie".into())),
        );
    }
    if ty == "stock" {
        m.insert("stockKind".into(), json!(inspect_stock_kind(space)));
    }
    if ty == "surface" {
        m.insert("surfaceKind".into(), json!(inspect_surface_kind(space)));
    }
    if ty == "chartex" {
        if let Some(id) = inspect_layout_id(space) {
            m.insert("layoutId".into(), json!(id));
        }
    }
}

pub fn parse_of_pie_type(v: Option<&Value>, path: &str) -> Result<Option<String>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s == "pie" || s == "bar" => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(Error::with_path(ErrorKind::InvalidOfPieType, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "ofPieType".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn reject_of_pie_on_other(
    ty: ChartType,
    of_pie: Option<&str>,
    path: &str,
) -> Result<(), Error> {
    if of_pie.is_some() && ty != ChartType::OfPie {
        return Err(Error::with_path(ErrorKind::InvalidOfPieType, path));
    }
    Ok(())
}

pub fn of_pie_for_insert(given: Option<&str>) -> &str {
    match given {
        Some("bar") => "bar",
        _ => "pie",
    }
}

pub fn parse_stock_kind(v: Option<&Value>, path: &str) -> Result<Option<StockKind>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => StockKind::parse(s)
            .map(Some)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidStockKind, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "stockKind".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn parse_surface_kind(v: Option<&Value>, path: &str) -> Result<Option<SurfaceKind>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => SurfaceKind::parse(s)
            .map(Some)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidSurfaceKind, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "surfaceKind".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn parse_layout_id_field(v: Option<&Value>, path: &str) -> Result<Option<String>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if chartex::is_region_map(s) => {
            Err(Error::with_path(ErrorKind::RegionMapChart, path))
        }
        Some(Value::String(s)) => chartex::parse_layout_id(s)
            .map(|s| Some(s.to_string()))
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidLayoutId, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "layoutId".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn reject_stock_on_other(
    ty: ChartType,
    stock: Option<StockKind>,
    path: &str,
) -> Result<(), Error> {
    if stock.is_some() && ty != ChartType::Stock {
        return Err(Error::with_path(ErrorKind::InvalidStockKind, path));
    }
    Ok(())
}

pub fn reject_surface_on_other(
    ty: ChartType,
    surface: Option<SurfaceKind>,
    path: &str,
) -> Result<(), Error> {
    if surface.is_some() && ty != ChartType::Surface {
        return Err(Error::with_path(ErrorKind::InvalidSurfaceKind, path));
    }
    Ok(())
}

pub fn reject_layout_on_other(
    ty: ChartType,
    layout: Option<&str>,
    path: &str,
) -> Result<(), Error> {
    if layout.is_some() && ty != ChartType::Chartex {
        return Err(Error::with_path(ErrorKind::InvalidLayoutId, path));
    }
    Ok(())
}

pub fn parse_grouping_field(v: Option<&Value>, path: &str) -> Result<Option<ChartGrouping>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => ChartGrouping::parse(s)
            .map(Some)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidChartGrouping, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "grouping".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn reject_grouping_on_other(
    ty: ChartType,
    grouping: Option<ChartGrouping>,
    is3d: bool,
    path: &str,
) -> Result<(), Error> {
    let Some(g) = grouping else {
        return Ok(());
    };
    if !g.allowed_for(ty, is3d) {
        return Err(Error::with_path(ErrorKind::InvalidChartGrouping, path));
    }
    Ok(())
}

pub fn parse_is3d_field(v: Option<&Value>, path: &str) -> Result<Option<bool>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "is3D".into(),
                expected: crate::error::TypeName::Boolean,
            },
            path,
        )),
    }
}

pub fn reject_is3d_on_other(ty: ChartType, is3d: Option<bool>, path: &str) -> Result<(), Error> {
    if is3d.is_some() && !ty.supports_3d() {
        return Err(Error::with_path(ErrorKind::InvalidChartIs3D, path));
    }
    Ok(())
}

pub fn parse_bool_field(v: Option<&Value>, field: &str, path: &str) -> Result<Option<bool>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: crate::error::TypeName::Boolean,
            },
            path,
        )),
    }
}

pub fn parse_scatter_style_field(
    v: Option<&Value>,
    path: &str,
) -> Result<Option<ScatterStyle>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => ScatterStyle::parse(s)
            .map(Some)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidScatterStyle, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "scatterStyle".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn parse_radar_style_field(v: Option<&Value>, path: &str) -> Result<Option<RadarStyle>, Error> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => RadarStyle::parse(s)
            .map(Some)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidRadarStyle, path)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "radarStyle".into(),
                expected: crate::error::TypeName::String,
            },
            path,
        )),
    }
}

pub fn reject_marker_on_other(
    ty: ChartType,
    marker: Option<bool>,
    path: &str,
) -> Result<(), Error> {
    if marker.is_some() && ty != ChartType::Line {
        return Err(Error::with_path(ErrorKind::InvalidChartMarker, path));
    }
    Ok(())
}

pub fn reject_scatter_on_other(
    ty: ChartType,
    style: Option<ScatterStyle>,
    path: &str,
) -> Result<(), Error> {
    if style.is_some() && ty != ChartType::Scatter {
        return Err(Error::with_path(ErrorKind::InvalidScatterStyle, path));
    }
    Ok(())
}

pub fn reject_radar_on_other(
    ty: ChartType,
    style: Option<RadarStyle>,
    path: &str,
) -> Result<(), Error> {
    if style.is_some() && ty != ChartType::Radar {
        return Err(Error::with_path(ErrorKind::InvalidRadarStyle, path));
    }
    Ok(())
}

pub fn reject_bubble3d_on_other(
    ty: ChartType,
    bubble3d: Option<bool>,
    path: &str,
) -> Result<(), Error> {
    if bubble3d.is_some() && ty != ChartType::Bubble {
        return Err(Error::with_path(ErrorKind::InvalidBubble3D, path));
    }
    Ok(())
}

/// `insert` 为真时体积图合法，且缺 `stockKind` 可按系列条数推断。
pub fn parse_chart_extra(
    obj: &Map<String, Value>,
    ty: ChartType,
    series_len: usize,
    prefix: &str,
    insert: bool,
) -> Result<ChartExtra, Error> {
    let stock_raw = parse_stock_kind(obj.get("stockKind"), &format!("{prefix}.stockKind"))?;
    let surface_raw = parse_surface_kind(obj.get("surfaceKind"), &format!("{prefix}.surfaceKind"))?;
    let layout = parse_layout_id_field(obj.get("layoutId"), &format!("{prefix}.layoutId"))?;
    let grouping_raw = parse_grouping_field(obj.get("grouping"), &format!("{prefix}.grouping"))?;
    let is3d_raw = parse_is3d_field(obj.get("is3D"), &format!("{prefix}.is3D"))?;
    let marker_raw = parse_bool_field(obj.get("marker"), "marker", &format!("{prefix}.marker"))?;
    let scatter_raw =
        parse_scatter_style_field(obj.get("scatterStyle"), &format!("{prefix}.scatterStyle"))?;
    let radar_raw =
        parse_radar_style_field(obj.get("radarStyle"), &format!("{prefix}.radarStyle"))?;
    let bubble3d_raw = parse_bool_field(
        obj.get("bubble3D"),
        "bubble3D",
        &format!("{prefix}.bubble3D"),
    )?;
    reject_stock_on_other(ty, stock_raw, &format!("{prefix}.stockKind"))?;
    reject_surface_on_other(ty, surface_raw, &format!("{prefix}.surfaceKind"))?;
    reject_layout_on_other(ty, layout.as_deref(), &format!("{prefix}.layoutId"))?;
    reject_is3d_on_other(ty, is3d_raw, &format!("{prefix}.is3D"))?;
    reject_marker_on_other(ty, marker_raw, &format!("{prefix}.marker"))?;
    reject_scatter_on_other(ty, scatter_raw, &format!("{prefix}.scatterStyle"))?;
    reject_radar_on_other(ty, radar_raw, &format!("{prefix}.radarStyle"))?;
    reject_bubble3d_on_other(ty, bubble3d_raw, &format!("{prefix}.bubble3D"))?;
    let is3d = is3d_raw.unwrap_or(false);
    reject_grouping_on_other(ty, grouping_raw, is3d, &format!("{prefix}.grouping"))?;
    if ty == ChartType::Chartex && !insert {
        return Err(Error::with_path(
            ErrorKind::InvalidChartType,
            format!("{prefix}.type"),
        ));
    }
    if ty == ChartType::Chartex && layout.is_none() {
        return Err(Error::with_path(
            ErrorKind::MissingField {
                field: "layoutId".into(),
            },
            format!("{prefix}.layoutId"),
        ));
    }
    let stock = match (ty, stock_raw) {
        (ChartType::Stock, Some(k)) => k,
        (ChartType::Stock, None) if insert => match series_len {
            3 => StockKind::Hlc,
            4 => StockKind::Ohlc,
            5 => StockKind::Vohlc,
            _ => StockKind::Hlc,
        },
        (ChartType::Stock, None) => StockKind::Hlc,
        _ => StockKind::Hlc,
    };
    let surface = match (ty, surface_raw) {
        (ChartType::Surface, Some(k)) => k,
        (ChartType::Surface, None) => SurfaceKind::Surface3d,
        _ => SurfaceKind::Surface3d,
    };
    let grouping = match (ty, grouping_raw) {
        (_, Some(g)) => g,
        (ChartType::Bar | ChartType::Col, None) => ChartGrouping::Clustered,
        (ChartType::Line | ChartType::Area, None) => ChartGrouping::Standard,
        _ => ChartGrouping::Clustered,
    };
    let marker = match (ty, marker_raw) {
        (ChartType::Line, Some(v)) => v,
        (ChartType::Line, None) => true,
        _ => true,
    };
    let scatter_style = match (ty, scatter_raw) {
        (ChartType::Scatter, Some(v)) => v,
        (ChartType::Scatter, None) => ScatterStyle::Marker,
        _ => ScatterStyle::Marker,
    };
    let radar_style = match (ty, radar_raw) {
        (ChartType::Radar, Some(v)) => v,
        (ChartType::Radar, None) => RadarStyle::Standard,
        _ => RadarStyle::Marker,
    };
    let bubble3d = match (ty, bubble3d_raw) {
        (ChartType::Bubble, Some(v)) => v,
        _ => false,
    };
    Ok(ChartExtra {
        stock,
        stock_given: stock_raw.is_some(),
        surface,
        surface_given: surface_raw.is_some(),
        layout_id: layout,
        grouping,
        grouping_given: grouping_raw.is_some(),
        is3d,
        is3d_given: is3d_raw.is_some(),
        marker,
        marker_given: marker_raw.is_some(),
        scatter_style,
        scatter_style_given: scatter_raw.is_some(),
        radar_style,
        radar_style_given: radar_raw.is_some(),
        bubble3d,
        bubble3d_given: bubble3d_raw.is_some(),
    })
}

pub fn validate_insert_series_len(
    ty: ChartType,
    n: usize,
    extra: &ChartExtra,
    path: &str,
) -> Result<(), Error> {
    if ty.needs_one_series() && n != 1 {
        return Err(Error::with_path(ErrorKind::PieNeedsOneSeries, path));
    }
    if ty.needs_three_series() && n != 3 {
        return Err(Error::with_path(ErrorKind::SurfaceNeedsThreeSeries, path));
    }
    if ty == ChartType::Stock && n != extra.stock.series_len() {
        return Err(Error::with_path(ErrorKind::StockNeedsThreeSeries, path));
    }
    if ty == ChartType::Chartex {
        let Some(layout) = extra.layout_id.as_deref() else {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "layoutId".into(),
                },
                path,
            ));
        };
        if n != chartex::series_len_for(layout) {
            return Err(Error::with_path(ErrorKind::InvalidLayoutId, path));
        }
    }
    Ok(())
}

pub fn wrapper_kind(el: &Element) -> Option<&'static str> {
    match el.local_name() {
        "barChart" | "bar3DChart" => {
            let dir = el
                .child_by_local("barDir")
                .and_then(|d| d.attr_local("val"))
                .unwrap_or("col");
            Some(if dir == "bar" { "bar" } else { "col" })
        }
        "lineChart" | "line3DChart" => Some("line"),
        "pieChart" | "pie3DChart" => Some("pie"),
        "areaChart" | "area3DChart" => Some("area"),
        "scatterChart" => Some("scatter"),
        "doughnutChart" => Some("doughnut"),
        "radarChart" => Some("radar"),
        "bubbleChart" => Some("bubble"),
        "ofPieChart" => Some("ofPie"),
        "stockChart" => Some("stock"),
        "surfaceChart" | "surface3DChart" => Some("surface"),
        _ => None,
    }
}

pub fn chart_title(space: &Element) -> Option<String> {
    let chart = inner_chart(space)?;
    if bool_val(chart.child_by_local("autoTitleDeleted")) {
        return None;
    }
    title_text(chart.child_by_local("title"))
}

pub fn axis_titles(space: &Element, scatter: bool) -> (Option<String>, Option<String>) {
    let Some(plot) = plot_area(space) else {
        return (None, None);
    };
    if scatter {
        let vals: Vec<_> = plot
            .element_children()
            .filter(|c| c.local_name() == "valAx")
            .collect();
        let cat = vals
            .first()
            .and_then(|a| title_text(a.child_by_local("title")));
        let val = vals
            .get(1)
            .and_then(|a| title_text(a.child_by_local("title")));
        (cat, val)
    } else {
        let cat = plot
            .element_children()
            .find(|c| c.local_name() == "catAx")
            .and_then(|a| title_text(a.child_by_local("title")));
        let val = plot
            .element_children()
            .find(|c| c.local_name() == "valAx")
            .and_then(|a| title_text(a.child_by_local("title")));
        (cat, val)
    }
}

pub fn uses_xy_axes(ty: &str) -> bool {
    matches!(ty, "scatter" | "bubble")
}

pub fn flags_json(space: &Element, ty: &str) -> Vec<Value> {
    let mut flags = Vec::new();
    if has_local(space, "trendline") {
        flags.push(json!("trendline"));
    }
    if has_local(space, "errBars") {
        flags.push(json!("errorBars"));
    }
    if has_local(space, "pivotSource") {
        flags.push(json!("pivot"));
    }
    if secondary_axis(space, ty) {
        flags.push(json!("secondaryAxis"));
    }
    flags
}

pub fn legend_json(space: &Element) -> Value {
    let Some(chart) = inner_chart(space) else {
        return json!({ "show": false, "pos": null });
    };
    let Some(leg) = chart.child_by_local("legend") else {
        return json!({ "show": false, "pos": null });
    };
    let pos = leg
        .child_by_local("legendPos")
        .and_then(|p| p.attr_local("val"))
        .filter(|s| matches!(*s, "b" | "t" | "l" | "r" | "tr"));
    json!({ "show": true, "pos": pos })
}

pub fn data_labels_on(space: &Element) -> bool {
    let Some(plot) = plot_area(space) else {
        return false;
    };
    dlbls_on(plot)
}

pub fn reject_restricted(
    space: &Element,
    id: &str,
    i: usize,
    class: ChartRestrict,
) -> Result<(), Error> {
    let ty = inspect_type(space, false);
    let flags = flags_json(space, &ty);
    let hard = matches!(ty.as_str(), "other" | "chartex");
    if hard {
        return Err(Error::with_path(
            ErrorKind::RestrictedChart { id: id.to_string() },
            format!("ops[{i}].id"),
        ));
    }
    if class == ChartRestrict::Data && flags.iter().any(|f| f.as_str() == Some("pivot")) {
        return Err(Error::with_path(
            ErrorKind::RestrictedChart { id: id.to_string() },
            format!("ops[{i}].id"),
        ));
    }
    Ok(())
}

/// 系列名单。`read_cells` 把 `c:f` 原文读成单元格值；读不到则退回 cache / lit。
pub fn series_json<F>(
    chart_id: &str,
    space: &Element,
    refs: bool,
    mut read_cells: F,
) -> Result<Vec<Value>, Error>
where
    F: FnMut(&str) -> Option<Vec<Value>>,
{
    if space.child_by_local("chartData").is_some() {
        return Ok(chartex::series_json(chart_id, space, refs, &mut read_cells));
    }
    let mut out = Vec::new();
    let mut index = 0usize;
    let Some(plot) = plot_area(space) else {
        return Ok(out);
    };
    for wrap in plot.element_children() {
        if !WRAPPERS.contains(&wrap.local_name()) {
            continue;
        }
        let bubble = wrap.local_name() == "bubbleChart";
        let xy = bubble || wrap.local_name() == "scatterChart";
        let (cat_local, val_local) = if xy { ("xVal", "yVal") } else { ("cat", "val") };
        for ser in wrap.element_children() {
            if ser.local_name() != "ser" {
                continue;
            }
            let name_ref = ser.child_by_local("tx").and_then(formula_of);
            let name = match name_ref.as_deref().and_then(&mut read_cells) {
                Some(v) if !v.is_empty() => value_as_name(&v[0]),
                _ => series_name(ser),
            };
            let (cats, cat_ref, cat_stale) = read_pts(ser, cat_local, &mut read_cells);
            let (vals, val_ref, val_stale) = read_pts(ser, val_local, &mut read_cells);
            let mut node = Map::new();
            node.insert("id".into(), json!(format!("{chart_id}/series:{index}")));
            node.insert("index".into(), json!(index));
            node.insert("name".into(), json!(name));
            if refs {
                node.insert("nameRef".into(), json!(name_ref));
            }
            node.insert("categories".into(), json!(cats));
            if refs {
                node.insert("catRef".into(), json!(cat_ref));
            }
            node.insert("values".into(), json!(vals));
            if refs {
                node.insert("valRef".into(), json!(val_ref));
            }
            let mut stale = cat_stale || val_stale;
            if bubble {
                let (sizes, size_ref, size_stale) = read_pts(ser, "bubbleSize", &mut read_cells);
                node.insert("sizes".into(), json!(sizes));
                if refs {
                    node.insert("sizeRef".into(), json!(size_ref));
                }
                stale |= size_stale;
            }
            series_decor::attach_series_extras(&mut node, space, ser, chart_id, index);
            if let Some(k) = wrapper_kind(wrap) {
                let chart_ty = inspect_type(space, false);
                if chart_ty == "combo" || (chart_ty == "stock" && is_volume_stock(space)) {
                    node.insert("type".into(), json!(k));
                }
                if chart_ty == "combo" {
                    if let Some(g) = wrap
                        .child_by_local("grouping")
                        .and_then(|e| e.attr_local("val"))
                    {
                        if matches!(k, "bar" | "col" | "line" | "area") {
                            node.insert("grouping".into(), json!(g));
                        }
                    }
                }
            }
            if stale {
                node.insert("cacheStale".into(), json!(true));
            }
            out.push(Value::Object(node));
            index += 1;
        }
    }
    Ok(out)
}

fn read_pts<F>(ser: &Element, local: &str, read_cells: &mut F) -> (Vec<Value>, Option<String>, bool)
where
    F: FnMut(&str) -> Option<Vec<Value>>,
{
    let Some(el) = ser.child_by_local(local) else {
        return (Vec::new(), None, false);
    };
    let cache = cache_values(el);
    let formula = formula_of(el);
    let cells = formula.as_deref().and_then(read_cells);
    let (vals, stale) = match (cache, cells) {
        (Some(c), Some(e)) => {
            let stale = !values_equal(&c, &e);
            (e, stale)
        }
        (None, Some(e)) => (e, false),
        (Some(c), None) => (c, false),
        (None, None) => (Vec::new(), false),
    };
    (vals, formula, stale)
}

pub fn cache_values(el: &Element) -> Option<Vec<Value>> {
    let cache = find_desc(el, "numCache")
        .or_else(|| find_desc(el, "strCache"))
        .or_else(|| find_desc(el, "numLit"))
        .or_else(|| find_desc(el, "strLit"))?;
    let mut pts: Vec<(u32, String)> = Vec::new();
    for pt in descendants_local(cache, "pt") {
        let idx = pt
            .attr_local("idx")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let v = pt
            .child_by_local("v")
            .map(|e| e.text_content())
            .unwrap_or_default();
        pts.push((idx, v));
    }
    if pts.is_empty() {
        return Some(Vec::new());
    }
    pts.sort_by_key(|(i, _)| *i);
    Some(to_json_array(
        pts.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    ))
}

pub fn formula_of(el: &Element) -> Option<String> {
    find_desc(el, "f").map(|f| f.text_content())
}

pub fn external_data_rid(space: &Element) -> Option<String> {
    let direct = space.child_by_local("externalData");
    let nested = space
        .child_by_local("chartData")
        .and_then(|d| d.child_by_local("externalData"));
    direct
        .or(nested)
        .and_then(|e| e.attr_local("id"))
        .map(str::to_string)
}

pub fn series_name(ser: &Element) -> Option<String> {
    let tx = ser.child_by_local("tx")?;
    if let Some(v) = tx.child_by_local("v") {
        let s = v.text_content();
        return if s.is_empty() { None } else { Some(s) };
    }
    if let Some(cache) = find_desc(tx, "strCache").or_else(|| find_desc(tx, "numCache")) {
        if let Some(pt) = descendants_local(cache, "pt").next() {
            let s = pt
                .child_by_local("v")
                .map(|e| e.text_content())
                .unwrap_or_default();
            return if s.is_empty() { None } else { Some(s) };
        }
    }
    None
}

/// 只认连续 A1。命名区域、三维引用、不连续区域返回 `None`。
pub fn parse_a1_formula(f: &str) -> Option<A1Ref> {
    let mut s = f.trim().trim_start_matches('=').trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('[') {
        s = rest.split_once(']')?.1.trim_start_matches('!').trim();
    }
    if has_unquoted(s, ',') {
        return None;
    }
    let (sheet, range) = if let Some(rest) = s.strip_prefix('\'') {
        let end = rest.find('\'')?;
        let sheet = rest[..end].replace("''", "'");
        let after = rest[end + 1..].trim();
        if after.starts_with(':') {
            return None;
        }
        let range = after.trim_start_matches('!').trim();
        (Some(sheet), range)
    } else if let Some((a, b)) = s.split_once('!') {
        if a.contains(':') {
            return None;
        }
        (Some(a.to_string()), b.trim())
    } else {
        (None, s)
    };
    if range.contains('[') || range.contains(' ') {
        return None;
    }
    let (start, end) = a1::parse_range(&range.replace('$', "")).ok()?;
    Some(A1Ref { sheet, start, end })
}

pub fn parse_defined_names(wb: &Element) -> Vec<DefinedName> {
    let Some(dns) = wb.child_by_local("definedNames") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for el in dns.element_children() {
        if el.local_name() != "definedName" {
            continue;
        }
        let Some(name) = el.attr_local("name").filter(|s| !s.is_empty()) else {
            continue;
        };
        let formula = el.text_content();
        if formula.trim().is_empty() {
            continue;
        }
        let local_sheet = el
            .attr_local("localSheetId")
            .and_then(|s| s.parse::<u32>().ok());
        out.push(DefinedName {
            name: name.to_string(),
            local_sheet,
            formula,
        });
    }
    out
}

pub fn resolve_chart_formula(
    f: &str,
    names: &[DefinedName],
    sheets: &[String],
    default_sheet: &str,
) -> Option<FormulaTarget> {
    if let Some(a) = parse_a1_formula(f) {
        return Some(FormulaTarget::DirectA1(a));
    }
    if let Some(parts) = parse_union_a1(f) {
        return Some(FormulaTarget::Union(parts));
    }
    lookup_defined_name(f, names, sheets, default_sheet)
}

fn parse_union_a1(f: &str) -> Option<Vec<A1Ref>> {
    let s = f.trim().trim_start_matches('=').trim();
    if !has_unquoted(s, ',') {
        return None;
    }
    let mut out = Vec::new();
    for part in split_unquoted(s, ',') {
        out.push(parse_a1_formula(part.trim())?);
    }
    if out.len() < 2 {
        None
    } else {
        Some(out)
    }
}

fn split_unquoted(s: &str, ch: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_q = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        if c == '\'' {
            in_q = !in_q;
        } else if c == ch && !in_q {
            out.push(&s[start..i]);
            start = i + c.len_utf8();
        }
    }
    out.push(&s[start..]);
    out
}

fn lookup_defined_name(
    f: &str,
    names: &[DefinedName],
    sheets: &[String],
    default_sheet: &str,
) -> Option<FormulaTarget> {
    let s = f.trim().trim_start_matches('=').trim();
    if s.is_empty() || s.contains('(') || s.contains('+') || s.contains('*') || s.contains('/') {
        return None;
    }
    let (sheet_hint, name) = split_name_ref(s)?;
    if sheet_hint.as_ref().is_some_and(|n| n.contains(':')) {
        return None;
    }
    let sheet_idx = sheet_hint.as_ref().and_then(|n| {
        sheets
            .iter()
            .position(|s| s.eq_ignore_ascii_case(n))
            .map(|i| i as u32)
    });
    let default_idx = sheets
        .iter()
        .position(|s| s.eq_ignore_ascii_case(default_sheet))
        .map(|i| i as u32);
    let matches: Vec<&DefinedName> = names
        .iter()
        .filter(|n| n.name.eq_ignore_ascii_case(&name))
        .collect();
    let prefer = sheet_idx.or(if sheet_hint.is_none() {
        default_idx
    } else {
        None
    });
    let picked = if let Some(idx) = prefer {
        matches
            .iter()
            .copied()
            .find(|n| n.local_sheet == Some(idx))
            .or_else(|| matches.iter().copied().find(|n| n.local_sheet.is_none()))
    } else {
        matches.iter().copied().find(|n| n.local_sheet.is_none())
    }?;
    if let Some(a) = parse_a1_formula(&picked.formula) {
        Some(FormulaTarget::NamedA1(a))
    } else {
        parse_union_a1(&picked.formula).map(FormulaTarget::Union)
    }
}

fn split_name_ref(s: &str) -> Option<(Option<String>, String)> {
    if has_unquoted(s, ',') {
        return None;
    }
    if let Some(rest) = s.strip_prefix('\'') {
        let end = rest.find('\'')?;
        let sheet = rest[..end].replace("''", "'");
        let after = rest[end + 1..].trim();
        if after.starts_with(':') {
            return None;
        }
        let name = after.trim_start_matches('!').trim();
        if name.is_empty() || name.contains(':') || name.contains(' ') {
            return None;
        }
        return Some((Some(sheet), name.to_string()));
    }
    if let Some((a, b)) = s.split_once('!') {
        if a.contains(':') {
            return None;
        }
        let name = b.trim();
        if name.is_empty() || name.contains(':') || name.contains(' ') {
            return None;
        }
        return Some((Some(a.to_string()), name.to_string()));
    }
    if s.contains(':') || s.contains(' ') {
        return None;
    }
    Some((None, s.to_string()))
}

pub fn format_a1_formula(sheet: &str, start: CellRef, end: CellRef) -> String {
    let a = format_abs(start);
    let b = format_abs(end);
    format!("{}!{a}:{b}", quote_sheet(sheet))
}

pub fn format_a1_cell(sheet: &str, cell: CellRef) -> String {
    format!("{}!{}", quote_sheet(sheet), format_abs(cell))
}

pub fn quote_sheet(name: &str) -> String {
    let simple = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if simple {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

fn format_abs(c: CellRef) -> String {
    format!("${}${}", a1::col_to_letters(c.col), c.row)
}

pub fn resize_a1(refer: &A1Ref, n: usize) -> A1Ref {
    let len = n.max(1) as u32;
    let mut end = refer.end;
    if refer.start.col == refer.end.col {
        end.row = refer.start.row + len - 1;
    } else if refer.start.row == refer.end.row {
        end.col = refer.start.col + len - 1;
    }
    A1Ref {
        sheet: refer.sheet.clone(),
        start: refer.start,
        end,
    }
}

pub fn walk_a1(refer: &A1Ref) -> Vec<CellRef> {
    let mut out = Vec::new();
    if refer.start.col == refer.end.col {
        for row in refer.start.row..=refer.end.row {
            out.push(CellRef {
                col: refer.start.col,
                row,
            });
        }
    } else if refer.start.row == refer.end.row {
        for col in refer.start.col..=refer.end.col {
            out.push(CellRef {
                col,
                row: refer.start.row,
            });
        }
    } else {
        for row in refer.start.row..=refer.end.row {
            for col in refer.start.col..=refer.end.col {
                out.push(CellRef { col, row });
            }
        }
    }
    out
}

pub fn inner_chart(space: &Element) -> Option<&Element> {
    space.child_by_local("chart")
}

pub fn inner_chart_mut(space: &mut Element) -> Option<&mut Element> {
    space.child_by_local_mut("chart")
}

pub fn plot_area(space: &Element) -> Option<&Element> {
    inner_chart(space)?.child_by_local("plotArea")
}

pub fn plot_area_mut(space: &mut Element) -> Option<&mut Element> {
    inner_chart_mut(space)?.child_by_local_mut("plotArea")
}

pub fn pin_space(root: &mut Element) {
    let Some(plot) = plot_area_mut(root) else {
        return;
    };
    let ser_attr = crate::xml::pin_attr("ser");
    let mut si = 0usize;
    for wrap in plot.element_children_mut() {
        if !WRAPPERS.contains(&wrap.local_name()) {
            continue;
        }
        for ser in wrap.element_children_mut() {
            if ser.local_name() != "ser" {
                continue;
            }
            if ser.attr(&ser_attr).is_none() {
                ser.set_attr(&ser_attr, si.to_string());
            }
            si += 1;
            pin_named(ser, "trendline", "trendline");
            pin_named(ser, "errBars", "errBars");
        }
    }
}

fn pin_named(parent: &mut Element, local: &str, family: &str) {
    let attr = crate::xml::pin_attr(family);
    let mut n = 0usize;
    for child in parent.element_children_mut() {
        if child.local_name() != local {
            continue;
        }
        n += 1;
        if child.attr(&attr).is_none() {
            child.set_attr(&attr, n.to_string());
        }
    }
}

pub fn series_count(space: &Element) -> usize {
    collect_sers(space).len()
}

pub fn collect_sers(space: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    if let Some(plot) = plot_area(space) {
        for w in plot.element_children() {
            if WRAPPERS.contains(&w.local_name()) {
                for c in w.element_children() {
                    if c.local_name() == "ser" {
                        out.push(c);
                    }
                }
            }
        }
    }
    out
}

pub fn with_ser_mut<R>(
    space: &mut Element,
    index: usize,
    f: impl FnOnce(&mut Element) -> R,
) -> Option<R> {
    let mut seen = 0usize;
    let plot = plot_area_mut(space)?;
    for w in plot.element_children_mut() {
        if !WRAPPERS.contains(&w.local_name()) {
            continue;
        }
        for c in w.element_children_mut() {
            if c.local_name() == "ser" {
                if crate::xml::pin_matches(c, &crate::xml::pin_attr("ser"), index, seen) {
                    return Some(f(c));
                }
                seen += 1;
            }
        }
    }
    None
}

pub fn set_series_name(ser: &mut Element, name: &str) {
    if ser.child_by_local("tx").is_none() {
        ser.children.insert(
            2.min(ser.children.len()),
            Node::Element(Element::new("c:tx")),
        );
    }
    let Some(tx) = ser.child_by_local_mut("tx") else {
        return;
    };
    if let Some(f) = formula_of(tx) {
        let xml = format!(
            r#"<c:tx xmlns:c="{CHART_NS}">{}</c:tx>"#,
            str_ref(&f, &[json!(name)])
        );
        if let Ok(doc) = xml::parse(xml.as_bytes()) {
            *tx = doc.take_root();
        }
        return;
    }
    tx.children.clear();
    tx.push_element(Element::new("c:v").with_text(name));
}

pub fn set_pts(ser: &mut Element, local: &str, values: &[Value], formula: Option<&str>) {
    let tag = format!("c:{local}");
    let existing_f = ser.child_by_local(local).and_then(formula_of);
    let f = formula
        .map(str::to_string)
        .or(existing_f)
        .unwrap_or_else(|| default_formula(local, values.len()));
    let xml = format!(
        r#"<{tag} xmlns:c="{CHART_NS}">{}</{tag}>"#,
        str_or_num_ref(&f, values)
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        if let Some(old) = ser
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.local_name() == local))
        {
            ser.children[old] = Node::Element(doc.take_root());
        } else {
            ser.push_element(doc.take_root());
        }
    }
}

pub fn remove_series_at(space: &mut Element, index: usize) {
    let mut seen = 0usize;
    if let Some(plot) = plot_area_mut(space) {
        for w in plot.element_children_mut() {
            if !WRAPPERS.contains(&w.local_name()) {
                continue;
            }
            let mut i = 0;
            while i < w.children.len() {
                if matches!(&w.children[i], Node::Element(e) if e.local_name() == "ser") {
                    let hit = matches!(&w.children[i], Node::Element(e) if crate::xml::pin_matches(e, &crate::xml::pin_attr("ser"), index, seen));
                    if hit {
                        w.children.remove(i);
                        return;
                    }
                    seen += 1;
                }
                i += 1;
            }
        }
    }
}

pub fn set_chart_title(space: &mut Element, title: &str) {
    let Some(chart) = inner_chart_mut(space) else {
        return;
    };
    chart.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "title" && e.local_name() != "autoTitleDeleted",
        _ => true,
    });
    if title.is_empty() {
        chart.children.insert(
            0,
            Node::Element(Element::new("c:autoTitleDeleted").with_attr("val", "1")),
        );
        return;
    }
    let xml = format!(
        r#"<c:chart xmlns:c="{CHART_NS}" xmlns:a="{A_NS}">{}<c:autoTitleDeleted val="0"/></c:chart>"#,
        title_el(title)
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let mut root = doc.take_root();
        let nodes = std::mem::take(&mut root.children);
        for n in nodes.into_iter().rev() {
            chart.children.insert(0, n);
        }
    }
}

pub fn set_axis_title(space: &mut Element, axis: &str, title: &str, i: usize) -> Result<(), Error> {
    let scatter = uses_xy_axes(&inspect_type(space, false));
    let plot = plot_area_mut(space)
        .ok_or_else(|| Error::with_path(ErrorKind::InvalidChartAxis, format!("ops[{i}].axis")))?;
    let mut idxs = Vec::new();
    for (i, n) in plot.children.iter().enumerate() {
        if let Node::Element(e) = n {
            idxs.push((i, e.local_name().to_string()));
        }
    }
    let target_i = if scatter {
        let vals: Vec<_> = idxs
            .iter()
            .filter(|(_, n)| n == "valAx")
            .map(|(i, _)| *i)
            .collect();
        match axis {
            "cat" => vals.first().copied(),
            "val" => vals.get(1).copied(),
            _ => None,
        }
    } else {
        match axis {
            "cat" => idxs.iter().find(|(_, n)| n == "catAx").map(|(i, _)| *i),
            "val" => idxs.iter().find(|(_, n)| n == "valAx").map(|(i, _)| *i),
            _ => None,
        }
    };
    let Some(idx) = target_i else {
        return Err(Error::with_path(
            ErrorKind::InvalidChartAxis,
            format!("ops[{i}].axis"),
        ));
    };
    let Node::Element(ax) = &mut plot.children[idx] else {
        return Err(Error::with_path(
            ErrorKind::InvalidChartAxis,
            format!("ops[{i}].axis"),
        ));
    };
    ax.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "title",
        _ => true,
    });
    if !title.is_empty() {
        let xml = format!(
            r#"<c:ax xmlns:c="{CHART_NS}" xmlns:a="{A_NS}">{}</c:ax>"#,
            title_el(title)
        );
        if let Ok(doc) = xml::parse(xml.as_bytes()) {
            let mut root = doc.take_root();
            if let Some(Node::Element(t)) = root.take_children().into_iter().next() {
                ax.children
                    .insert(1.min(ax.children.len()), Node::Element(t));
            }
        }
    }
    Ok(())
}

pub fn set_legend(space: &mut Element, show: bool, pos: Option<&str>) {
    let Some(chart) = inner_chart_mut(space) else {
        return;
    };
    if !show {
        chart.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "legend",
            _ => true,
        });
        return;
    }
    let pos = pos.map(str::to_string).unwrap_or_else(|| {
        chart
            .child_by_local("legend")
            .and_then(|l| l.child_by_local("legendPos"))
            .and_then(|p| p.attr_local("val"))
            .unwrap_or("r")
            .to_string()
    });
    chart.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "legend",
        _ => true,
    });
    let mut legend = Element::new("c:legend");
    legend.push_element(Element::new("c:legendPos").with_attr("val", &pos));
    legend.push_element(Element::new("c:overlay").with_attr("val", "0"));
    let insert_at = chart
        .children
        .iter()
        .position(|n| matches!(n, Node::Element(e) if e.local_name() == "plotVisOnly"))
        .unwrap_or(chart.children.len());
    chart.children.insert(insert_at, Node::Element(legend));
}

pub fn set_data_labels(space: &mut Element, show: bool) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    if show {
        for w in plot.element_children_mut() {
            if WRAPPERS.contains(&w.local_name()) {
                w.children.retain(|n| match n {
                    Node::Element(e) => e.local_name() != "dLbls",
                    _ => true,
                });
                let mut d = Element::new("c:dLbls");
                d.push_element(Element::new("c:showLegendKey").with_attr("val", "0"));
                d.push_element(Element::new("c:showVal").with_attr("val", "1"));
                d.push_element(Element::new("c:showCatName").with_attr("val", "0"));
                d.push_element(Element::new("c:showSerName").with_attr("val", "0"));
                d.push_element(Element::new("c:showPercent").with_attr("val", "0"));
                let at = w
                    .children
                    .iter()
                    .position(|n| matches!(n, Node::Element(e) if e.local_name() == "axId"))
                    .unwrap_or(w.children.len());
                w.children.insert(at, Node::Element(d));
            }
        }
    } else {
        strip_dlbls(plot);
    }
}

pub fn convert_type(
    space: &mut Element,
    target: ChartType,
    of_pie_type: Option<&str>,
    extra: &ChartExtra,
    i: usize,
) -> Result<(), Error> {
    if matches!(target, ChartType::Combo | ChartType::Chartex) {
        return Err(Error::with_path(
            ErrorKind::InvalidChartType,
            format!("ops[{i}].type"),
        ));
    }
    reject_of_pie_on_other(target, of_pie_type, &format!("ops[{i}].ofPieType"))?;
    let current = inspect_type(space, false);
    if matches!(current.as_str(), "other" | "chartex") {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    if current == "combo" && target == ChartType::Stock {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    let of_pie = resolve_of_pie_for_convert(space, target, of_pie_type, &current);
    if target == ChartType::Surface && series_count(space) != 3 {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    let stock_kind = if extra.stock_given {
        extra.stock
    } else if series_count(space) == 4 {
        StockKind::Ohlc
    } else {
        StockKind::Hlc
    };
    if target == ChartType::Stock && series_count(space) != stock_kind.series_len() {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    if current == target.as_str() {
        if matches!(target, ChartType::Bar | ChartType::Col) {
            set_bar_dir(space, target);
            set_bar_layout(space, target);
        }
        if matches!(
            target,
            ChartType::Bar | ChartType::Col | ChartType::Line | ChartType::Area
        ) && extra.grouping_given
        {
            apply_grouping(space, target, extra.grouping);
        }
        if target.supports_3d() {
            if extra.is3d_given {
                apply_is3d(space, target, extra.is3d, extra.grouping);
            } else if extra.grouping_given {
                let cur = inspect_is3d(space).unwrap_or(false);
                if cur {
                    apply_is3d(space, target, true, extra.grouping);
                }
            }
        }
        if target == ChartType::OfPie {
            set_of_pie_type(space, &of_pie);
        }
        if target == ChartType::Surface && extra.surface_given {
            apply_surface_kind(space, extra.surface);
        }
        if target == ChartType::Stock && extra.stock_given {
            if extra.stock.is_volume() {
                rebuild_as_volume_stock(space, extra.stock, i)?;
            } else if is_volume_stock(space) {
                rebuild_as_plain_stock(space, extra.stock)?;
            } else {
                apply_stock_kind(space, extra.stock);
            }
        }
        apply_style_params(space, target, extra, false);
        return Ok(());
    }
    if matches!(current.as_str(), "bar" | "col")
        && matches!(target, ChartType::Bar | ChartType::Col)
    {
        set_bar_dir(space, target);
        set_bar_layout(space, target);
        if extra.grouping_given {
            apply_grouping(space, target, extra.grouping);
        }
        if extra.is3d_given {
            apply_is3d(space, target, extra.is3d, extra.grouping);
        } else if extra.grouping_given {
            let cur = inspect_is3d(space).unwrap_or(false);
            if cur {
                apply_is3d(space, target, true, extra.grouping);
            }
        }
        return Ok(());
    }
    if target.needs_one_series() && series_count(space) != 1 {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    if target == ChartType::Stock && stock_kind.is_volume() {
        rebuild_as_volume_stock(space, stock_kind, i)?;
        return Ok(());
    }
    if target == ChartType::Stock && is_volume_stock(space) && !stock_kind.is_volume() {
        rebuild_as_plain_stock(space, stock_kind)?;
        return Ok(());
    }
    let from_xy = uses_xy_axes(&current) || (current == "combo" && any_ser_xy(space));
    let to_xy = target.is_xy();
    if to_xy && !from_xy && !all_sers_have_cat_val(space) {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    if from_xy && !to_xy && current != "combo" && !all_sers_have_xy(space) {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    if current == "combo" && to_xy && !all_sers_have_cat_or_xy(space) {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    {
        let Some(plot) = plot_area_mut(space) else {
            return Err(Error::with_path(
                ErrorKind::ChartTypeNotConvertible,
                format!("ops[{i}].type"),
            ));
        };
        let (insert_at, mut sers, mut ax_ids) = extract_wrapper_sers(plot);
        let need3 =
            target == ChartType::Surface || needs_ser_ax(target, extra.is3d, extra.grouping);
        if need3 && ax_ids.len() < 3 {
            if ax_ids.is_empty() {
                ax_ids.push("1".into());
            }
            if ax_ids.len() == 1 {
                ax_ids.push("2".into());
            }
            ax_ids.push("3".into());
        }
        for ser in &mut sers {
            reshape_ser(ser, target);
        }
        let wrap = build_type_wrapper(
            target,
            extra.surface,
            stock_kind,
            extra.grouping,
            extra.is3d,
            extra.scatter_style,
            extra.radar_style,
            sers,
            &ax_ids,
            &of_pie,
        );
        let at = insert_at.unwrap_or(plot.children.len());
        plot.children.insert(at, Node::Element(wrap));
    }
    retarget_axes(space, target, from_xy);
    if target == ChartType::Surface {
        apply_surface_kind(space, extra.surface);
    }
    if target == ChartType::Stock {
        apply_stock_kind(space, stock_kind);
    }
    if matches!(
        target,
        ChartType::Bar | ChartType::Col | ChartType::Line | ChartType::Area
    ) {
        apply_grouping(space, target, extra.grouping);
    }
    if target.supports_3d() {
        apply_is3d(space, target, extra.is3d, extra.grouping);
    } else {
        strip_chart_3d_extras(space);
    }
    apply_style_params(space, target, extra, true);
    Ok(())
}

fn rebuild_as_volume_stock(space: &mut Element, kind: StockKind, i: usize) -> Result<(), Error> {
    if series_count(space) != kind.series_len() {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    let Some(plot) = plot_area_mut(space) else {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    };
    let (insert_at, mut sers, ax_ids) = extract_wrapper_sers(plot);
    if sers.is_empty() {
        return Err(Error::with_path(
            ErrorKind::ChartTypeNotConvertible,
            format!("ops[{i}].type"),
        ));
    }
    let vol = sers.remove(0);
    let a = ax_ids.first().map(String::as_str).unwrap_or("1");
    let b = ax_ids.get(1).map(String::as_str).unwrap_or("2");
    let mut bar = Element::new("c:barChart");
    bar.push_element(Element::new("c:barDir").with_attr("val", "col"));
    bar.push_element(Element::new("c:grouping").with_attr("val", "clustered"));
    bar.push_element(Element::new("c:varyColors").with_attr("val", "0"));
    bar.push_element(vol);
    bar.push_element(Element::new("c:gapWidth").with_attr("val", "150"));
    bar.push_element(Element::new("c:axId").with_attr("val", a));
    bar.push_element(Element::new("c:axId").with_attr("val", b));
    let mut stock = Element::new("c:stockChart");
    for ser in sers {
        stock.push_element(ser);
    }
    stock.push_element(Element::new("c:hiLowLines"));
    if kind == StockKind::Vohlc {
        stock.push_element(up_down_bars_el());
    }
    stock.push_element(Element::new("c:axId").with_attr("val", a));
    stock.push_element(Element::new("c:axId").with_attr("val", b));
    let at = insert_at.unwrap_or(plot.children.len());
    plot.children.insert(at, Node::Element(bar));
    plot.children.insert(at + 1, Node::Element(stock));
    strip_chart_3d_extras(space);
    Ok(())
}

fn rebuild_as_plain_stock(space: &mut Element, kind: StockKind) -> Result<(), Error> {
    let Some(plot) = plot_area_mut(space) else {
        return Ok(());
    };
    let (insert_at, sers, ax_ids) = extract_wrapper_sers(plot);
    let mut wrap = Element::new("c:stockChart");
    for ser in sers {
        wrap.push_element(ser);
    }
    wrap.push_element(Element::new("c:hiLowLines"));
    if kind == StockKind::Ohlc {
        wrap.push_element(up_down_bars_el());
    }
    let a = ax_ids.first().map(String::as_str).unwrap_or("1");
    let b = ax_ids.get(1).map(String::as_str).unwrap_or("2");
    wrap.push_element(Element::new("c:axId").with_attr("val", a));
    wrap.push_element(Element::new("c:axId").with_attr("val", b));
    let at = insert_at.unwrap_or(plot.children.len());
    plot.children.insert(at, Node::Element(wrap));
    Ok(())
}
fn apply_stock_kind(space: &mut Element, kind: StockKind) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if w.local_name() != "stockChart" {
            continue;
        }
        let has = w.child_by_local("upDownBars").is_some();
        if kind == StockKind::Ohlc && !has {
            w.push_element(up_down_bars_el());
        }
        if kind == StockKind::Hlc && has {
            w.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "upDownBars",
                _ => true,
            });
        }
    }
}

fn up_down_bars_el() -> Element {
    let mut el = Element::new("c:upDownBars");
    el.push_element(Element::new("c:gapWidth").with_attr("val", "150"));
    el.push_element(Element::new("c:upBars"));
    el.push_element(Element::new("c:downBars"));
    el
}

fn apply_surface_kind(space: &mut Element, kind: SurfaceKind) {
    let wf = if kind.wireframe() { "1" } else { "0" };
    if let Some(plot) = plot_area_mut(space) {
        for w in plot.element_children_mut() {
            if matches!(w.local_name(), "surfaceChart" | "surface3DChart") {
                w.name = format!("c:{}", kind.wrapper());
                if let Some(el) = w.child_by_local_mut("wireframe") {
                    el.set_attr("val", wf);
                } else {
                    w.children.insert(
                        0,
                        Node::Element(Element::new("c:wireframe").with_attr("val", wf)),
                    );
                }
            }
        }
    }
    set_surface_view3d(space, kind);
}

fn set_surface_view3d(space: &mut Element, kind: SurfaceKind) {
    let Some(chart) = inner_chart_mut(space) else {
        return;
    };
    let xml = if kind.is_contour() {
        r#"<c:view3D xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:rotX val="90"/><c:rotY val="0"/><c:rAngAx val="0"/><c:perspective val="0"/></c:view3D>"#
    } else {
        r#"<c:view3D xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D>"#
    };
    chart.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "view3D",
        _ => true,
    });
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let at = chart
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.local_name() == "plotArea"))
            .unwrap_or(chart.children.len());
        chart.children.insert(at, Node::Element(doc.take_root()));
    }
}

fn resolve_of_pie_for_convert(
    space: &Element,
    target: ChartType,
    given: Option<&str>,
    current: &str,
) -> String {
    if target != ChartType::OfPie {
        return "pie".into();
    }
    if let Some(s) = given {
        return s.to_string();
    }
    if current == "ofPie" {
        return inspect_of_pie_type(space).unwrap_or_else(|| "pie".into());
    }
    "pie".into()
}

fn set_of_pie_type(space: &mut Element, of_pie: &str) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if w.local_name() == "ofPieChart" {
            if let Some(el) = w.child_by_local_mut("ofPieType") {
                el.set_attr("val", of_pie);
            } else {
                w.children.insert(
                    0,
                    Node::Element(Element::new("c:ofPieType").with_attr("val", of_pie)),
                );
            }
        }
    }
}

pub fn last_series_type(space: &Element) -> Option<ChartType> {
    let plot = plot_area(space)?;
    let mut last = None;
    for wrap in plot.element_children() {
        if !WRAPPERS.contains(&wrap.local_name()) {
            continue;
        }
        let ty = wrapper_kind(wrap).and_then(ChartType::parse);
        for c in wrap.element_children() {
            if c.local_name() == "ser" {
                last = ty;
            }
        }
    }
    last
}

pub fn unused_idx(space: &Element) -> u32 {
    let mut used: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for ser in collect_sers(space) {
        if let Some(v) = ser
            .child_by_local("idx")
            .and_then(|e| e.attr_local("val"))
            .and_then(|s| s.parse().ok())
        {
            used.insert(v);
        }
    }
    (0..).find(|n| !used.contains(n)).unwrap_or(0)
}

pub fn insert_ser(space: &mut Element, ser_el: Element, series_type: Option<ChartType>) {
    let want = series_type.or_else(|| last_series_type(space));
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    let target_i = want.and_then(|ty| {
        plot.element_children().enumerate().find_map(|(i, w)| {
            if !WRAPPERS.contains(&w.local_name()) {
                return None;
            }
            if wrapper_kind(w) == Some(ty.as_str()) {
                Some(i)
            } else {
                None
            }
        })
    });
    if let Some(i) = target_i {
        if let Node::Element(w) = &mut plot.children[i] {
            push_ser_into_wrapper(w, ser_el);
            return;
        }
    }
    if let Some(ty) = series_type {
        let ax_ids: Vec<String> = plot
            .element_children()
            .find(|c| WRAPPERS.contains(&c.local_name()))
            .map(|w| {
                w.element_children()
                    .filter(|c| c.local_name() == "axId")
                    .filter_map(|c| c.attr_local("val").map(str::to_string))
                    .take(2)
                    .collect()
            })
            .unwrap_or_default();
        let mut w = Element::new(format!("c:{}", ty.wrapper()));
        for p in wrapper_prefix_els(
            ty,
            "pie",
            ChartGrouping::default_for(ty).unwrap_or(ChartGrouping::Clustered),
        ) {
            w.push_element(p);
        }
        w.push_element(ser_el);
        if !ty.no_axes() {
            let a = ax_ids.first().map(String::as_str).unwrap_or("1");
            let b = ax_ids.get(1).map(String::as_str).unwrap_or("2");
            w.push_element(Element::new("c:axId").with_attr("val", a));
            w.push_element(Element::new("c:axId").with_attr("val", b));
            if ty == ChartType::Surface {
                w.push_element(Element::new("c:axId").with_attr("val", "3"));
            }
        }
        for s in wrapper_suffix_els(ty) {
            w.push_element(s);
        }
        let at = plot
            .children
            .iter()
            .position(|n| {
                matches!(n, Node::Element(e) if matches!(e.local_name(), "catAx" | "valAx" | "dateAx" | "serAx"))
            })
            .unwrap_or(plot.children.len());
        plot.children.insert(at, Node::Element(w));
        return;
    }
    if let Some(w) = plot
        .element_children_mut()
        .find(|c| WRAPPERS.contains(&c.local_name()))
    {
        push_ser_into_wrapper(w, ser_el);
    }
}

pub fn parse_ser_xml(xml: &str) -> Result<Element, Error> {
    let wrapped = format!(r#"<c:root xmlns:c="{CHART_NS}">{xml}</c:root>"#);
    let doc = xml::parse(wrapped.as_bytes())?;
    let mut root = doc.take_root();
    root.take_children()
        .into_iter()
        .find_map(|n| match n {
            Node::Element(e) if e.local_name() == "ser" => Some(e),
            _ => None,
        })
        .ok_or_else(|| {
            Error::new(ErrorKind::XmlMissing {
                parent: "addChartSeries".into(),
                child: "c:ser".into(),
            })
        })
}

pub fn shared_categories(series: &[NewSeries]) -> Vec<Value> {
    if let Some(s) = series.iter().find_map(|s| s.categories.as_ref()) {
        return s.clone();
    }
    let n = series.first().map(|s| s.values.len()).unwrap_or(0);
    (1..=n).map(|i| json!(i.to_string())).collect()
}

pub fn normalize_insert_series(ty: ChartType, series: &[NewSeries]) -> Vec<NewSeries> {
    series
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if ty == ChartType::Bubble && s.sizes.is_none() {
                s.sizes = Some(ones(s.values.len()));
            }
            s
        })
        .collect()
}

pub fn ones(n: usize) -> Vec<Value> {
    (0..n).map(|_| json!(1)).collect()
}

pub fn build_chart_xml(
    ty: ChartType,
    title: Option<&str>,
    series: &[NewSeries],
    cats: &[Value],
    sheet: &str,
    origin: CellRef,
    include_external_data: bool,
    of_pie_type: Option<&str>,
    extra: &ChartExtra,
) -> String {
    if ty == ChartType::Chartex {
        return chartex::build(
            extra.layout_id.as_deref().unwrap_or("funnel"),
            title,
            series,
            cats,
            sheet,
            origin,
            true,
            include_external_data,
        );
    }
    if ty == ChartType::Combo {
        return build_combo_chart_xml(title, series, cats, sheet, origin, include_external_data);
    }
    if ty == ChartType::Stock && extra.stock.is_volume() {
        return build_volume_stock_xml(
            title,
            series,
            cats,
            sheet,
            origin,
            include_external_data,
            extra.stock == StockKind::Vohlc,
        );
    }
    let xy = ty.is_xy();
    let mut sers = String::new();
    for (i, ser) in series.iter().enumerate() {
        let (val_col, size_col) = if ty == ChartType::Bubble {
            (
                origin.col + (i as u32) * 2 + 1,
                Some(origin.col + (i as u32) * 2 + 2),
            )
        } else {
            (origin.col + (i as u32) + 1, None)
        };
        let name = ser.name.clone().unwrap_or_else(|| format!("系列{}", i + 1));
        let cat_end = CellRef {
            col: origin.col,
            row: origin.row + cats.len() as u32,
        };
        let cat_start = CellRef {
            col: origin.col,
            row: origin.row + 1,
        };
        let val_start = CellRef {
            col: val_col,
            row: origin.row + 1,
        };
        let val_end = CellRef {
            col: val_col,
            row: origin.row + ser.values.len() as u32,
        };
        let name_cell = CellRef {
            col: val_col,
            row: origin.row,
        };
        let cat_ref = format_a1_formula(sheet, cat_start, cat_end);
        let val_ref = format_a1_formula(sheet, val_start, val_end);
        let name_ref = format_a1_cell(sheet, name_cell);
        let sizes = ser.sizes.as_deref();
        let size_ref = size_col.map(|c| {
            let n = sizes.map(|s| s.len()).unwrap_or(ser.values.len()) as u32;
            format_a1_formula(
                sheet,
                CellRef {
                    col: c,
                    row: origin.row + 1,
                },
                CellRef {
                    col: c,
                    row: origin.row + n,
                },
            )
        });
        let size_pair = match (sizes, size_ref.as_deref()) {
            (Some(sz), Some(r)) => Some((sz, r)),
            _ => None,
        };
        sers.push_str(&ser_xml(
            i as u32,
            &name,
            &name_ref,
            &cat_ref,
            cats,
            &val_ref,
            &ser.values,
            xy,
            size_pair,
            ser_style_for(ty, extra),
        ));
    }
    let is3d = extra.is3d && ty.supports_3d();
    let wrapper = if ty == ChartType::Surface {
        extra.surface.wrapper()
    } else {
        ty.wrapper_for(is3d)
    };
    let wf = if extra.surface.wireframe() { "1" } else { "0" };
    let prefix = match ty {
        ChartType::Surface => format!(r#"<c:wireframe val="{wf}"/>"#),
        _ => wrapper_prefix_xml(
            ty,
            of_pie_for_insert(of_pie_type),
            extra.grouping,
            is3d,
            extra.scatter_style,
            extra.radar_style,
        ),
    };
    let suffix = match ty {
        ChartType::Stock if extra.stock == StockKind::Ohlc => {
            r#"<c:hiLowLines/><c:upDownBars><c:gapWidth val="150"/><c:upBars/><c:downBars/></c:upDownBars>"#
        }
        _ => wrapper_suffix_xml(ty, is3d),
    };
    let needs_ser = needs_ser_ax(ty, is3d, extra.grouping);
    let axes = if ty.no_axes() {
        String::new()
    } else if xy {
        ax_pair_scatter()
    } else if ty == ChartType::Surface || needs_ser {
        let base = ax_pair_for(ty, extra.grouping);
        format!("{}{}", base, ser_ax_xml())
    } else {
        ax_pair_for(ty, extra.grouping)
    };
    let ax_ids = if ty.no_axes() {
        String::new()
    } else if ty == ChartType::Surface || needs_ser {
        r#"<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>"#.into()
    } else if is3d {
        r#"<c:axId val="1"/><c:axId val="2"/><c:axId val="0"/>"#.into()
    } else {
        r#"<c:axId val="1"/><c:axId val="2"/>"#.into()
    };
    chart_space_xml(
        title,
        &format!("<c:{wrapper}>{prefix}{sers}<c:dLbls><c:showLegendKey val=\"0\"/><c:showVal val=\"0\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"0\"/></c:dLbls>{suffix}{ax_ids}</c:{wrapper}>"),
        &axes,
        include_external_data,
        if ty == ChartType::Surface {
            Some(extra.surface)
        } else {
            None
        },
        is3d,
        is3d && ty == ChartType::Pie,
    )
}

fn build_volume_stock_xml(
    title: Option<&str>,
    series: &[NewSeries],
    cats: &[Value],
    sheet: &str,
    origin: CellRef,
    embed: bool,
    ohlc: bool,
) -> String {
    let mut vol = String::new();
    let mut stock = String::new();
    for (i, ser) in series.iter().enumerate() {
        let col = origin.col + (i as u32) + 1;
        let name = ser.name.clone().unwrap_or_else(|| format!("系列{}", i + 1));
        let cat_ref = format_a1_formula(
            sheet,
            CellRef {
                col: origin.col,
                row: origin.row + 1,
            },
            CellRef {
                col: origin.col,
                row: origin.row + cats.len() as u32,
            },
        );
        let val_ref = format_a1_formula(
            sheet,
            CellRef {
                col,
                row: origin.row + 1,
            },
            CellRef {
                col,
                row: origin.row + ser.values.len() as u32,
            },
        );
        let name_ref = format_a1_cell(
            sheet,
            CellRef {
                col,
                row: origin.row,
            },
        );
        let xml = ser_xml(
            i as u32,
            &name,
            &name_ref,
            &cat_ref,
            cats,
            &val_ref,
            &ser.values,
            false,
            None,
            SerStyleOpts::default(),
        );
        if i == 0 {
            vol.push_str(&xml);
        } else {
            stock.push_str(&xml);
        }
    }
    let ud = if ohlc {
        r#"<c:upDownBars><c:gapWidth val="150"/><c:upBars/><c:downBars/></c:upDownBars>"#
    } else {
        ""
    };
    let body = format!(
        r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{vol}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:stockChart>{stock}<c:hiLowLines/>{ud}<c:axId val="1"/><c:axId val="2"/></c:stockChart>"#
    );
    chart_space_xml(title, &body, &ax_pair(), embed, None, false, false)
}

/// Office 把省略的 `c:smooth` 当作开启（平滑曲线），与 ECMA 缺省 0 不一致。
/// 新建折线 / 散点系列时显式写入 `val="0"`，让官方按直线画，与库预览一致。
pub fn default_insert_smooth(ty: ChartType) -> Option<bool> {
    matches!(ty, ChartType::Line | ChartType::Scatter).then_some(false)
}

pub fn ser_xml(
    idx: u32,
    name: &str,
    name_ref: &str,
    cat_ref: &str,
    cats: &[Value],
    val_ref: &str,
    vals: &[Value],
    xy: bool,
    sizes: Option<(&[Value], &str)>,
    style: SerStyleOpts,
) -> String {
    let (cat_tag, val_tag) = if xy {
        ("c:xVal", "c:yVal")
    } else {
        ("c:cat", "c:val")
    };
    let mut body = format!(
        r#"<c:ser><c:idx val="{idx}"/><c:order val="{idx}"/><c:tx>{}</c:tx>"#,
        str_ref(name_ref, &[json!(name)]),
    );
    if style.line_no_fill {
        body.push_str(r#"<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"#);
    }
    if style.marker_none {
        body.push_str(r#"<c:marker><c:symbol val="none"/></c:marker>"#);
    }
    body.push_str(&format!(
        r#"<{cat_tag}>{}</{cat_tag}><{val_tag}>{}</{val_tag}>"#,
        str_or_num_ref(cat_ref, cats),
        str_or_num_ref(val_ref, vals),
    ));
    if let Some((sz, sz_ref)) = sizes {
        body.push_str(&format!(
            r#"<c:bubbleSize>{}</c:bubbleSize><c:bubble3D val="{}"/>"#,
            str_or_num_ref(sz_ref, sz),
            if style.bubble3d { "1" } else { "0" }
        ));
    }
    if let Some(on) = style.smooth {
        body.push_str(&format!(
            r#"<c:smooth val="{}"/>"#,
            if on { "1" } else { "0" }
        ));
    }
    body.push_str("</c:ser>");
    body
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SerStyleOpts {
    pub smooth: Option<bool>,
    pub marker_none: bool,
    pub line_no_fill: bool,
    pub bubble3d: bool,
}

fn ser_style_for(ty: ChartType, extra: &ChartExtra) -> SerStyleOpts {
    match ty {
        ChartType::Line => SerStyleOpts {
            smooth: default_insert_smooth(ty),
            marker_none: !extra.marker,
            line_no_fill: false,
            bubble3d: false,
        },
        ChartType::Scatter => SerStyleOpts {
            smooth: Some(extra.scatter_style.smooth()),
            marker_none: !extra.scatter_style.show_marker(),
            line_no_fill: extra.scatter_style.line_no_fill(),
            bubble3d: false,
        },
        ChartType::Radar => SerStyleOpts {
            smooth: None,
            marker_none: matches!(extra.radar_style, RadarStyle::Standard),
            line_no_fill: false,
            bubble3d: false,
        },
        ChartType::Bubble => SerStyleOpts {
            smooth: None,
            marker_none: false,
            line_no_fill: false,
            bubble3d: extra.bubble3d,
        },
        _ => SerStyleOpts {
            smooth: default_insert_smooth(ty),
            ..SerStyleOpts::default()
        },
    }
}

pub fn data_table_cells(
    ty: ChartType,
    series: &[NewSeries],
    cats: &[Value],
    origin: CellRef,
) -> Vec<(CellRef, Value)> {
    let mut out = Vec::new();
    for (i, cat) in cats.iter().enumerate() {
        out.push((
            CellRef {
                col: origin.col,
                row: origin.row + 1 + i as u32,
            },
            cat.clone(),
        ));
    }
    if ty == ChartType::Bubble {
        for (si, s) in series.iter().enumerate() {
            let y_col = origin.col + (si as u32) * 2 + 1;
            let sz_col = origin.col + (si as u32) * 2 + 2;
            let name = s.name.clone().unwrap_or_else(|| format!("系列{}", si + 1));
            out.push((
                CellRef {
                    col: y_col,
                    row: origin.row,
                },
                json!(name),
            ));
            for (ri, v) in s.values.iter().enumerate() {
                out.push((
                    CellRef {
                        col: y_col,
                        row: origin.row + 1 + ri as u32,
                    },
                    v.clone(),
                ));
            }
            let sizes = s.sizes.clone().unwrap_or_else(|| ones(s.values.len()));
            for (ri, v) in sizes.iter().enumerate() {
                out.push((
                    CellRef {
                        col: sz_col,
                        row: origin.row + 1 + ri as u32,
                    },
                    v.clone(),
                ));
            }
        }
    } else {
        for (si, s) in series.iter().enumerate() {
            let col = origin.col + (si as u32) + 1;
            let name = s.name.clone().unwrap_or_else(|| format!("系列{}", si + 1));
            out.push((
                CellRef {
                    col,
                    row: origin.row,
                },
                json!(name),
            ));
            for (ri, v) in s.values.iter().enumerate() {
                out.push((
                    CellRef {
                        col,
                        row: origin.row + 1 + ri as u32,
                    },
                    v.clone(),
                ));
            }
        }
    }
    out
}

pub fn next_val_col_from_formulas(space: &Element) -> Option<u32> {
    let mut max = 0u32;
    let mut found = false;
    for ser in collect_sers(space) {
        for local in ["tx", "val", "yVal", "bubbleSize"] {
            if let Some(f) = ser.child_by_local(local).and_then(formula_of) {
                if let Some(r) = parse_a1_formula(&f) {
                    found = true;
                    max = max.max(r.end.col);
                }
            }
        }
    }
    if found {
        Some(max + 1)
    } else {
        None
    }
}

fn build_combo_chart_xml(
    title: Option<&str>,
    series: &[NewSeries],
    cats: &[Value],
    sheet: &str,
    origin: CellRef,
    include_external_data: bool,
) -> String {
    let mut groups: Vec<(ChartType, ChartGrouping, bool, Vec<(usize, &NewSeries)>)> = Vec::new();
    for (i, s) in series.iter().enumerate() {
        let ty = s.series_type.unwrap_or(ChartType::Col);
        let g = s
            .grouping
            .unwrap_or_else(|| ChartGrouping::default_for(ty).unwrap_or(ChartGrouping::Clustered));
        let sec = s.secondary;
        if let Some((_, _, _, items)) = groups
            .iter_mut()
            .find(|(t, gg, ss, _)| *t == ty && *gg == g && *ss == sec)
        {
            items.push((i, s));
        } else {
            groups.push((ty, g, sec, vec![(i, s)]));
        }
    }
    let mut wrappers = String::new();
    for (ty, g, sec, items) in &groups {
        let mut sers = String::new();
        for (i, ser) in items {
            let col = origin.col + (*i as u32) + 1;
            let name = ser
                .name
                .clone()
                .unwrap_or_else(|| format!("系列{}", *i + 1));
            let cat_ref = format_a1_formula(
                sheet,
                CellRef {
                    col: origin.col,
                    row: origin.row + 1,
                },
                CellRef {
                    col: origin.col,
                    row: origin.row + cats.len() as u32,
                },
            );
            let val_ref = format_a1_formula(
                sheet,
                CellRef {
                    col,
                    row: origin.row + 1,
                },
                CellRef {
                    col,
                    row: origin.row + ser.values.len() as u32,
                },
            );
            let name_ref = format_a1_cell(
                sheet,
                CellRef {
                    col,
                    row: origin.row,
                },
            );
            // Official clustered-col + line combo writes line markers as none
            // so Excel-host export gates accept library-created combos.
            sers.push_str(&ser_xml(
                *i as u32,
                &name,
                &name_ref,
                &cat_ref,
                cats,
                &val_ref,
                &ser.values,
                ty.is_xy(),
                None,
                SerStyleOpts {
                    smooth: default_insert_smooth(*ty),
                    marker_none: matches!(*ty, ChartType::Line),
                    ..SerStyleOpts::default()
                },
            ));
        }
        let extra = wrapper_prefix_xml(
            *ty,
            "pie",
            *g,
            false,
            ScatterStyle::Marker,
            RadarStyle::Standard,
        );
        let (ax1, ax2) = if *sec { ("3", "4") } else { ("1", "2") };
        wrappers.push_str(&format!(
            "<c:{w}>{extra}{sers}<c:axId val=\"{ax1}\"/><c:axId val=\"{ax2}\"/></c:{w}>",
            w = ty.wrapper()
        ));
    }
    let need_sec = groups.iter().any(|(_, _, sec, _)| *sec);
    let axes = if groups.iter().all(|(t, _, _, _)| t.is_xy()) {
        ax_pair_scatter()
    } else if need_sec {
        ax_pair_with_secondary()
    } else {
        ax_pair()
    };
    chart_space_xml(
        title,
        &wrappers,
        &axes,
        include_external_data,
        None,
        false,
        false,
    )
}

fn chart_space_xml(
    title: Option<&str>,
    plot_body: &str,
    axes: &str,
    embed: bool,
    surface: Option<SurfaceKind>,
    is3d: bool,
    pie3d: bool,
) -> String {
    let title_xml = match title {
        Some(t) if !t.is_empty() => format!(r#"<c:autoTitleDeleted val="0"/>{}"#, title_el(t)),
        _ => r#"<c:autoTitleDeleted val="1"/>"#.into(),
    };
    let ext = if embed {
        r#"<c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData>"#
    } else {
        ""
    };
    let view3d = match surface {
        Some(k) if k.is_contour() => {
            r#"<c:view3D><c:rotX val="90"/><c:rotY val="0"/><c:rAngAx val="0"/><c:perspective val="0"/></c:view3D>"#
        }
        Some(_) => {
            r#"<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D>"#
        }
        None if pie3d => {
            r#"<c:view3D><c:rotX val="15"/><c:rotY val="0"/><c:rAngAx val="0"/></c:view3D>"#
        }
        None if is3d => {
            r#"<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D>"#
        }
        None => "",
    };
    let walls = if surface.is_some() || is3d {
        r#"<c:floor><c:thickness val="0"/></c:floor><c:sideWall><c:thickness val="0"/></c:sideWall><c:backWall><c:thickness val="0"/></c:backWall>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace xmlns:c="{CHART_NS}" xmlns:a="{A_NS}" xmlns:r="{REL_NS}"><c:chart>{title_xml}{view3d}<c:plotArea><c:layout/>{plot_body}{axes}</c:plotArea>{walls}<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/></c:chart>{ext}</c:chartSpace>"#
    )
}

fn needs_ser_ax(ty: ChartType, is3d: bool, grouping: ChartGrouping) -> bool {
    if !is3d {
        return false;
    }
    match ty {
        ChartType::Line => true,
        ChartType::Area | ChartType::Col => grouping == ChartGrouping::Standard,
        _ => false,
    }
}

fn wrapper_prefix_xml(
    ty: ChartType,
    of_pie: &str,
    grouping: ChartGrouping,
    is3d: bool,
    scatter_style: ScatterStyle,
    radar_style: RadarStyle,
) -> String {
    let g = grouping.as_str();
    let stacked_overlap = !is3d
        && matches!(
            grouping,
            ChartGrouping::Stacked | ChartGrouping::PercentStacked
        );
    match ty {
        ChartType::Bar => {
            let mut s =
                format!(r#"<c:barDir val="bar"/><c:grouping val="{g}"/><c:varyColors val="0"/>"#);
            if stacked_overlap {
                s.push_str(r#"<c:overlap val="100"/>"#);
            }
            s
        }
        ChartType::Col => {
            let mut s =
                format!(r#"<c:barDir val="col"/><c:grouping val="{g}"/><c:varyColors val="0"/>"#);
            if stacked_overlap {
                s.push_str(r#"<c:overlap val="100"/>"#);
            }
            s
        }
        ChartType::Line | ChartType::Area => {
            format!(r#"<c:grouping val="{g}"/><c:varyColors val="0"/>"#)
        }
        ChartType::Pie | ChartType::Doughnut => r#"<c:varyColors val="1"/>"#.into(),
        ChartType::Scatter => format!(
            r#"<c:scatterStyle val="{}"/><c:varyColors val="0"/>"#,
            scatter_style.xml_scatter_style()
        ),
        ChartType::Radar => format!(
            r#"<c:radarStyle val="{}"/><c:varyColors val="0"/>"#,
            radar_style.xml_radar_style()
        ),
        ChartType::Bubble => r#"<c:varyColors val="0"/>"#.into(),
        ChartType::Combo => {
            r#"<c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>"#.into()
        }
        ChartType::Stock | ChartType::Chartex => String::new(),
        ChartType::Surface => r#"<c:wireframe val="0"/>"#.into(),
        ChartType::OfPie => format!(r#"<c:ofPieType val="{of_pie}"/><c:varyColors val="1"/>"#),
    }
}

fn wrapper_suffix_xml(ty: ChartType, is3d: bool) -> &'static str {
    match ty {
        ChartType::Bar | ChartType::Col if is3d => r#"<c:gapWidth val="150"/><c:shape val="box"/>"#,
        ChartType::Doughnut => r#"<c:holeSize val="50"/>"#,
        ChartType::Bubble => r#"<c:bubbleScale val="100"/><c:showNegBubbles val="0"/>"#,
        ChartType::Stock => r#"<c:hiLowLines/>"#,
        ChartType::Surface => r#"<c:bandFmts/>"#,
        ChartType::OfPie => r#"<c:gapWidth val="150"/><c:secondPieSize val="75"/><c:serLines/>"#,
        _ => "",
    }
}

pub(crate) fn wrapper_prefix_els(
    ty: ChartType,
    of_pie: &str,
    grouping: ChartGrouping,
) -> Vec<Element> {
    wrapper_prefix_els_ex(
        ty,
        of_pie,
        grouping,
        false,
        ScatterStyle::Marker,
        RadarStyle::Standard,
    )
}

pub(crate) fn wrapper_prefix_els_ex(
    ty: ChartType,
    of_pie: &str,
    grouping: ChartGrouping,
    is3d: bool,
    scatter_style: ScatterStyle,
    radar_style: RadarStyle,
) -> Vec<Element> {
    let g = grouping.as_str();
    let stacked_overlap = !is3d
        && matches!(
            grouping,
            ChartGrouping::Stacked | ChartGrouping::PercentStacked
        );
    match ty {
        ChartType::Bar => {
            let mut v = vec![
                Element::new("c:barDir").with_attr("val", "bar"),
                Element::new("c:grouping").with_attr("val", g),
                Element::new("c:varyColors").with_attr("val", "0"),
            ];
            if stacked_overlap {
                v.push(Element::new("c:overlap").with_attr("val", "100"));
            }
            v
        }
        ChartType::Col => {
            let mut v = vec![
                Element::new("c:barDir").with_attr("val", "col"),
                Element::new("c:grouping").with_attr("val", g),
                Element::new("c:varyColors").with_attr("val", "0"),
            ];
            if stacked_overlap {
                v.push(Element::new("c:overlap").with_attr("val", "100"));
            }
            v
        }
        ChartType::Line | ChartType::Area => vec![
            Element::new("c:grouping").with_attr("val", g),
            Element::new("c:varyColors").with_attr("val", "0"),
        ],
        ChartType::Pie | ChartType::Doughnut => {
            vec![Element::new("c:varyColors").with_attr("val", "1")]
        }
        ChartType::Scatter => vec![
            Element::new("c:scatterStyle").with_attr("val", scatter_style.xml_scatter_style()),
            Element::new("c:varyColors").with_attr("val", "0"),
        ],
        ChartType::Radar => vec![
            Element::new("c:radarStyle").with_attr("val", radar_style.xml_radar_style()),
            Element::new("c:varyColors").with_attr("val", "0"),
        ],
        ChartType::Bubble => vec![Element::new("c:varyColors").with_attr("val", "0")],
        ChartType::Combo => vec![
            Element::new("c:barDir").with_attr("val", "col"),
            Element::new("c:grouping").with_attr("val", "clustered"),
            Element::new("c:varyColors").with_attr("val", "0"),
        ],
        ChartType::Stock | ChartType::Chartex => Vec::new(),
        ChartType::Surface => vec![Element::new("c:wireframe").with_attr("val", "0")],
        ChartType::OfPie => vec![
            Element::new("c:ofPieType").with_attr("val", of_pie),
            Element::new("c:varyColors").with_attr("val", "1"),
        ],
    }
}

pub(crate) fn wrapper_suffix_els(ty: ChartType) -> Vec<Element> {
    wrapper_suffix_els_ex(ty, false)
}

pub(crate) fn wrapper_suffix_els_ex(ty: ChartType, is3d: bool) -> Vec<Element> {
    match ty {
        ChartType::Bar | ChartType::Col if is3d => vec![
            Element::new("c:gapWidth").with_attr("val", "150"),
            Element::new("c:shape").with_attr("val", "box"),
        ],
        ChartType::Doughnut => vec![Element::new("c:holeSize").with_attr("val", "50")],
        ChartType::Bubble => vec![
            Element::new("c:bubbleScale").with_attr("val", "100"),
            Element::new("c:showNegBubbles").with_attr("val", "0"),
        ],
        ChartType::Stock => vec![Element::new("c:hiLowLines")],
        ChartType::Surface => vec![Element::new("c:bandFmts")],
        ChartType::OfPie => vec![
            Element::new("c:gapWidth").with_attr("val", "150"),
            Element::new("c:secondPieSize").with_attr("val", "75"),
            Element::new("c:serLines"),
        ],
        _ => Vec::new(),
    }
}

fn str_ref(f: &str, pts: &[Value]) -> String {
    let mut body = format!(
        r#"<c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val="{}" />"#,
        xml::escape_text(f),
        pts.len()
    );
    for (i, p) in pts.iter().enumerate() {
        body.push_str(&format!(
            r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#,
            xml::escape_text(&value_text(p))
        ));
    }
    body.push_str("</c:strCache></c:strRef>");
    body
}

fn num_ref(f: &str, pts: &[Value]) -> String {
    let mut body = format!(
        r#"<c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}" />"#,
        xml::escape_text(f),
        pts.len()
    );
    for (i, p) in pts.iter().enumerate() {
        body.push_str(&format!(
            r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#,
            xml::escape_text(&value_text(p))
        ));
    }
    body.push_str("</c:numCache></c:numRef>");
    body
}

fn str_or_num_ref(f: &str, pts: &[Value]) -> String {
    if !pts.is_empty() && pts.iter().all(|v| v.is_number()) {
        num_ref(f, pts)
    } else {
        str_ref(f, pts)
    }
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        _ => v.to_string(),
    }
}

fn value_as_name(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => Some(v.to_string()),
    }
}

pub(crate) fn title_el(text: &str) -> String {
    format!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#,
        xml::escape_text(text)
    )
}

fn ax_pair() -> String {
    r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#.into()
}

fn ax_pair_with_secondary() -> String {
    format!(
        "{}{}",
        ax_pair(),
        r#"<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/></c:valAx>"#
    )
}

/// 簇状条形图：类目在左，数值在下。类目轴用 maxMin，使第一类落在上方（Excel 默认条形图写法）。
fn ax_pair_bar() -> String {
    r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="maxMin"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#.into()
}

/// Official Excel percentStacked valAx: 0..1 with formatCode 0% sourceLinked=1.
/// Stacked / percentStacked area writes crossBetween=midCat.
fn ax_pair_for(ty: ChartType, grouping: ChartGrouping) -> String {
    let percent = matches!(grouping, ChartGrouping::PercentStacked);
    let stacked = matches!(
        grouping,
        ChartGrouping::Stacked | ChartGrouping::PercentStacked
    );
    let area_mid = matches!(ty, ChartType::Area) && stacked;
    let cross = if area_mid { "midCat" } else { "between" };
    let (scaling, numfmt) = if percent {
        (
            r#"<c:scaling><c:orientation val="minMax"/><c:min val="0"/><c:max val="1"/></c:scaling>"#,
            r#"<c:numFmt formatCode="0%" sourceLinked="1"/>"#,
        )
    } else if matches!(grouping, ChartGrouping::Stacked) {
        // Official stacked auto includes the zero baseline; write min=0 so
        // export does not hit the tight-cluster auto-scale NI on short runs.
        (
            r#"<c:scaling><c:orientation val="minMax"/><c:min val="0"/></c:scaling>"#,
            r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#,
        )
    } else {
        (
            r#"<c:scaling><c:orientation val="minMax"/></c:scaling>"#,
            r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#,
        )
    };
    if ty == ChartType::Bar {
        format!(
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="maxMin"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/>{scaling}<c:delete val="0"/><c:axPos val="b"/><c:majorGridlines/>{numfmt}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{cross}"/></c:valAx>"#
        )
    } else {
        format!(
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/>{scaling}<c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/>{numfmt}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{cross}"/></c:valAx>"#
        )
    }
}

fn ax_pair_scatter() -> String {
    r#"<c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/><c:crosses val="autoZero"/></c:valAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:valAx>"#.into()
}

fn default_formula(local: &str, n: usize) -> String {
    let end = n.max(1) + 1;
    match local {
        "cat" | "xVal" => format!("Sheet1!$A$2:$A${end}"),
        "bubbleSize" => format!("Sheet1!$C$2:$C${end}"),
        _ => format!("Sheet1!$B$2:$B${end}"),
    }
}

fn title_text(title: Option<&Element>) -> Option<String> {
    let title = title?;
    let tx = title.child_by_local("tx")?;
    if let Some(v) = tx.child_by_local("v") {
        let s = v.text_content();
        return if s.is_empty() { None } else { Some(s) };
    }
    if let Some(v) = tx
        .child_by_local("txData")
        .and_then(|d| d.child_by_local("v"))
    {
        let s = v.text_content();
        return if s.is_empty() { None } else { Some(s) };
    }
    if let Some(rich) = find_desc(tx, "rich") {
        let s = join_t(rich);
        return if s.is_empty() { None } else { Some(s) };
    }
    if let Some(cache) = find_desc(tx, "strCache").or_else(|| find_desc(tx, "numCache")) {
        let mut s = String::new();
        for pt in descendants_local(cache, "pt") {
            if let Some(v) = pt.child_by_local("v") {
                s.push_str(&v.text_content());
            }
        }
        return if s.is_empty() { None } else { Some(s) };
    }
    None
}

fn secondary_axis(space: &Element, ty: &str) -> bool {
    let Some(plot) = plot_area(space) else {
        return false;
    };
    if plot.element_children().any(|c| {
        matches!(c.local_name(), "valAx" | "dateAx") && bool_val(c.child_by_local("overlay"))
    }) {
        return true;
    }
    if matches!(ty, "pie" | "doughnut" | "ofPie" | "other" | "chartex") {
        return false;
    }
    let val_n = plot
        .element_children()
        .filter(|c| matches!(c.local_name(), "valAx" | "dateAx"))
        .count();
    if uses_xy_axes(ty) {
        val_n > 2
    } else {
        val_n > 1
    }
}

fn dlbls_on(el: &Element) -> bool {
    if el.local_name() == "dLbls" {
        return ["showVal", "showCatName", "showSerName", "showPercent"]
            .iter()
            .any(|n| bool_val(el.child_by_local(n)));
    }
    el.element_children().any(dlbls_on)
}

fn strip_dlbls(el: &mut Element) {
    el.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "dLbls",
        _ => true,
    });
    for c in el.element_children_mut() {
        strip_dlbls(c);
    }
}

fn extract_wrapper_sers(plot: &mut Element) -> (Option<usize>, Vec<Element>, Vec<String>) {
    let mut first = None;
    let mut sers = Vec::new();
    let mut ax_ids = Vec::new();
    let mut i = 0;
    while i < plot.children.len() {
        let is_wrap = matches!(
            &plot.children[i],
            Node::Element(e) if WRAPPERS.contains(&e.local_name())
        );
        if !is_wrap {
            i += 1;
            continue;
        }
        if first.is_none() {
            first = Some(i);
        }
        if let Node::Element(mut w) = plot.children.remove(i) {
            for n in w.take_children() {
                if let Node::Element(c) = n {
                    if c.local_name() == "ser" {
                        sers.push(c);
                    } else if c.local_name() == "axId" && ax_ids.len() < 2 {
                        if let Some(v) = c.attr_local("val") {
                            ax_ids.push(v.to_string());
                        }
                    }
                }
            }
        }
    }
    (first, sers, ax_ids)
}

fn build_type_wrapper(
    ty: ChartType,
    surface: SurfaceKind,
    stock: StockKind,
    grouping: ChartGrouping,
    is3d: bool,
    scatter_style: ScatterStyle,
    radar_style: RadarStyle,
    sers: Vec<Element>,
    ax_ids: &[String],
    of_pie: &str,
) -> Element {
    let is3d = is3d && ty.supports_3d();
    let wrap_name = if ty == ChartType::Surface {
        surface.wrapper()
    } else {
        ty.wrapper_for(is3d)
    };
    let mut w = Element::new(format!("c:{wrap_name}"));
    if ty == ChartType::Surface {
        let wf = if surface.wireframe() { "1" } else { "0" };
        w.push_element(Element::new("c:wireframe").with_attr("val", wf));
    } else {
        for p in wrapper_prefix_els_ex(ty, of_pie, grouping, is3d, scatter_style, radar_style) {
            w.push_element(p);
        }
    }
    for s in sers {
        w.push_element(s);
    }
    for s in wrapper_suffix_els_ex(ty, is3d) {
        w.push_element(s);
    }
    if ty == ChartType::Stock && stock == StockKind::Ohlc {
        w.push_element(up_down_bars_el());
    }
    if !ty.no_axes() {
        let a = ax_ids.first().map(String::as_str).unwrap_or("1");
        let b = ax_ids.get(1).map(String::as_str).unwrap_or("2");
        w.push_element(Element::new("c:axId").with_attr("val", a));
        w.push_element(Element::new("c:axId").with_attr("val", b));
        if ty == ChartType::Surface || needs_ser_ax(ty, is3d, grouping) {
            let c = ax_ids.get(2).map(String::as_str).unwrap_or("3");
            w.push_element(Element::new("c:axId").with_attr("val", c));
        } else if is3d {
            w.push_element(Element::new("c:axId").with_attr("val", "0"));
        }
    }
    w
}

fn reshape_ser(ser: &mut Element, target: ChartType) {
    let is_xy = ser.child_by_local("xVal").is_some() || ser.child_by_local("yVal").is_some();
    let is_bubble = ser.child_by_local("bubbleSize").is_some();
    let want_xy = target.is_xy();
    let want_bubble = target == ChartType::Bubble;
    if want_xy && !is_xy {
        rename_local(ser, "cat", "c:xVal");
        rename_local(ser, "val", "c:yVal");
    }
    if !want_xy && is_xy {
        rename_local(ser, "xVal", "c:cat");
        rename_local(ser, "yVal", "c:val");
    }
    if want_bubble && !is_bubble {
        append_bubble_size_ones(ser);
    }
    if !want_bubble && is_bubble {
        ser.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "bubbleSize" && e.local_name() != "bubble3D",
            _ => true,
        });
    }
}

fn rename_local(ser: &mut Element, from: &str, to: &str) {
    for c in ser.element_children_mut() {
        if c.local_name() == from {
            c.name = to.into();
        }
    }
}

fn append_bubble_size_ones(ser: &mut Element) {
    if ser.child_by_local("bubbleSize").is_some() {
        return;
    }
    let n = ser
        .child_by_local("yVal")
        .or_else(|| ser.child_by_local("val"))
        .and_then(cache_values)
        .map(|v| v.len())
        .unwrap_or(1)
        .max(1);
    let xml = format!(
        r#"<c:bubbleSize xmlns:c="{CHART_NS}"><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{n}"/>{}</c:numLit></c:bubbleSize>"#,
        (0..n)
            .map(|i| format!(r#"<c:pt idx="{i}"><c:v>1</c:v></c:pt>"#))
            .collect::<String>()
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let at = ser
            .children
            .iter()
            .position(|n| {
                matches!(n, Node::Element(e) if e.local_name() == "yVal" || e.local_name() == "val")
            })
            .map(|i| i + 1)
            .unwrap_or(ser.children.len());
        ser.children.insert(at, Node::Element(doc.take_root()));
        ser.push_element(Element::new("c:bubble3D").with_attr("val", "0"));
    }
}

fn any_ser_xy(space: &Element) -> bool {
    collect_sers(space)
        .iter()
        .any(|s| s.child_by_local("xVal").is_some() || s.child_by_local("yVal").is_some())
}

fn all_sers_have_cat_val(space: &Element) -> bool {
    collect_sers(space)
        .iter()
        .all(|s| s.child_by_local("cat").is_some() && s.child_by_local("val").is_some())
}

fn all_sers_have_xy(space: &Element) -> bool {
    collect_sers(space)
        .iter()
        .all(|s| s.child_by_local("xVal").is_some() && s.child_by_local("yVal").is_some())
}

fn all_sers_have_cat_or_xy(space: &Element) -> bool {
    collect_sers(space).iter().all(|s| {
        (s.child_by_local("cat").is_some() && s.child_by_local("val").is_some())
            || (s.child_by_local("xVal").is_some() && s.child_by_local("yVal").is_some())
    })
}

fn retarget_axes(space: &mut Element, target: ChartType, from_xy: bool) {
    strip_surface_extras(space, target != ChartType::Surface);
    {
        let Some(plot) = plot_area_mut(space) else {
            return;
        };
        if target.no_axes() {
            plot.children.retain(|n| match n {
                Node::Element(e) => {
                    !matches!(e.local_name(), "catAx" | "valAx" | "dateAx" | "serAx")
                }
                _ => true,
            });
            return;
        }
        let has_cat = plot.element_children().any(|c| c.local_name() == "catAx");
        let val_n = plot
            .element_children()
            .filter(|c| c.local_name() == "valAx")
            .count();
        if target.is_xy() {
            for c in plot.element_children_mut() {
                if c.local_name() == "catAx" {
                    c.name = "c:valAx".into();
                }
            }
            let val_n = plot
                .element_children()
                .filter(|c| c.local_name() == "valAx")
                .count();
            if val_n == 0 {
                append_axes(plot, &ax_pair_scatter());
            } else if val_n == 1 {
                append_axes(
                    plot,
                    r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:valAx>"#,
                );
            }
        } else if from_xy {
            let mut first = true;
            for c in plot.element_children_mut() {
                if c.local_name() == "valAx" && first {
                    c.name = "c:catAx".into();
                    first = false;
                }
            }
            if plot.element_children().all(|c| c.local_name() != "valAx") {
                append_axes(
                    plot,
                    r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#,
                );
            }
        } else if !has_cat && val_n == 0 {
            append_axes(
                plot,
                &if target == ChartType::Bar {
                    ax_pair_bar()
                } else {
                    ax_pair()
                },
            );
        }
    }
    if matches!(target, ChartType::Bar | ChartType::Col | ChartType::Line) {
        set_bar_layout(space, target);
    }
    if target == ChartType::Surface {
        ensure_ser_ax(space);
        ensure_view3d(space);
        ensure_surface_walls(space);
    }
}

fn strip_surface_extras(space: &mut Element, drop_all: bool) {
    if let Some(chart) = inner_chart_mut(space) {
        if drop_all {
            chart.children.retain(|n| match n {
                Node::Element(e) => {
                    !matches!(e.local_name(), "view3D" | "floor" | "sideWall" | "backWall")
                }
                _ => true,
            });
        }
    }
    if drop_all {
        if let Some(plot) = plot_area_mut(space) {
            plot.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "serAx",
                _ => true,
            });
        }
    }
}

fn ensure_ser_ax(space: &mut Element) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    if plot.element_children().any(|c| c.local_name() == "serAx") {
        return;
    }
    append_axes(plot, &ser_ax_xml());
}

fn ensure_view3d(space: &mut Element) {
    let Some(chart) = inner_chart_mut(space) else {
        return;
    };
    if chart.child_by_local("view3D").is_some() {
        return;
    }
    let xml = format!(
        r#"<c:view3D xmlns:c="{CHART_NS}"><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D>"#
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let at = chart
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.local_name() == "plotArea"))
            .unwrap_or(chart.children.len());
        chart.children.insert(at, Node::Element(doc.take_root()));
    }
}

fn ensure_surface_walls(space: &mut Element) {
    let Some(chart) = inner_chart_mut(space) else {
        return;
    };
    if chart.child_by_local("floor").is_some() {
        return;
    }
    let xml = format!(
        r#"<c:root xmlns:c="{CHART_NS}"><c:floor><c:thickness val="0"/></c:floor><c:sideWall><c:thickness val="0"/></c:sideWall><c:backWall><c:thickness val="0"/></c:backWall></c:root>"#
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let at = chart
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.local_name() == "legend"))
            .unwrap_or(chart.children.len());
        let mut root = doc.take_root();
        for (shift, n) in root.take_children().into_iter().enumerate() {
            chart.children.insert(at + shift, n);
        }
    }
}

fn ser_ax_xml() -> String {
    r#"<c:serAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/></c:serAx>"#.into()
}

fn append_axes(plot: &mut Element, xml: &str) {
    let wrapped = format!(r#"<c:plotArea xmlns:c="{CHART_NS}">{xml}</c:plotArea>"#);
    if let Ok(doc) = xml::parse(wrapped.as_bytes()) {
        let mut root = doc.take_root();
        for n in root.take_children() {
            plot.children.push(n);
        }
    }
}

fn set_child_val(el: &mut Element, local: &str, val: &str) {
    if let Some(child) = el.child_by_local_mut(local) {
        let name = child
            .attrs
            .iter()
            .find(|(k, _)| k.rsplit(':').next().unwrap_or(k) == "val")
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| "val".into());
        child.set_attr(&name, val);
        return;
    }
    el.children.insert(
        0,
        Node::Element(Element::new(format!("c:{local}")).with_attr("val", val)),
    );
}

fn set_orientation(ax: &mut Element, val: &str) {
    if let Some(scaling) = ax.child_by_local_mut("scaling") {
        set_child_val(scaling, "orientation", val);
        return;
    }
    let mut scaling = Element::new("c:scaling");
    scaling.children.push(Node::Element(
        Element::new("c:orientation").with_attr("val", val),
    ));
    ax.children.insert(0, Node::Element(scaling));
}

/// 条形：类目 axPos=l 且 orientation=maxMin，数值 axPos=b。
/// 柱形/折线：类目 axPos=b 且 orientation=minMax，数值 axPos=l。
fn set_bar_layout(space: &mut Element, target: ChartType) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    let bar = target == ChartType::Bar;
    for ax in plot.element_children_mut() {
        match ax.local_name() {
            "catAx" => {
                set_child_val(ax, "axPos", if bar { "l" } else { "b" });
                set_orientation(ax, if bar { "maxMin" } else { "minMax" });
            }
            "valAx" => {
                set_child_val(ax, "axPos", if bar { "b" } else { "l" });
            }
            _ => {}
        }
    }
}

fn strip_chart_3d_extras(space: &mut Element) {
    if let Some(chart) = inner_chart_mut(space) {
        chart.children.retain(|n| match n {
            Node::Element(e) => {
                !matches!(e.local_name(), "view3D" | "floor" | "sideWall" | "backWall")
            }
            _ => true,
        });
    }
    if let Some(plot) = plot_area_mut(space) {
        plot.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "serAx",
            _ => true,
        });
    }
}

fn rename_wrapper_3d(space: &mut Element, target: ChartType, is3d: bool) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    let want = target.wrapper_for(is3d);
    for w in plot.element_children_mut() {
        let name = w.local_name();
        let remap = match name {
            "barChart" | "bar3DChart" if matches!(target, ChartType::Bar | ChartType::Col) => {
                Some(want)
            }
            "lineChart" | "line3DChart" if target == ChartType::Line => Some(want),
            "areaChart" | "area3DChart" if target == ChartType::Area => Some(want),
            "pieChart" | "pie3DChart" if target == ChartType::Pie => Some(want),
            _ => None,
        };
        if let Some(to) = remap {
            if name != to {
                w.name = format!("c:{to}");
            }
        }
    }
}

fn ensure_bar3d_shape(space: &mut Element, target: ChartType, is3d: bool) {
    if !matches!(target, ChartType::Bar | ChartType::Col) {
        return;
    }
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if !matches!(w.local_name(), "barChart" | "bar3DChart") {
            continue;
        }
        if is3d {
            if w.child_by_local("gapWidth").is_none() {
                w.push_element(Element::new("c:gapWidth").with_attr("val", "150"));
            }
            if w.child_by_local("shape").is_none() {
                w.push_element(Element::new("c:shape").with_attr("val", "box"));
            }
            // 三维官方样张无 overlap
            w.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "overlap",
                _ => true,
            });
        } else {
            w.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "shape",
                _ => true,
            });
        }
    }
}

fn sync_3d_axes(space: &mut Element, target: ChartType, is3d: bool, grouping: ChartGrouping) {
    if target.no_axes() {
        if let Some(plot) = plot_area_mut(space) {
            plot.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "serAx",
                _ => true,
            });
        }
        return;
    }
    let need_ser = needs_ser_ax(target, is3d, grouping);
    if need_ser {
        ensure_ser_ax(space);
    } else if let Some(plot) = plot_area_mut(space) {
        plot.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "serAx",
            _ => true,
        });
    }
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if !matches!(
            w.local_name(),
            "barChart" | "bar3DChart" | "lineChart" | "line3DChart" | "areaChart" | "area3DChart"
        ) {
            continue;
        }
        let mut ids: Vec<String> = w
            .element_children()
            .filter(|c| c.local_name() == "axId")
            .filter_map(|c| c.attr_local("val").map(|s| s.to_string()))
            .collect();
        w.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "axId",
            _ => true,
        });
        if ids.is_empty() {
            ids.push("1".into());
        }
        if ids.len() == 1 {
            ids.push("2".into());
        }
        if is3d {
            if need_ser {
                if ids.len() < 3 {
                    ids.push("3".into());
                } else {
                    ids[2] = "3".into();
                }
            } else if ids.len() < 3 {
                ids.push("0".into());
            } else {
                ids[2] = "0".into();
            }
        } else if ids.len() > 2 {
            ids.truncate(2);
        }
        for id in ids {
            w.push_element(Element::new("c:axId").with_attr("val", id));
        }
    }
}

fn apply_is3d(space: &mut Element, target: ChartType, is3d: bool, grouping: ChartGrouping) {
    let is3d = is3d && target.supports_3d();
    rename_wrapper_3d(space, target, is3d);
    ensure_bar3d_shape(space, target, is3d);
    if is3d {
        ensure_view3d(space);
        // 饼图官方 rotY=0
        if target == ChartType::Pie {
            if let Some(chart) = inner_chart_mut(space) {
                if let Some(v) = chart.child_by_local_mut("view3D") {
                    set_child_val(v, "rotY", "0");
                }
            }
        }
        ensure_surface_walls(space);
    } else {
        strip_chart_3d_extras(space);
    }
    sync_3d_axes(space, target, is3d, grouping);
}

fn apply_style_params(space: &mut Element, target: ChartType, extra: &ChartExtra, force: bool) {
    match target {
        ChartType::Line => {
            if force || extra.marker_given {
                for_each_ser_mut(space, |ser| apply_ser_marker_none(ser, !extra.marker));
            }
        }
        ChartType::Scatter => {
            if force || extra.scatter_style_given {
                apply_scatter_style(space, extra.scatter_style);
            }
        }
        ChartType::Radar => {
            if force || extra.radar_style_given {
                apply_radar_style(space, extra.radar_style);
            }
        }
        ChartType::Bubble if force || extra.bubble3d_given => {
            for_each_ser_mut(space, |ser| apply_ser_bubble3d(ser, extra.bubble3d));
        }
        _ => {}
    }
}

fn apply_scatter_style(space: &mut Element, style: ScatterStyle) {
    if let Some(plot) = plot_area_mut(space) {
        for w in plot.element_children_mut() {
            if w.local_name() != "scatterChart" {
                continue;
            }
            if let Some(el) = w.child_by_local_mut("scatterStyle") {
                el.set_attr("val", style.xml_scatter_style());
            } else {
                w.children.insert(
                    0,
                    Node::Element(
                        Element::new("c:scatterStyle").with_attr("val", style.xml_scatter_style()),
                    ),
                );
            }
        }
    }
    let opts = SerStyleOpts {
        smooth: Some(style.smooth()),
        marker_none: !style.show_marker(),
        line_no_fill: style.line_no_fill(),
        bubble3d: false,
    };
    for_each_ser_mut(space, |ser| apply_ser_style(ser, opts));
}

fn apply_radar_style(space: &mut Element, style: RadarStyle) {
    if let Some(plot) = plot_area_mut(space) {
        for w in plot.element_children_mut() {
            if w.local_name() != "radarChart" {
                continue;
            }
            if let Some(el) = w.child_by_local_mut("radarStyle") {
                el.set_attr("val", style.xml_radar_style());
            } else {
                w.children.insert(
                    0,
                    Node::Element(
                        Element::new("c:radarStyle").with_attr("val", style.xml_radar_style()),
                    ),
                );
            }
        }
    }
    for_each_ser_mut(space, |ser| {
        apply_ser_marker_none(ser, matches!(style, RadarStyle::Standard));
        strip_ser_line_no_fill(ser);
        strip_ser_smooth(ser);
    });
}

fn apply_ser_style(ser: &mut Element, style: SerStyleOpts) {
    apply_ser_marker_none(ser, style.marker_none);
    if style.line_no_fill {
        ensure_ser_line_no_fill(ser);
    } else {
        strip_ser_line_no_fill(ser);
    }
    if let Some(on) = style.smooth {
        ensure_ser_smooth(ser, on);
    } else {
        strip_ser_smooth(ser);
    }
    if ser.child_by_local("bubbleSize").is_some() {
        apply_ser_bubble3d(ser, style.bubble3d);
    }
}

fn apply_ser_marker_none(ser: &mut Element, none: bool) {
    if none {
        if let Some(m) = ser.child_by_local_mut("marker") {
            if let Some(sym) = m.child_by_local_mut("symbol") {
                sym.set_attr("val", "none");
            } else {
                m.children.insert(
                    0,
                    Node::Element(Element::new("c:symbol").with_attr("val", "none")),
                );
            }
        } else {
            let at = ser
                .children
                .iter()
                .position(|n| matches!(n, Node::Element(e) if e.local_name() == "tx"))
                .map(|i| i + 1)
                .unwrap_or(2.min(ser.children.len()));
            let mut marker = Element::new("c:marker");
            marker.push_element(Element::new("c:symbol").with_attr("val", "none"));
            ser.children.insert(at, Node::Element(marker));
        }
    } else {
        ser.children.retain(|n| match n {
            Node::Element(e) => e.local_name() != "marker",
            _ => true,
        });
    }
}

fn ensure_ser_line_no_fill(ser: &mut Element) {
    if ser_has_line_no_fill(ser) {
        return;
    }
    ser.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "spPr",
        _ => true,
    });
    let xml = concat!(
        r#"<c:spPr xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
        r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<a:ln w="38100"><a:noFill/></a:ln></c:spPr>"#,
    );
    if let Ok(doc) = xml::parse(xml.as_bytes()) {
        let at = ser
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.local_name() == "tx"))
            .map(|i| i + 1)
            .unwrap_or(2.min(ser.children.len()));
        ser.children.insert(at, Node::Element(doc.take_root()));
    }
}

fn strip_ser_line_no_fill(ser: &mut Element) {
    if !ser_has_line_no_fill(ser) {
        return;
    }
    ser.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "spPr",
        _ => true,
    });
}

fn ser_has_line_no_fill(ser: &Element) -> bool {
    ser.child_by_local("spPr")
        .map(|sp| descendants_local(sp, "ln").any(|ln| ln.child_by_local("noFill").is_some()))
        .unwrap_or(false)
}

fn ensure_ser_smooth(ser: &mut Element, on: bool) {
    let v = if on { "1" } else { "0" };
    if let Some(el) = ser.child_by_local_mut("smooth") {
        el.set_attr("val", v);
        return;
    }
    ser.push_element(Element::new("c:smooth").with_attr("val", v));
}

fn strip_ser_smooth(ser: &mut Element) {
    ser.children.retain(|n| match n {
        Node::Element(e) => e.local_name() != "smooth",
        _ => true,
    });
}

fn apply_ser_bubble3d(ser: &mut Element, on: bool) {
    let v = if on { "1" } else { "0" };
    if let Some(el) = ser.child_by_local_mut("bubble3D") {
        el.set_attr("val", v);
        return;
    }
    if ser.child_by_local("bubbleSize").is_none() {
        return;
    }
    let at = ser
        .children
        .iter()
        .position(|n| matches!(n, Node::Element(e) if e.local_name() == "bubbleSize"))
        .map(|i| i + 1)
        .unwrap_or(ser.children.len());
    ser.children.insert(
        at,
        Node::Element(Element::new("c:bubble3D").with_attr("val", v)),
    );
}

fn for_each_ser_mut(space: &mut Element, mut f: impl FnMut(&mut Element)) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if !WRAPPERS.contains(&w.local_name()) {
            continue;
        }
        for ser in w.element_children_mut() {
            if ser.local_name() == "ser" {
                f(ser);
            }
        }
    }
}

fn apply_grouping(space: &mut Element, target: ChartType, grouping: ChartGrouping) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    let names: &[&str] = match target {
        ChartType::Bar | ChartType::Col => &["barChart", "bar3DChart"],
        ChartType::Line => &["lineChart", "line3DChart"],
        ChartType::Area => &["areaChart", "area3DChart"],
        _ => return,
    };
    let g = grouping.as_str();
    let stacked = matches!(
        grouping,
        ChartGrouping::Stacked | ChartGrouping::PercentStacked
    );
    for w in plot.element_children_mut() {
        if !names.iter().any(|n| w.local_name() == *n) {
            continue;
        }
        if let Some(el) = w.child_by_local_mut("grouping") {
            el.set_attr("val", g);
        } else {
            // after barDir when present
            let at = w
                .children
                .iter()
                .position(|n| matches!(n, Node::Element(e) if e.local_name() == "barDir"))
                .map(|i| i + 1)
                .unwrap_or(0);
            w.children.insert(
                at,
                Node::Element(Element::new("c:grouping").with_attr("val", g)),
            );
        }
        let is3d_wrap = w.local_name().ends_with("3DChart");
        if matches!(target, ChartType::Bar | ChartType::Col) && !is3d_wrap {
            if stacked {
                if let Some(el) = w.child_by_local_mut("overlap") {
                    el.set_attr("val", "100");
                } else {
                    let at = w
                        .children
                        .iter()
                        .position(|n| matches!(n, Node::Element(e) if e.local_name() == "grouping"))
                        .map(|i| i + 1)
                        .unwrap_or(w.children.len());
                    w.children.insert(
                        at,
                        Node::Element(Element::new("c:overlap").with_attr("val", "100")),
                    );
                }
            } else if w.child_by_local("overlap").is_some() {
                w.children.retain(|n| match n {
                    Node::Element(e) => e.local_name() != "overlap",
                    _ => true,
                });
            }
        } else if is3d_wrap {
            w.children.retain(|n| match n {
                Node::Element(e) => e.local_name() != "overlap",
                _ => true,
            });
        }
    }
}

fn set_bar_dir(space: &mut Element, target: ChartType) {
    let Some(plot) = plot_area_mut(space) else {
        return;
    };
    for w in plot.element_children_mut() {
        if matches!(w.local_name(), "barChart" | "bar3DChart") {
            let val = if target == ChartType::Bar {
                "bar"
            } else {
                "col"
            };
            if let Some(d) = w.child_by_local_mut("barDir") {
                let name = d
                    .attrs
                    .iter()
                    .find(|(k, _)| k.rsplit(':').next().unwrap_or(k) == "val")
                    .map(|(k, _)| k.clone())
                    .unwrap_or_else(|| "val".into());
                d.set_attr(&name, val);
            } else {
                w.children.insert(
                    0,
                    Node::Element(Element::new("c:barDir").with_attr("val", val)),
                );
            }
        }
    }
}

fn push_ser_into_wrapper(w: &mut Element, ser_el: Element) {
    let at = w
        .children
        .iter()
        .position(|n| {
            matches!(n, Node::Element(e) if matches!(e.local_name(), "dLbls" | "axId" | "holeSize" | "bubbleScale" | "showNegBubbles" | "hiLowLines" | "gapWidth" | "secondPieSize" | "serLines" | "bandFmts"))
        })
        .unwrap_or(w.children.len());
    w.children.insert(at, Node::Element(ser_el));
}

fn to_json_array(raw: Vec<String>) -> Vec<Value> {
    let nums: Option<Vec<Number>> = raw.iter().map(|s| parse_num(s)).collect();
    if let Some(n) = nums {
        n.into_iter().map(Value::Number).collect()
    } else {
        raw.into_iter().map(Value::String).collect()
    }
}

fn parse_num(s: &str) -> Option<Number> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(i) = t.parse::<i64>() {
        return Some(Number::from(i));
    }
    t.parse::<f64>().ok().and_then(Number::from_f64)
}

fn values_equal(a: &[Value], b: &[Value]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| value_text(x) == value_text(y))
}

pub(crate) fn bool_val(el: Option<&Element>) -> bool {
    matches!(
        el.and_then(|e| e.attr_local("val")).unwrap_or("0"),
        "1" | "true" | "on" | "True"
    )
}

fn find_desc<'a>(el: &'a Element, local: &str) -> Option<&'a Element> {
    crate::xml::find_by_local(el, local)
}

fn descendants_local<'a>(el: &'a Element, local: &'a str) -> impl Iterator<Item = &'a Element> {
    let mut out = Vec::new();
    crate::xml::walk_elements_if(el, |node| {
        if !std::ptr::eq(node, el) && node.local_name() == local {
            out.push(node);
        }
        true
    });
    out.into_iter()
}

fn has_local(el: &Element, local: &str) -> bool {
    crate::xml::find_by_local(el, local).is_some()
}

fn join_t(el: &Element) -> String {
    let mut s = String::new();
    crate::xml::walk_elements(el, &mut |node| {
        if node.local_name() == "t" {
            s.push_str(&node.text_content());
        }
    });
    s
}

fn has_unquoted(s: &str, ch: char) -> bool {
    let mut in_q = false;
    for c in s.chars() {
        if c == '\'' {
            in_q = !in_q;
        } else if c == ch && !in_q {
            return true;
        }
    }
    false
}
