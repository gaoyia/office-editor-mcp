//! xlsx：inspect / create / apply。

pub(crate) mod a1;
mod apply;
mod background;
mod cell;
mod cf;
mod chart;
mod chart_drawing;
mod chart_gdi;
mod chart_paint;
mod chartsheet;
mod chartsheet_page;
mod comments;
mod connection;
mod create;
mod create_xml;
mod custom_view;
mod dbcs;
mod draw_pin;
mod engineer;
mod eval;
mod extlink;
mod finance;
mod form_control;
mod formula;
mod geometry;
mod group;
mod hf;
mod hyperlink;
mod icon_set;
mod ink;
mod inspect;
mod layout;
mod legacy_hf;
mod list_pin;
mod model3d;
mod names;
mod ole;
mod omml;
mod outline;
mod picture;
mod pivot;
mod print;
mod soft_fill;
pub(crate) use crate::render_dpi::RenderDpi;
mod protect;
mod request;
mod shape;
mod sheet_paint;
mod sheets;
mod slicer;
mod smartart;
mod sparkline;
mod sparkline_paint;
mod stats;
mod style;
mod table;
mod theme;
mod validation;
mod view;

#[allow(unused_imports)]
pub use apply::{apply, dry_run};
pub(crate) use apply::{apply_in, dry_run_in};
#[allow(unused_imports)]
pub use chart::export_chart_image;
pub(crate) use chart::export_chart_image_at;
pub use create::create;
pub use create::create_in;
#[allow(unused_imports)]
pub use create::create_with_workbook_ct;
pub use inspect::inspect;
pub use picture::export_media;
pub use request::{parse_ops, parse_scope};
#[allow(unused_imports)]
pub use sheet_paint::{export_sheet_image, export_sheet_image_tiles, SheetImageTile};
pub(crate) use sheet_paint::{export_sheet_image_at, export_sheet_image_tiles_at};
#[allow(unused_imports)]
pub use sparkline::export_sparkline_image;
pub(crate) use sparkline::export_sparkline_image_at;

pub(crate) use chart_gdi::{
    decode_device_raster, ensure_ms_mincho_cloud_font, fill_device_beziers, fill_device_ellipse,
    fill_device_line, fill_device_opaque_round_rect, fill_device_polyline,
    fill_device_rotated_rect, fill_device_round_rect, fill_device_stroked_rect,
    scale_device_rgba_window, Face,
};
// 这两个只被幻灯片的 Windows 缩放路径引用。非 Windows 上再导出就会变成未使用导入。
#[cfg(all(windows, test))]
pub(crate) use chart_gdi::render_emfplus_rgba;
#[cfg(windows)]
pub(crate) use chart_gdi::{
    convert_wmf_to_emfplus, device_hatch_tile, fill_device_alternate_figures,
    paint_emfplus_on_slide_rgb, scale_device_pargb, scale_device_pargb_window,
    scale_device_pargb_window_f, scale_device_rgba, scale_device_rgba_window_f,
    stroke_device_closed_polygon, stroke_device_connector, stroke_logical_ink,
    stroke_ms4_default_grid, DeviceConnectorBrush, DeviceConnectorGrad, DeviceFillSeg,
};

#[allow(dead_code)]
pub(crate) fn render_clustered_chart(
    root: &crate::xml::Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
) -> Result<Vec<u8>, crate::error::Error> {
    render_clustered_chart_at(root, width, height, theme_xml, RenderDpi::DEFAULT)
}

pub(crate) fn render_clustered_chart_at(
    root: &crate::xml::Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, crate::error::Error> {
    // Word 页面出图。没有 c:spPr/a:ln 时，圆角和外框与 Excel 相同，
    // 所以宿主仍是 ChartHost::Excel。ChartHost::Slide 会丢掉这圈外框，不能用在这里。
    // 主轴多簇柱只从 Excel 工作表入口放行，这条页面签名传 false。
    let accents = chart_paint::theme_accents(theme_xml);
    chart_paint::render_chart_with_media(
        root,
        width,
        height,
        accents,
        None,
        chart_paint::ChartHost::Excel,
        None,
        "",
        dpi,
        None,
        None,
        None,
        false,
    )
}

pub(crate) use chart_paint::{
    slide_chart_grid_theme, ChartHost, SlideChartColorMap, SlideChartGridTheme,
};

pub(crate) fn render_chart_with_blips_at(
    root: &crate::xml::Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
    blips: &std::collections::BTreeMap<String, Vec<u8>>,
    host: ChartHost,
) -> Result<Vec<u8>, crate::error::Error> {
    render_slide_chart_with_grid_theme(root, width, height, theme_xml, dpi, blips, host, None)
}

/// 幻灯片图表出图。`grid_theme` 只给 59.7 主网格线取色，其它元素仍走原主题字节。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_slide_chart_with_grid_theme(
    root: &crate::xml::Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
    blips: &std::collections::BTreeMap<String, Vec<u8>>,
    host: ChartHost,
    grid_theme: Option<&SlideChartGridTheme>,
) -> Result<Vec<u8>, crate::error::Error> {
    // 页面渲染保留各自的图表规则，不走 Excel 工作表的主轴多簇柱入口。
    let accents = chart_paint::theme_accents(theme_xml);
    chart_paint::render_chart_with_media_grid(
        root,
        width,
        height,
        accents,
        None,
        host,
        None,
        "",
        dpi,
        theme_xml,
        None,
        Some(blips),
        false,
        grid_theme,
    )
}

pub(crate) fn render_chartex_at(
    root: &crate::xml::Element,
    width: u32,
    height: u32,
    theme_xml: Option<&[u8]>,
    dpi: RenderDpi,
) -> Result<Vec<u8>, crate::error::Error> {
    chart_paint::render_funnel_at(root, width, height, theme_xml, dpi)
}

pub struct ExportedMedia {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
}

pub const SML_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub const REL_OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
pub const REL_WORKSHEET: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
pub const REL_CHARTSHEET: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet";
pub const REL_DIALOGSHEET: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/dialogsheet";
pub const REL_MACROSHEET: &str =
    "http://schemas.microsoft.com/office/2006/relationships/xlMacrosheet";
pub const REL_INTL_MACROSHEET: &str =
    "http://schemas.microsoft.com/office/2006/relationships/xlIntlMacrosheet";
pub const REL_STYLES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
pub const REL_SHARED_STRINGS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings";
pub const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub const REL_CALC_CHAIN: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain";
pub const REL_CORE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
pub const REL_APP: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";

pub const CT_WORKBOOK: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
pub const CT_WORKBOOK_MACRO: &str = "application/vnd.ms-excel.sheet.macroEnabled.main+xml";
pub const CT_WORKSHEET: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
pub const CT_CHARTSHEET: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml";
pub const CT_STYLES: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";
pub const CT_SHARED_STRINGS: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml";
pub const CT_CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
pub const CT_APP: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";
