//! 幻灯片只读栅格化。先铺页底，再按文档顺序画形状、图、表和文字。
//! 页底用本页、版式或母版上没有颜色变换的纯色，没有旋转、没有裁剪、拉伸铺满或基本平铺的不透明嵌入 PNG，或各平台的 JPEG / GIF / BMP / TIFF / WebP，以及 Windows 上的 EMF / WMF，或两停点、不透明的线性 `a:gradFill`（含非直角），或不透明的两停点 `circle`/`rect`/`shape` 路径渐变。
//! 没有或画不了时铺白，不再往下继承。画不了的对象让整页失败，不交出缺一块的图。
//! 不写回包，像素不进 inspect。t93u 的透明放大残差接受不扩到页底。
//! `p:pic` 的嵌入 PNG 可按自身 xfrm 绕中心旋转或水平/垂直翻转；各平台的 JPEG、GIF、BMP、TIFF、WebP，以及 Windows 上的 EMF 和 WMF 同样走这条路径。GIF 只取第一帧。视频或音频的海报若是这些格式同样画，不解码媒体流。
//! 组合可按任意角度绕中心旋转：90 度倍数仍走整数换算；其它角度把组内已覆盖对象绕中心旋转后贴回。
//! 直线、折线和弯曲连接符除原有 1 / 2 像素不透明实线外，还可画常见虚线、自定义虚线、圆头或方头、线端箭头，以及单线以外的常见复合线和其他宽度；非直角旋转的连接线把路径绕框中心旋转后再画。已覆盖的外阴影、发光、映像、柔化边缘、内阴影和预设阴影也会画在连接符上，残差不自动标通过。连接符上的形状填充会忽略，不再整页失败。连接符线条上的两停点线性渐变会画。形状上的 `scene3d` / `sp3d` 不再整页失败：正交正面相机下的顶棱台会画，常见挤出会画侧壁近似，残差不自动标通过。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;

use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::render_dpi::RenderDpi;
use crate::xml::Element;

use super::picture;
use super::shape;
use super::ExportedMedia;
use crate::xlsx::{
    decode_device_raster, fill_device_beziers, fill_device_ellipse, fill_device_line,
    fill_device_opaque_round_rect, fill_device_polyline, fill_device_rotated_rect,
    fill_device_round_rect, fill_device_stroked_rect, Face,
};
#[cfg(windows)]
use crate::xlsx::{scale_device_rgba, scale_device_rgba_window, scale_device_rgba_window_f};

include!("export.rs");
include!("background.rs");
include!("tree.rs");
include!("placeholder.rs");
include!("preset.rs");
include!("stroke.rs");
include!("shapes.rs");
include!("color.rs");
include!("smartart.rs");
include!("table.rs");
include!("text.rs");
include!("geom_fill.rs");
include!("effects.rs");
include!("picture.rs");
include!("raster.rs");

#[cfg(test)]
mod tests {
    include!("tests.rs");
}

/// Paint a host SmartArt without drawing cache for the basic/vertical process
/// layouts. Returns false when the layout is not one of them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_linear_process(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_linear_process_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the organization chart layout.
/// Returns false when the layout is not an organization chart.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_org_chart(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_org_chart_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the hierarchy layouts.
/// Returns false when the layout is not a supported hierarchy layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_hierarchy(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_hierarchy_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the basic block list layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_list(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_list_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the basic cycle layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_cycle(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_cycle_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the bending / snake process layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_process5(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_process5_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the matrix layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_matrix(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_matrix_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the pyramid1 layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_pyramid(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_pyramid_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the radial1 layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_radial(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_radial_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt without drawing cache for the HorizontalOrganizationChart layout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_horg(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    layout_rid: Option<&str>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_horg_fallback(
        pkg, host_part, data_part, layout_rid, rgb, width, height, dpi, 0, 0, frame_w, frame_h,
    )
}

/// Paint a host SmartArt drawing cache into an RGB buffer. Returns false when no cache paints.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_host_smartart_cache(
    pkg: &Package,
    host_part: &str,
    data_part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    paint_smartart_cache(
        pkg, host_part, data_part, rgb, width, height, dpi, frame_x, frame_y, frame_w, frame_h,
    )
}
