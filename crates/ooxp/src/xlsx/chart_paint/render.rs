use std::collections::BTreeMap;

use crate::error::{Error, ErrorKind};
use crate::xml::Element;

use super::*;

/// Excel 导出带圆角外框，绘图区从标题布局顶起算。
/// 幻灯片导出没有这圈外框，有标题时绘图区再低一截。
#[derive(Clone, Copy)]
pub(crate) enum ChartHost {
    Excel,
    Slide,
}

pub(crate) fn render_chart(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
) -> Result<Vec<u8>, Error> {
    render_chart_at(
        root,
        width,
        height,
        accents,
        font_bytes,
        host,
        cells,
        sheet,
        RenderDpi::DEFAULT,
    )
}

pub(crate) fn render_chart_at(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    render_chart_with_theme(
        root, width, height, accents, font_bytes, host, cells, sheet, dpi, None,
    )
}

pub(crate) fn render_chart_with_theme(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    theme_xml: Option<&[u8]>,
) -> Result<Vec<u8>, Error> {
    render_chart_with_sys_palette(
        root, width, height, accents, font_bytes, host, cells, sheet, dpi, theme_xml, None,
    )
}

pub(crate) fn render_chart_with_sys_palette(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    theme_xml: Option<&[u8]>,
    sys: Option<&SystemColorPalette>,
) -> Result<Vec<u8>, Error> {
    // 这条链给 Excel 工作表和单元测试。页面出图入口另外传 false。
    render_chart_with_media(
        root,
        width,
        height,
        accents,
        font_bytes,
        host,
        cells,
        sheet,
        dpi,
        theme_xml,
        sys,
        None,
        matches!(host, ChartHost::Excel),
    )
}

pub(crate) fn render_chart_with_media(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    theme_xml: Option<&[u8]>,
    sys: Option<&SystemColorPalette>,
    blips: Option<&BTreeMap<String, Vec<u8>>>,
    excel_workbook: bool,
) -> Result<Vec<u8>, Error> {
    render_chart_with_media_grid(
        root,
        width,
        height,
        accents,
        font_bytes,
        host,
        cells,
        sheet,
        dpi,
        theme_xml,
        sys,
        blips,
        excel_workbook,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_chart_with_media_grid(
    root: &Element,
    width: u32,
    height: u32,
    accents: [[u8; 3]; 6],
    font_bytes: Option<&[u8]>,
    host: ChartHost,
    cells: Option<&super::super::sparkline::CellCache>,
    sheet: &str,
    dpi: RenderDpi,
    theme_xml: Option<&[u8]>,
    sys: Option<&SystemColorPalette>,
    blips: Option<&BTreeMap<String, Vec<u8>>>,
    excel_workbook: bool,
    grid_theme: Option<&SlideChartGridTheme>,
) -> Result<Vec<u8>, Error> {
    if width == 0 || height == 0 || width > MAX_PX || height > MAX_PX {
        return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"));
    }
    let mut scheme = theme_scheme(theme_xml, accents);
    if let Some(palette) = sys {
        scheme.sys = palette.clone();
    }
    let frame = if matches!(host, ChartHost::Excel) {
        Some(read_frame_with(root, &scheme)?)
    } else {
        None
    };
    let chart = read_chart_hosted_with_grid(
        root,
        accents,
        cells,
        sheet,
        dpi,
        host,
        excel_workbook,
        grid_theme,
    )?;
    let font = font_bytes.and_then(|bytes| Font::from_bytes(bytes, FontSettings::default()).ok());
    let mut canvas = Canvas::with_dpi(width, height, dpi);
    canvas.excel_layout = matches!(host, ChartHost::Excel);
    if matches!(host, ChartHost::Slide) {
        // Default Office chart/plot area on a slide is transparent, so the
        // slide background shows through. Do not fill an opaque white frame
        // and do not draw the Excel rounded border. Only an official-like
        // opaque srgb solid (no color transforms), official-like pattFill,
        // or official-like linear gradFill is painted, matching official
        // PowerPoint 16 Export of those encodings. Other frame fills stay
        // unused so Excel leftover color-transform and sysClr thresholds
        // and `read_frame_with` are unchanged. Path shade is not invented.
        canvas.clear_to_transparent();
        if let Some(fill) = read_slide_explicit_frame_fill(root) {
            apply_slide_frame_fill(&mut canvas, fill, 0, 0, width as i32, height as i32);
        }
        if let Some(line) = read_slide_explicit_frame_line(root) {
            canvas.chart_line = Some(line);
        }
        if let Some(plot) = root
            .child_by_local("chart")
            .and_then(|c| c.child_by_local("plotArea"))
        {
            if let Some(fill) = read_slide_explicit_frame_fill(plot) {
                canvas.plot_fill = Some(slide_frame_plot_paint(fill));
            }
            if let Some(line) = read_slide_explicit_frame_line(plot) {
                canvas.plot_line = Some(line);
            }
        }
    }
    if let Some(map) = blips {
        canvas.blips = map.clone();
    }
    if let Some(frame) = frame {
        // Chart area and plot area have independent fills. The default Cartesian
        // plot is white, not the explicitly coloured chart-area background.
        canvas.rounded_frame = frame.rounded;
        canvas.chart_border = frame.border;
        canvas.chart_line = frame.chart_line;
        canvas.plot_line = frame.plot_line;
        canvas.chart_shadow = frame.chart_shadow;
        let chart_fill_is_blip = matches!(frame.fill, FrameFill::Blip(_));
        match frame.fill {
            FrameFill::NoFill => canvas.clear_to_transparent(),
            FrameFill::Default => canvas.fill_rect(0, 0, width as i32, height as i32, [255; 3]),
            FrameFill::Solid(color) => canvas.fill_rect(0, 0, width as i32, height as i32, color),
            FrameFill::Translucent(color, alpha) => {
                // Translucent chart fill is straight alpha, not flattened onto white.
                canvas.clear_to_transparent();
                let cov = ooxml_alpha_to_u8(alpha);
                if cov > 0 {
                    canvas.fill_rect_cov(0, 0, width as i32, height as i32, color, cov);
                }
            }
            FrameFill::AlphaProduct(color, product) => {
                canvas.clear_to_transparent();
                let cov = alpha_product_to_u8(product);
                if cov > 0 {
                    canvas.fill_rect_cov(0, 0, width as i32, height as i32, color, cov);
                }
            }
            FrameFill::Linear(grad) => {
                canvas.fill_linear_rect(0, 0, width as i32, height as i32, &grad)
            }
            FrameFill::Pattern(patt) => {
                canvas.fill_pattern_rect(0, 0, width as i32, height as i32, &patt)
            }
            FrameFill::Blip(blip) => {
                canvas.paint_blip_rect(0, 0, width as i32, height as i32, &blip)?
            }
        }
        canvas.plot_fill = match (chart.kind == PlotKind::Pie, frame.plot_fill) {
            // A pie's automatic plot area is transparent. Explicit fills use
            // the same title/legend-aware plot rectangle as the pie, before
            // slices, never the full available host rectangle.
            (true, FrameFill::NoFill | FrameFill::Default) => None,
            (true, fill) => Some(plot_paint(fill)?),
            (false, FrameFill::NoFill) => None,
            // Chart-area picture fill shows through an automatic plot area.
            // A solid/default chart area still keeps the white Cartesian plot.
            (false, FrameFill::Default) if chart_fill_is_blip => None,
            (false, FrameFill::Default) => Some(PlotPaint::Solid([255; 3], 255)),
            (false, fill) => Some(plot_paint(fill)?),
        };
    }
    paint(&mut canvas, &chart, font.as_ref(), host)?;
    if let Some(shadow) = canvas.chart_shadow.clone() {
        canvas.apply_outer_shadow(&shadow);
    }
    canvas.encode_png()
}

fn apply_slide_frame_fill(
    canvas: &mut Canvas,
    fill: SlideFrameFill,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) {
    match fill {
        SlideFrameFill::Solid(color) => canvas.fill_rect(x0, y0, x1, y1, color),
        SlideFrameFill::Linear(grad) => canvas.fill_linear_rect(x0, y0, x1, y1, &grad),
        SlideFrameFill::Pattern(patt) => canvas.fill_pattern_rect(x0, y0, x1, y1, &patt),
    }
}

fn slide_frame_plot_paint(fill: SlideFrameFill) -> PlotPaint {
    match fill {
        SlideFrameFill::Solid(color) => PlotPaint::Solid(color, 255),
        SlideFrameFill::Linear(grad) => PlotPaint::Linear(grad),
        SlideFrameFill::Pattern(patt) => PlotPaint::Pattern(patt),
    }
}

fn plot_paint(fill: FrameFill) -> Result<PlotPaint, Error> {
    Ok(match fill {
        FrameFill::NoFill | FrameFill::Default => {
            return Err(Error::with_path(ErrorKind::ChartImageUnsupported, "id"))
        }
        FrameFill::Solid(color) => PlotPaint::Solid(color, 255),
        FrameFill::Translucent(color, alpha) => PlotPaint::Solid(color, ooxml_alpha_to_u8(alpha)),
        FrameFill::AlphaProduct(color, product) => {
            PlotPaint::Solid(color, alpha_product_to_u8(product))
        }
        FrameFill::Linear(grad) => PlotPaint::Linear(grad),
        FrameFill::Pattern(patt) => PlotPaint::Pattern(patt),
        FrameFill::Blip(blip) => PlotPaint::Blip(blip),
    })
}
