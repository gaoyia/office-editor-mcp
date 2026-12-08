//! 幻灯片只读栅格化。先铺页底，再按文档顺序画形状、图、表和文字。
//! 页底用本页、版式或母版上没有颜色变换的纯色，没有旋转、没有裁剪、拉伸铺满或基本平铺的不透明嵌入 PNG，或 Windows 上的 JPEG / GIF / BMP / TIFF / WebP，以及 EMF / WMF，或两停点、不透明的线性 `a:gradFill`（含非直角），或不透明的两停点 `circle`/`rect`/`shape` 路径渐变。
//! 没有或画不了时铺白，不再往下继承。画不了的对象让整页失败，不交出缺一块的图。
//! 不写回包，像素不进 inspect。t93u 的透明放大残差接受不扩到页底。
//! `p:pic` 的嵌入 PNG 可按自身 xfrm 绕中心旋转或水平/垂直翻转；Windows 上 JPEG、GIF、BMP、TIFF、WebP，以及 EMF 和 WMF 同样走这条路径。视频或音频的海报若是这些格式同样画，不解码媒体流。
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

const MAX_PX: u32 = 4096;

#[allow(dead_code)]
pub fn export_slide_image(bytes: &[u8], id: &str) -> Result<ExportedMedia, Error> {
    export_slide_image_at(bytes, id, RenderDpi::DEFAULT)
}

pub fn export_slide_image_at(
    bytes: &[u8],
    id: &str,
    dpi: RenderDpi,
) -> Result<ExportedMedia, Error> {
    let n = parse_slide_id(id)?;
    let pkg = Package::open_bytes(bytes.to_vec())?;
    let pres_part = opc::office_document_part(&pkg)?;
    let pres = super::list_pin::parse_part(&pkg, &pres_part)?;
    let slides = shape::list_slides(&pkg, &pres_part, &pres.root)?;
    let slide = slides
        .iter()
        .find(|s| s.index == n)
        .ok_or_else(|| Error::with_path(ErrorKind::SlideNotFound { n: n as u32 }, "id"))?;
    let doc = super::list_pin::parse_part(&pkg, &slide.part)?;
    let (cx, cy) = picture::canvas_size(&pres.root);
    let width = emu_span(cx, dpi)?;
    let height = emu_span(cy, dpi)?;
    let mut rgb = vec![0u8; (width as usize) * (height as usize) * 3];
    paint_page_background(&pkg, &slide.part, &doc.root, &mut rgb, width, height, dpi)?;
    let bg = rgb.clone();
    paint_inherited(
        &pkg,
        &slide.part,
        &doc.root,
        &mut rgb,
        &bg,
        width,
        height,
        dpi,
    )?;
    paint_tree(
        &pkg,
        &slide.part,
        &doc.root,
        &mut rgb,
        &bg,
        width,
        height,
        dpi,
    )?;
    let png = encode_png(width, height, &rgb, dpi)?;
    Ok(ExportedMedia {
        bytes: png,
        content_type: Some("image/png".to_string()),
    })
}

fn parse_slide_id(id: &str) -> Result<usize, Error> {
    let Some(rest) = id.strip_prefix("slide:") else {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportSlideNeedsSlide,
            },
            "id",
        ));
    };
    if rest.contains('/') || rest.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportSlideNeedsSlide,
            },
            "id",
        ));
    }
    let n: u32 = rest.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexNotInt,
            },
            "id",
        )
    })?;
    if n == 0 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexFromOne,
            },
            "id",
        ));
    }
    Ok(n as usize)
}

const WHITE: [u8; 3] = [255, 255, 255];

/// 本页有 `p:bg` 就用本页，否则用版式，再否则用母版。
/// 这一层写了页底但画不成纯色、不透明拉伸 PNG 或两停点不透明线性渐变（含非直角）时铺白，不再往下继承。
fn paint_page_background(
    pkg: &Package,
    slide_part: &str,
    slide: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let layout_part = linked_part(pkg, slide_part, "/slideLayout")?;
    let layout_doc = match &layout_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let master_part = match &layout_part {
        Some(part) => linked_part(pkg, part, "/slideMaster")?,
        None => None,
    };
    let master_doc = match &master_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let theme_part = match &master_part {
        Some(part) => linked_part(pkg, part, "/theme")?,
        None => None,
    };
    let theme_doc = match &theme_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let map = color_map(
        slide,
        layout_doc.as_ref().map(|doc| &doc.root),
        master_doc.as_ref().map(|doc| &doc.root),
    );
    let theme = theme_doc.as_ref().map(|doc| &doc.root);
    let layers: [(&str, &Element); 3] = [
        (slide_part, slide),
        (
            layout_part.as_deref().unwrap_or(""),
            layout_doc.as_ref().map(|doc| &doc.root).unwrap_or(slide),
        ),
        (
            master_part.as_deref().unwrap_or(""),
            master_doc.as_ref().map(|doc| &doc.root).unwrap_or(slide),
        ),
    ];
    for (idx, (part, root)) in layers.iter().enumerate() {
        let has_doc = matches!(idx, 0)
            || (idx == 1 && layout_doc.is_some())
            || (idx == 2 && master_doc.is_some());
        if !has_doc {
            continue;
        }
        let Some(bg) = page_bg(root) else {
            continue;
        };
        if let Some(color) = resolve_bg(bg, map, theme) {
            fill(rgb, color);
            return Ok(());
        }
        if let Some(pr) = bg.child_by_local("bgPr") {
            if let Some(fill) = page_blip_fill(pr) {
                if paint_opaque_page_blip(pkg, part, fill, rgb, width, height, dpi) {
                    return Ok(());
                }
            }
            if let Some(grad) = page_linear_gradient(pkg, part, pr) {
                fill_gradient(rgb, width, height, 0, 0, width as i32, height as i32, grad);
                return Ok(());
            }
            if let Some(fill) = pr.child_by_local("pattFill") {
                if let Ok(patt) = parse_patt_fill(pkg, part, fill) {
                    paint_patt_box(
                        rgb,
                        width,
                        height,
                        0,
                        0,
                        width as i32,
                        height as i32,
                        patt,
                        dpi,
                    );
                    return Ok(());
                }
            }
        }
        // 这一层已经写了页底但画不成：铺白，不再继承。
        fill(rgb, WHITE);
        return Ok(());
    }
    fill(rgb, WHITE);
    Ok(())
}

fn page_linear_gradient(pkg: &Package, part: &str, pr: &Element) -> Option<LinearGrad> {
    if pr
        .attr("shadeToTitle")
        .is_some_and(|val| val == "1" || val.eq_ignore_ascii_case("true"))
    {
        return None;
    }
    let mut fill = None;
    for child in pr.element_children() {
        match child.local_name() {
            "gradFill" if fill.is_none() => fill = Some(child),
            "effectLst" if child.element_children().next().is_none() => {}
            _ => return None,
        }
    }
    let _ = fill?;
    let grad = linear_gradient(pkg, part, pr)?;
    if grad_is_translucent(&grad) {
        return None;
    }
    Some(grad)
}

fn page_blip_fill(pr: &Element) -> Option<&Element> {
    if pr
        .attr("shadeToTitle")
        .is_some_and(|val| val == "1" || val.eq_ignore_ascii_case("true"))
    {
        return None;
    }
    let mut fill = None;
    for child in pr.element_children() {
        match child.local_name() {
            "blipFill" if fill.is_none() => fill = Some(child),
            "effectLst" if child.element_children().next().is_none() => {}
            _ => return None,
        }
    }
    fill
}

/// 只画没有旋转、没有裁剪、拉伸铺满或基本平铺、全部不透明的嵌入 PNG，或 Windows 上同样条件的 JPEG / GIF / BMP / TIFF / WebP，以及 EMF / WMF。其余页底图返回 false，由调用方铺白。
/// 不走 t93u 对透明放大的残差接受。负 fillRect、裁剪平铺等未覆盖变体仍铺白，不因此让整页失败。
fn paint_opaque_page_blip(
    pkg: &Package,
    part: &str,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> bool {
    if fill_rect_moves(fill) {
        return false;
    }
    if let Some(rect) = fill.child_by_local("srcRect") {
        let cropped = ["l", "t", "r", "b"].iter().any(|name| {
            rect.attr(name)
                .is_some_and(|raw| raw.parse::<i64>().ok().is_some_and(|v| v != 0))
        });
        if cropped {
            return false;
        }
    }
    if let Ok(Some(tile)) = parse_tile(fill, dpi) {
        let Ok(Some(image)) = load_blip_png(pkg, part, fill, dpi) else {
            return false;
        };
        if !image_is_opaque(&image) {
            return false;
        }
        return paint_tiled_image(
            rgb,
            width,
            height,
            0,
            0,
            width,
            height,
            &image,
            None,
            tile,
            |_, _| 255,
        )
        .is_ok();
    }
    if fill.child_by_local("tile").is_some() {
        return false;
    }
    let Ok(Some(image)) = load_blip_png(pkg, part, fill, dpi) else {
        return false;
    };
    if !image_is_opaque(&image) {
        return false;
    }
    if image.w > width || image.h > height {
        return false;
    }
    // 1:1 也走已验收的公开 GDI+ 路径（HighQualityBicubic、TileFlipXY、Half），
    // 不走 insertPicture 的逐字节拷贝。Office 页底在源与页同尺寸时仍经这条滤波。
    // 不把 t93u 扩到页底。
    #[cfg(windows)]
    {
        let Some(scaled) = scale_device_rgba(&image.px, image.w, image.h, width, height) else {
            return false;
        };
        let scaled = Rgba {
            w: width,
            h: height,
            px: scaled,
        };
        paint_image(rgb, width, height, 0, 0, width, height, &scaled, None).is_ok()
    }
    #[cfg(not(windows))]
    paint_image(rgb, width, height, 0, 0, width, height, &image, None).is_ok()
}

fn page_bg(root: &Element) -> Option<&Element> {
    root.child_by_local("cSld")?.child_by_local("bg")
}

/// 本页有覆盖表就用本页的。否则用版式的覆盖表。都没有时用母版 `clrMap`。
fn color_map<'a>(
    slide: &'a Element,
    layout: Option<&'a Element>,
    master: Option<&'a Element>,
) -> Option<&'a Element> {
    if let Some(map) = override_map(slide) {
        return Some(map);
    }
    if let Some(layout) = layout {
        if let Some(map) = override_map(layout) {
            return Some(map);
        }
    }
    master.and_then(|el| el.child_by_local("clrMap"))
}

fn override_map(root: &Element) -> Option<&Element> {
    root.child_by_local("clrMapOvr")
        .and_then(|el| el.child_by_local("overrideClrMapping"))
}

fn resolve_bg(bg: &Element, map: Option<&Element>, theme: Option<&Element>) -> Option<[u8; 3]> {
    if let Some(pr) = bg.child_by_local("bgPr") {
        return resolve_bg_pr(pr, map, theme);
    }
    if let Some(reference) = bg.child_by_local("bgRef") {
        return resolve_bg_ref(reference, map, theme);
    }
    None
}

fn resolve_bg_pr(pr: &Element, map: Option<&Element>, theme: Option<&Element>) -> Option<[u8; 3]> {
    if pr
        .attr("shadeToTitle")
        .is_some_and(|val| val == "1" || val.eq_ignore_ascii_case("true"))
    {
        return None;
    }
    let mut fill = None;
    for child in pr.element_children() {
        match child.local_name() {
            "solidFill" if fill.is_none() => fill = Some(child),
            "effectLst" if child.element_children().next().is_none() => {}
            _ => return None,
        }
    }
    plain_color(only_child(fill?)?, map, theme)
}

fn resolve_bg_ref(
    reference: &Element,
    map: Option<&Element>,
    theme: Option<&Element>,
) -> Option<[u8; 3]> {
    let idx: u32 = reference.attr("idx")?.parse().ok()?;
    // 0 和 1000 表示没有页底。调用方已经选定这一层，所以铺白，不再继承。
    if idx == 0 || idx == 1000 {
        return Some(WHITE);
    }
    let style = fill_style(theme?, idx)?;
    if !is_plain_ph(style) {
        return None;
    }
    plain_color(only_child(reference)?, map, theme)
}

fn fill_style(theme: &Element, idx: u32) -> Option<&Element> {
    let (list, offset) = if (1..1000).contains(&idx) {
        ("fillStyleLst", idx - 1)
    } else if idx >= 1001 {
        ("bgFillStyleLst", idx - 1001)
    } else {
        return None;
    };
    theme
        .child_by_local("themeElements")?
        .child_by_local("fmtScheme")?
        .child_by_local(list)?
        .element_children()
        .nth(offset as usize)
}

fn line_style_el(theme: &Element, idx: u32) -> Option<&Element> {
    if idx == 0 {
        return None;
    }
    theme
        .child_by_local("themeElements")?
        .child_by_local("fmtScheme")?
        .child_by_local("lnStyleLst")?
        .element_children()
        .nth((idx - 1) as usize)
}

fn is_plain_ph(fill: &Element) -> bool {
    if fill.local_name() != "solidFill" {
        return false;
    }
    let Some(clr) = only_child(fill) else {
        return false;
    };
    clr.local_name() == "schemeClr" && clr.attr("val") == Some("phClr") && color_is_plain(clr)
}

/// 未写 spPr 填充且没有 noFill 时，p:style/fillRef 指向主题 fillStyleLst 的纯色 phClr，
/// 则用 fillRef 上已有配色。渐变等其它主题填充不走这条门。

/// Official PowerPoint 16 Slide.Export: p:sp useBgFill=1 with no spPr fill and no noFill
/// samples the already-painted slide background at the shape cover (punches through mid-layer
/// objects). Explicit solidFill/noFill wins; useBgFill wins over p:style fillRef.
fn uses_bg_fill(sp: &Element) -> bool {
    if !crate::xml::attr_is_true(sp, "useBgFill") {
        return false;
    }
    let Some(sp_pr) = sp.child_by_local("spPr") else {
        return true;
    };
    !(sp_pr.child_by_local("solidFill").is_some()
        || sp_pr.child_by_local("gradFill").is_some()
        || sp_pr.child_by_local("pattFill").is_some()
        || sp_pr.child_by_local("blipFill").is_some()
        || sp_pr.child_by_local("noFill").is_some())
}

fn paint_bg_fill(
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    if bg.len() != rgb.len() {
        return;
    }
    let w = width as i32;
    let h = height as i32;
    let x0 = x0.max(0);
    let y0 = y0.max(0);
    let x1 = x1.min(w);
    let y1 = y1.min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let i = ((y as u32 * width + x as u32) * 3) as usize;
            let src = [bg[i], bg[i + 1], bg[i + 2]];
            if cov == 255 {
                rgb[i] = src[0];
                rgb[i + 1] = src[1];
                rgb[i + 2] = src[2];
            } else {
                let dst = [rgb[i], rgb[i + 1], rgb[i + 2]];
                let out = blend_over(dst, src, cov);
                rgb[i] = out[0];
                rgb[i + 1] = out[1];
                rgb[i + 2] = out[2];
            }
        }
    }
}

fn style_plain_fill(pkg: &Package, part: &str, sp: &Element) -> Option<[u8; 3]> {
    if uses_bg_fill(sp) {
        return None;
    }
    if let Some(sp_pr) = sp.child_by_local("spPr") {
        if sp_pr.child_by_local("solidFill").is_some()
            || sp_pr.child_by_local("gradFill").is_some()
            || sp_pr.child_by_local("pattFill").is_some()
            || sp_pr.child_by_local("blipFill").is_some()
            || sp_pr.child_by_local("noFill").is_some()
        {
            return None;
        }
    }
    let reference = sp.child_by_local("style")?.child_by_local("fillRef")?;
    let idx: u32 = reference.attr("idx")?.parse().ok()?;
    if idx == 0 {
        return None;
    }
    let theme = part_theme(pkg, part)?;
    let style = fill_style(&theme.root, idx)?;
    if !is_plain_ph(style) {
        return None;
    }
    let (rgb, alpha) = color_rgba(pkg, part, only_child(reference)?)?;
    (alpha == 255).then_some(rgb)
}

/// 未写 run 填色时，p:style/fontRef 上已有配色作为缺省字色。
fn style_font_rgba(pkg: &Package, part: &str, sp: &Element) -> Option<([u8; 3], u8)> {
    let font = sp.child_by_local("style")?.child_by_local("fontRef")?;
    color_rgba(pkg, part, only_child(font)?)
}

fn part_theme(pkg: &Package, part: &str) -> Option<crate::xml::Document> {
    if part.contains("/slideMasters/") {
        return theme_doc(pkg, part);
    }
    if part.contains("/slideLayouts/") {
        let master_part = linked_part(pkg, part, "/slideMaster").ok().flatten()?;
        return theme_doc(pkg, &master_part);
    }
    let layout_part = linked_part(pkg, part, "/slideLayout").ok().flatten()?;
    let master_part = linked_part(pkg, &layout_part, "/slideMaster")
        .ok()
        .flatten()?;
    theme_doc(pkg, &master_part)
}

fn plain_color(clr: &Element, map: Option<&Element>, theme: Option<&Element>) -> Option<[u8; 3]> {
    let mut rgb = match clr.local_name() {
        "srgbClr" => parse_rgb(clr.attr("val")?)?,
        "schemeClr" => theme_color(theme?, &mapped_name(map, clr.attr("val")?))?,
        "prstClr" => super::outer_shadow::preset_rgb(clr.attr("val")?)?,
        "sysClr" => parse_rgb(clr.attr("lastClr")?)?,
        "scrgbClr" => scrgb_rgb(clr)?,
        "hslClr" => hsl_clr_rgb(clr)?,
        _ => return None,
    };
    let mut alpha = 255u8;
    apply_color_transforms(&mut rgb, &mut alpha, clr)?;
    (alpha == 255).then_some(rgb)
}

fn color_is_plain(clr: &Element) -> bool {
    clr.element_children()
        .all(|child| child.local_name() == "alpha" && child.attr("val").unwrap_or("") == "100000")
}

fn mapped_name(map: Option<&Element>, name: &str) -> String {
    if let Some(map) = map {
        return map.attr(name).unwrap_or(name).to_string();
    }
    match name {
        "bg1" => "lt1",
        "tx1" => "dk1",
        "bg2" => "lt2",
        "tx2" => "dk2",
        other => other,
    }
    .to_string()
}

fn theme_color(theme: &Element, name: &str) -> Option<[u8; 3]> {
    let slot = theme
        .child_by_local("themeElements")?
        .child_by_local("clrScheme")?
        .child_by_local(name)?;
    if let Some(el) = slot.child_by_local("srgbClr") {
        return parse_rgb(el.attr("val")?);
    }
    let el = slot.child_by_local("sysClr")?;
    el.attr("lastClr")
        .and_then(parse_rgb)
        .or_else(|| match el.attr("val") {
            Some("window") => Some(WHITE),
            Some("windowText") => Some([0, 0, 0]),
            _ => None,
        })
}

fn only_child(el: &Element) -> Option<&Element> {
    let mut kids = el.element_children();
    let first = kids.next()?;
    kids.next().is_none().then_some(first)
}

fn paint_tree(
    pkg: &Package,
    slide_part: &str,
    root: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(tree) = root
        .child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))
    else {
        return Ok(());
    };
    visit(pkg, slide_part, tree, &[], rgb, bg, width, height, dpi)
}

/// 母版、版式上已经会画的对象先画。页底已经铺好，本页内容还没画。
fn paint_inherited(
    pkg: &Package,
    slide_part: &str,
    slide_root: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if !shows_master_shapes(slide_root) {
        return Ok(());
    }
    let Some(layout_part) = linked_part(pkg, slide_part, "/slideLayout")? else {
        return Ok(());
    };
    let layout = super::list_pin::parse_part(pkg, &layout_part)?;
    if shows_master_shapes(&layout.root) {
        if let Some(master_part) = linked_part(pkg, &layout_part, "/slideMaster")? {
            let master = super::list_pin::parse_part(pkg, &master_part)?;
            paint_tree(pkg, &master_part, &master.root, rgb, bg, width, height, dpi)?;
        }
    }
    paint_tree(pkg, &layout_part, &layout.root, rgb, bg, width, height, dpi)
}

fn shows_master_shapes(root: &Element) -> bool {
    !matches!(
        root.attr("showMasterSp"),
        Some("0") | Some("false") | Some("FALSE")
    )
}

fn linked_part(pkg: &Package, source: &str, type_suffix: &str) -> Result<Option<String>, Error> {
    let rels = opc::Relationships::from_package(pkg, source)?;
    let Some(rel) = rels
        .rels
        .iter()
        .find(|rel| !rel.is_external() && rel.rel_type.ends_with(type_suffix))
    else {
        return Ok(None);
    };
    Ok(Some(opc::resolve_rel_target(source, &rel.target)?))
}

fn object_is_hidden(el: &Element) -> bool {
    const NV: &[&str] = &[
        "nvSpPr",
        "nvPicPr",
        "nvCxnSpPr",
        "nvGraphicFramePr",
        "nvGrpSpPr",
    ];
    NV.iter()
        .find_map(|name| {
            el.child_by_local(name)
                .and_then(|nv| nv.child_by_local("cNvPr"))
        })
        .and_then(|pr| pr.attr("hidden"))
        .is_some_and(|val| matches!(val, "1" | "true" | "True"))
}

fn visit(
    pkg: &Package,
    slide_part: &str,
    el: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    for child in el.element_children() {
        if object_is_hidden(child) {
            continue;
        }
        match child.local_name() {
            "nvGrpSpPr" | "grpSpPr" | "extLst" => {}
            "pic" => {
                blit_pic(pkg, slide_part, child, chain, rgb, width, height, dpi)?;
            }
            "cxnSp" => paint_cxn(pkg, slide_part, child, chain, rgb, width, height, dpi)?,
            "sp" => paint_sp(pkg, slide_part, child, chain, rgb, bg, width, height, dpi)?,
            "graphicFrame" => paint_frame(pkg, slide_part, child, chain, rgb, width, height, dpi)?,
            "grpSp" => {
                if group_turns(child) {
                    paint_rotated_group(
                        pkg, slide_part, child, chain, rgb, bg, width, height, dpi,
                    )?;
                } else {
                    let mut next = chain.to_vec();
                    next.push(super::layout_check::group_xfrm(child));
                    visit(pkg, slide_part, child, &next, rgb, bg, width, height, dpi)?;
                }
            }
            "contentPart" => {
                paint_content_part(pkg, slide_part, child, chain, rgb, width, height, dpi)?;
            }
            "AlternateContent" => {
                if let Some(choice) = child.child_by_local("Choice") {
                    visit(pkg, slide_part, choice, chain, rgb, bg, width, height, dpi)?;
                }
            }
            // 未知 spTree 子节点：跳过该对象，继续画其余页面。
            _ => {}
        }
    }
    Ok(())
}

fn paint_content_part(
    pkg: &Package,
    slide_part: &str,
    part: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(rid) = part.attr_local("id").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let ink_part = crate::opc::resolve_id(pkg, slide_part, rid)?;
    let bytes = pkg.get(&ink_part)?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    if !crate::ink::is_inkml_root(&doc.root) {
        // 非 InkML 的 contentPart：跳过该对象，继续画其余页面。
        return Ok(());
    }
    let Some(xfrm) = part.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    if cx <= 0 || cy <= 0 {
        return Ok(());
    }
    paint_inkml(&doc.root, rgb, width, height, dpi, x, y, cx, cy);
    Ok(())
}

#[derive(Clone, Copy)]
struct InkBrush {
    color: [u8; 3],
    width_px: f64,
}

fn paint_inkml(
    root: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
) {
    let (chan_max_x, chan_max_y, unit) = ink_context_space(root, box_cx, box_cy);
    let (min_x, max_x, min_y, max_y) = ink_fit_space(root, chan_max_x, chan_max_y);
    let default_brush = ink_brush(root, None, unit, chan_max_x, box_cx, dpi);
    for trace in ink_descendants(root)
        .into_iter()
        .filter(|el| el.local_name() == "trace")
    {
        let pts = ink_trace_points(
            trace, box_x, box_y, box_cx, box_cy, min_x, max_x, min_y, max_y, dpi,
        );
        if pts.len() < 2 {
            continue;
        }
        let brush = ink_brush(
            root,
            trace.attr_local("brushRef"),
            unit,
            chan_max_x,
            box_cx,
            dpi,
        )
        .or(default_brush);
        let Some(brush) = brush else {
            continue;
        };
        if brush.width_px <= 0.0 {
            continue;
        }
        stroke_open_polyline_union(
            rgb,
            width,
            height,
            &pts,
            brush.width_px,
            LineCapKind::Round,
            brush.color,
        );
    }
}

fn ink_descendants(el: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    fn walk<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
        for child in el.element_children() {
            out.push(child);
            walk(child, out);
        }
    }
    walk(el, &mut out);
    out
}

fn ink_context_space(root: &Element, box_cx: i64, box_cy: i64) -> (f64, f64, &'static str) {
    let mut unit = "himetric";
    let mut max_x = None;
    let mut max_y = None;
    for el in ink_descendants(root) {
        if el.local_name() == "channel" {
            let name = el.attr("name").unwrap_or("").to_ascii_uppercase();
            if let Some(u) = el.attr("units") {
                if name == "X" || name == "Y" {
                    unit = ink_unit_name(u);
                }
            }
            if let Some(max) = el.attr("max").and_then(|s| s.parse::<f64>().ok()) {
                if max > 0.0 {
                    if name == "X" {
                        max_x = Some(max);
                    } else if name == "Y" {
                        max_y = Some(max);
                    }
                }
            }
        }
    }
    let fallback_x = ink_extent_in_unit(box_cx, unit);
    let fallback_y = ink_extent_in_unit(box_cy, unit);
    (
        max_x.unwrap_or(fallback_x),
        max_y.unwrap_or(fallback_y),
        unit,
    )
}

fn ink_unit_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "in" | "inch" | "inches" => "in",
        "cm" | "centimeter" | "centimeters" => "cm",
        "mm" | "millimeter" | "millimeters" => "mm",
        "dev" | "device" => "dev",
        _ => "himetric",
    }
}

fn ink_extent_in_unit(ext_emu: i64, unit: &str) -> f64 {
    let ext = ext_emu as f64;
    match unit {
        "in" => ext / 914400.0,
        "cm" => ext / 360000.0,
        "mm" => ext / 36000.0,
        "dev" => 10000.0,
        _ => ext / 360.0,
    }
}

fn ink_brush(
    root: &Element,
    brush_ref: Option<&str>,
    unit: &str,
    max_x: f64,
    box_cx: i64,
    dpi: RenderDpi,
) -> Option<InkBrush> {
    let want = brush_ref.map(ink_ref_id);
    let mut found = None;
    for el in ink_descendants(root) {
        if el.local_name() != "brush" {
            continue;
        }
        let id = el.attr_local("id").map(ink_ref_id);
        if let Some(want) = want {
            if id != Some(want) {
                continue;
            }
        }
        let mut color = [0u8, 0, 0];
        let mut width_unit = unit;
        let mut width_val = None;
        for prop in ink_descendants(el) {
            if prop.local_name() != "brushProperty" {
                continue;
            }
            let name = prop.attr("name").unwrap_or("").to_ascii_lowercase();
            if name == "color" {
                if let Some(c) = ink_color(prop.attr("value").unwrap_or("")) {
                    color = c;
                }
            } else if name == "width" {
                width_val = prop.attr("value").and_then(|s| s.parse::<f64>().ok());
                if let Some(u) = prop.attr("units") {
                    width_unit = ink_unit_name(u);
                }
            }
        }
        let width_emu = ink_len_to_emu(width_val.unwrap_or(0.0), width_unit, max_x, box_cx);
        found = Some(InkBrush {
            color,
            width_px: emu_f(width_emu, dpi).max(0.0),
        });
        if want.is_some() {
            break;
        }
    }
    found.or(Some(InkBrush {
        color: [0, 0, 0],
        width_px: emu_f(ink_len_to_emu(100.0, "himetric", max_x, box_cx), dpi).max(0.0),
    }))
}

fn ink_ref_id(raw: &str) -> &str {
    raw.trim().trim_start_matches('#')
}

fn ink_color(raw: &str) -> Option<[u8; 3]> {
    let s = raw.trim().trim_start_matches('#');
    parse_rgb(s)
}

fn ink_len_to_emu(val: f64, unit: &str, max_x: f64, box_cx: i64) -> i64 {
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    let emu = match unit {
        "in" => val * 914400.0,
        "cm" => val * 360000.0,
        "mm" => val * 36000.0,
        "dev" if max_x > 0.0 => val / max_x * box_cx as f64,
        _ => val * 360.0,
    };
    emu.round().clamp(0.0, 100_000_000.0) as i64
}

fn ink_trace_nums(trace: &Element) -> Vec<f64> {
    let mut nums = Vec::new();
    for tok in trace
        .text_content()
        .split(|c: char| c == ',' || c.is_whitespace())
    {
        if tok.is_empty() {
            continue;
        }
        if let Ok(n) = tok.parse::<f64>() {
            nums.push(n);
        }
    }
    nums
}

fn ink_fit_space(root: &Element, chan_max_x: f64, chan_max_y: f64) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any = false;
    for trace in ink_descendants(root)
        .into_iter()
        .filter(|el| el.local_name() == "trace")
    {
        let nums = ink_trace_nums(trace);
        for pair in nums.chunks(2) {
            if pair.len() < 2 {
                break;
            }
            any = true;
            min_x = min_x.min(pair[0]);
            max_x = max_x.max(pair[0]);
            min_y = min_y.min(pair[1]);
            max_y = max_y.max(pair[1]);
        }
    }
    let (x0, x1) = if any && max_x > min_x {
        (min_x, max_x)
    } else {
        (0.0, chan_max_x)
    };
    let (y0, y1) = if any && max_y > min_y {
        (min_y, max_y)
    } else {
        (0.0, chan_max_y)
    };
    (x0, x1, y0, y1)
}

fn ink_trace_points(
    trace: &Element,
    box_x: i64,
    box_y: i64,
    box_cx: i64,
    box_cy: i64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    dpi: RenderDpi,
) -> Vec<(f64, f64)> {
    let nums = ink_trace_nums(trace);
    let mut pts = Vec::new();
    for pair in nums.chunks(2) {
        if pair.len() < 2 {
            break;
        }
        let x = ink_map(pair[0], box_x, box_cx, min_x, max_x, dpi);
        let y = ink_map(pair[1], box_y, box_cy, min_y, max_y, dpi);
        pts.push((x, y));
    }
    pts
}

fn ink_map(value: f64, origin: i64, ext: i64, min: f64, max: f64, dpi: RenderDpi) -> f64 {
    let span = max - min;
    let t = if span.abs() > f64::EPSILON {
        (value - min) / span
    } else {
        0.5
    };
    emu_f(origin, dpi) + t * emu_f(ext, dpi)
}

/// 不是 90 度倍数的组合旋转走 `paint_rotated_group`。翻转和直角倍数仍走整数换算。
fn group_turns(grp: &Element) -> bool {
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return false;
    };
    let Some(raw) = xfrm.attr("rot") else {
        return false;
    };
    raw.parse::<i64>()
        .ok()
        .is_none_or(|n| n.rem_euclid(5_400_000) != 0)
}

fn paint_rotated_group(
    pkg: &Package,
    slide_part: &str,
    grp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let deg = group_rot_deg(grp)?;
    let mut next = chain.to_vec();
    next.push(super::layout_check::group_xfrm(grp));
    if !rot_is_on(deg) {
        return visit(pkg, slide_part, grp, &next, rgb, bg, width, height, dpi);
    }
    let pix = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(unsupported)?;
    let mut black = vec![0u8; pix];
    let mut white = vec![255u8; pix];
    visit(
        pkg, slide_part, grp, &next, &mut black, bg, width, height, dpi,
    )?;
    visit(
        pkg, slide_part, grp, &next, &mut white, bg, width, height, dpi,
    )?;
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return Err(unsupported());
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx <= 0 || cy <= 0 {
        return Err(unsupported());
    }
    let dest_x = emu_px(x, dpi);
    let dest_y = emu_px(y, dpi);
    let dest_w = emu_px(cx, dpi);
    let dest_h = emu_px(cy, dpi);
    if dest_w <= 0 || dest_h <= 0 {
        return Err(unsupported());
    }
    let dest_w = dest_w as u32;
    let dest_h = dest_h as u32;
    let frame = recover_group_rgba(
        &black, &white, width, height, dest_x, dest_y, dest_w, dest_h,
    )?;
    let (rw, rh, px) = rotate_rgba(&frame.px, frame.w, frame.h, deg)?;
    let cxp = dest_x as f64 + f64::from(dest_w) / 2.0;
    let cyp = dest_y as f64 + f64::from(dest_h) / 2.0;
    let ox = (cxp - f64::from(rw) / 2.0).round() as i32;
    let oy = (cyp - f64::from(rh) / 2.0).round() as i32;
    blit_image_window(
        rgb,
        width,
        height,
        ox,
        oy,
        rw,
        rh,
        &Rgba { w: rw, h: rh, px },
        0,
        0,
        |_, _| 255,
    );
    Ok(())
}

fn group_rot_deg(grp: &Element) -> Result<f64, Error> {
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return Ok(0.0);
    };
    match xfrm.attr("rot") {
        None => Ok(0.0),
        Some(raw) => {
            let n: i64 = raw.parse().map_err(|_| unsupported())?;
            Ok(n as f64 / 60_000.0)
        }
    }
}

fn recover_group_rgba(
    black: &[u8],
    white: &[u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Rgba, Error> {
    let expect = (dest_w as usize)
        .checked_mul(dest_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    let mut px = vec![0u8; expect];
    for row in 0..dest_h {
        let y = dest_y + row as i32;
        for col in 0..dest_w {
            let x = dest_x + col as i32;
            if y < 0 || x < 0 || y >= height as i32 || x >= width as i32 {
                continue;
            }
            let si = ((y as usize) * (width as usize) + x as usize) * 3;
            let br = black[si];
            let bg = black[si + 1];
            let bb = black[si + 2];
            let wr = white[si];
            let wg = white[si + 1];
            let wb = white[si + 2];
            let da = (i32::from(wr) - i32::from(br) + i32::from(wg) - i32::from(bg)
                + i32::from(wb)
                - i32::from(bb))
                / 3;
            let alpha = (255 - da.clamp(0, 255)) as u8;
            if alpha == 0 {
                continue;
            }
            let (r, g, b) = if alpha == 255 {
                (br, bg, bb)
            } else {
                (
                    unpremultiply(br, alpha),
                    unpremultiply(bg, alpha),
                    unpremultiply(bb, alpha),
                )
            };
            let i = ((row as usize) * (dest_w as usize) + col as usize) * 4;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
            px[i + 3] = alpha;
        }
    }
    Ok(Rgba {
        w: dest_w,
        h: dest_h,
        px,
    })
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    ((u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha)) as u8
}

fn map_box(xfrm: &Element, chain: &[super::layout_check::GroupXfrm]) -> (i64, i64, i64, i64) {
    let (x, y, cx, cy) = xfrm_box(xfrm);
    super::layout_check::map_emu(x, y, cx, cy, chain)
}

/// 矩形、椭圆、圆角矩形、常见多边形预设和里面的文字。描边、半透明或转角对不上的矩形整块留空，页继续画。不能求值的自定义路径或未打包官方定义的预设让整页失败。
fn paint_sp(
    pkg: &Package,
    part: &str,
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(sp_pr) = sp.child_by_local("spPr") else {
        return Ok(());
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    match prst {
        "rect" => paint_rect(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi),
        "ellipse" => paint_ellipse(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi),
        "roundRect" => paint_round(pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi),
        "line" | "lineInv" | "straightConnector1" => {
            paint_line(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        "bentConnector2" | "bentConnector3" | "bentConnector4" | "bentConnector5" => {
            paint_elbow(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        "curvedConnector2" | "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            paint_curve(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)
        }
        _ => paint_preset_geom(
            pkg, part, sp, sp_pr, prst, chain, rgb, bg, width, height, dpi,
        ),
    }
}

/// 常见多边形、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见标注预设：
/// 不透明纯色或没有颜色变换的主题色填充。
/// 顶点按默认或仅含 `val N` 的 adj 计算，可按 flip 与任意旋转绕框中心变换。
/// 环形按偶奇规则留出内孔。弧形的填充按扇形来画，有简单实线时另描弧线。
/// 带引出线的边框标注在有简单实线时画出引出线。
/// 两停点线性渐变（含非直角）和两停点 `circle`/`rect`/`shape` 路径渐变（`a:path`）以及 blipFill（简单拉伸、平铺或非负 fillRect 内缩）会画（含旋转或翻转，按局部框取样，残差不自动标通过）。正交正面相机下的顶棱台和常见挤出侧壁会画，残差不自动标通过；`scene3d` / `sp3d` 不再仅因此整页失败。不能求值的自定义路径或未打包官方定义的预设，整页失败。可解析的外阴影、常见发光和常见垂直映像会画在填充下面，残差不自动标通过。不透明的两种纯色预设图案会画，残差不自动标通过。常见柔化边缘会按半径模糊形状边缘。常见内阴影会按模糊、偏移和颜色叠在填充上。预设阴影会把 shdw1–shdw20 映射为已落地的外阴影并画在填充下面（含缩放或倾斜的预设）。带缩放或倾斜的外阴影和带缩放或倾斜的映像也会画。连接符上已覆盖的效果同样会画。
/// 简单描边可省略不画。
fn paint_preset_geom(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    prst: &str,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(());
    }
    let geom = sp_pr.child_by_local("prstGeom");
    let layers = if prst.is_empty() {
        super::geom_path::cust_geom_layers(sp_pr, wf, hf)?.ok_or_else(unsupported)?
    } else if let Some(shape) = preset_shape(prst, wf, hf, geom) {
        vec![super::geom_path::GeomLayer {
            rings: shape.rings,
            strokes: shape.strokes,
            fill: super::geom_path::FillShade::Norm,
        }]
    } else if let Some(result) = super::geom_path::official_preset_layers(prst, wf, hf, geom) {
        result?
    } else {
        return Err(unsupported());
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let ang = rot_radians(xfrm.attr("rot"))?;
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map_pts = |local: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        let mut pts = Vec::with_capacity(local.len());
        for (px, py) in local {
            let mut qx = xf + px;
            let mut qy = yf + py;
            if flip_h {
                qx = 2.0 * cxp - qx;
            }
            if flip_v {
                qy = 2.0 * cyp - qy;
            }
            pts.push(rotate_about(qx, qy, cxp, cyp, ang));
        }
        pts
    };
    let layers: Vec<super::geom_path::GeomLayer> = layers
        .into_iter()
        .map(|layer| super::geom_path::GeomLayer {
            rings: layer.rings.into_iter().map(&map_pts).collect(),
            strokes: layer.strokes.into_iter().map(&map_pts).collect(),
            fill: layer.fill,
        })
        .collect();
    paint_geom_layers(
        pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &effects, &layers, ang, xf, yf, wf, hf,
        flip_h, flip_v,
    )?;
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if tw > 0 && th > 0 {
        paint_tx(pkg, part, sp, tx, ty, tw, th, rgb, width, height, dpi);
    }
    Ok(())
}

fn preset_fill_color(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
) -> Result<Option<[u8; 3]>, Error> {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(fill) {
            return Ok(Some(color));
        }
        if let Some(clr) = only_child(fill) {
            if let Some((color, alpha)) = color_rgba(pkg, part, clr) {
                if alpha == 255 {
                    return Ok(Some(color));
                }
            }
        }
        return Err(unsupported());
    }
    if sp_pr.child_by_local("gradFill").is_some()
        || sp_pr.child_by_local("blipFill").is_some()
        || sp_pr.child_by_local("pattFill").is_some()
    {
        return Err(unsupported());
    }
    Ok(style_plain_fill(pkg, part, sp))
}

fn av_val(geom: Option<&Element>, name: &str, default: i64) -> i64 {
    let Some(geom) = geom else {
        return default;
    };
    let Some(av) = geom.child_by_local("avLst") else {
        return default;
    };
    for gd in av.element_children() {
        if gd.local_name() != "gd" {
            continue;
        }
        if gd.attr("name") != Some(name) {
            continue;
        }
        let Some(fmla) = gd.attr("fmla") else {
            continue;
        };
        let Some(rest) = fmla.strip_prefix("val ") else {
            continue;
        };
        if let Ok(v) = rest.trim().parse::<i64>() {
            return v;
        }
    }
    default
}

fn pin(v: i64, lo: i64, hi: i64) -> i64 {
    v.max(lo).min(hi)
}

struct PresetShape {
    rings: Vec<Vec<(f64, f64)>>,
    strokes: Vec<Vec<(f64, f64)>>,
}

fn preset_shape(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> Option<PresetShape> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    if let Some(shape) = rounded_arc_or_callout(prst, w, h, geom) {
        return Some(shape);
    }
    let pts = preset_polygon(prst, w, h, geom)?;
    Some(PresetShape {
        rings: vec![pts],
        strokes: Vec::new(),
    })
}

fn filled_ring(pts: Vec<(f64, f64)>) -> PresetShape {
    PresetShape {
        rings: vec![pts],
        strokes: Vec::new(),
    }
}

fn simple_preset_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<([u8; 3], f64)> {
    if line_is_clear(sp_pr) {
        return None;
    }
    line_stroke(pkg, part, sp, sp_pr, dpi)
        .ok()
        .filter(|(_, width)| *width > 0.0)
}

const OOXML_CIRCLE: f64 = 21_600_000.0;

fn emu_rad(ang: f64) -> f64 {
    ang * std::f64::consts::PI / 10_800_000.0
}

fn choose(cond: f64, yes: f64, no: f64) -> f64 {
    if cond > 0.0 {
        yes
    } else {
        no
    }
}

/// Intersection of a ray at an OOXML angle (clockwise from 3 o'clock, y down)
/// with an axis-aligned ellipse of radii `rx`, `ry`.
fn ellipse_offset(rx: f64, ry: f64, ang: f64) -> (f64, f64) {
    if rx.abs() < 1e-12 && ry.abs() < 1e-12 {
        return (0.0, 0.0);
    }
    let (s, c) = emu_rad(ang).sin_cos();
    let wt = rx * s;
    let ht = ry * c;
    let hyp = (ht * ht + wt * wt).sqrt();
    if hyp < 1e-12 {
        (0.0, 0.0)
    } else {
        (rx * ht / hyp, ry * wt / hyp)
    }
}

fn ellipse_point(cx: f64, cy: f64, rx: f64, ry: f64, ang: f64) -> (f64, f64) {
    let (dx, dy) = ellipse_offset(rx, ry, ang);
    (cx + dx, cy + dy)
}

fn arc_steps(rx: f64, ry: f64, sw: f64) -> usize {
    let r = rx.abs().max(ry.abs()).max(1.0);
    let len = r * emu_rad(sw).abs();
    (len / 1.25).ceil().clamp(8.0, 128.0) as usize
}

fn append_arc(pts: &mut Vec<(f64, f64)>, rx: f64, ry: f64, st: f64, sw: f64) {
    let Some(&(sx, sy)) = pts.last() else {
        return;
    };
    if rx.abs() < 1e-9 && ry.abs() < 1e-9 {
        return;
    }
    let (dx, dy) = ellipse_offset(rx, ry, st);
    let cx = sx - dx;
    let cy = sy - dy;
    let n = arc_steps(rx, ry, sw);
    for i in 1..=n {
        let ang = st + sw * (i as f64) / (n as f64);
        pts.push(ellipse_point(cx, cy, rx, ry, ang));
    }
}

fn sweep_between(st: f64, en: f64) -> f64 {
    let st = pin_ang(st);
    let en = pin_ang(en);
    let sw = en - st;
    if sw > 0.0 {
        sw
    } else {
        sw + OOXML_CIRCLE
    }
}

fn pin_ang(v: f64) -> f64 {
    v.clamp(0.0, 21_599_999.0)
}

fn ellipse_ring(cx: f64, cy: f64, rx: f64, ry: f64, clockwise: bool) -> Vec<(f64, f64)> {
    let n = arc_steps(rx, ry, OOXML_CIRCLE);
    let sign = if clockwise { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let ang = sign * OOXML_CIRCLE * (i as f64) / (n as f64);
            ellipse_point(cx, cy, rx, ry, ang)
        })
        .collect()
}

fn pie_ring(w: f64, h: f64, st: f64, sw: f64) -> Vec<(f64, f64)> {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let mut pts = vec![ellipse_point(cx, cy, rx, ry, st)];
    append_arc(&mut pts, rx, ry, st, sw);
    pts.push((cx, cy));
    pts
}

fn rounded_arc_or_callout(
    prst: &str,
    w: f64,
    h: f64,
    geom: Option<&Element>,
) -> Option<PresetShape> {
    let ss = w.min(h);
    Some(match prst {
        "round1Rect" => filled_ring(round1_rect_poly(w, h, ss, geom)),
        "round2SameRect" => filled_ring(round2_same_rect_poly(w, h, ss, geom)),
        "round2DiagRect" => filled_ring(round2_diag_rect_poly(w, h, ss, geom)),
        "snipRoundRect" => filled_ring(snip_round_rect_poly(w, h, ss, geom)),
        "pie" => {
            let st = pin_ang(av_val(geom, "adj1", 0) as f64);
            let en = pin_ang(av_val(geom, "adj2", 16_200_000) as f64);
            filled_ring(pie_ring(w, h, st, sweep_between(st, en)))
        }
        "arc" => {
            let st = pin_ang(av_val(geom, "adj1", 16_200_000) as f64);
            let en = pin_ang(av_val(geom, "adj2", 0) as f64);
            let sw = sweep_between(st, en);
            let cx = w * 0.5;
            let cy = h * 0.5;
            let rx = w * 0.5;
            let ry = h * 0.5;
            let mut stroke = vec![ellipse_point(cx, cy, rx, ry, st)];
            append_arc(&mut stroke, rx, ry, st, sw);
            PresetShape {
                rings: vec![pie_ring(w, h, st, sw)],
                strokes: vec![stroke],
            }
        }
        "donut" => donut_shape(w, h, ss, geom),
        "blockArc" => filled_ring(block_arc_poly(w, h, ss, geom)),
        "wedgeRectCallout" => filled_ring(wedge_rect_callout_poly(w, h, ss, geom, false)),
        "wedgeRoundRectCallout" => filled_ring(wedge_rect_callout_poly(w, h, ss, geom, true)),
        "wedgeEllipseCallout" => filled_ring(wedge_ellipse_callout_poly(w, h, geom)),
        "borderCallout1" | "borderCallout2" | "borderCallout3" => {
            border_callout_shape(prst, w, h, geom)
        }
        _ => return None,
    })
}

fn corner_radius(ss: f64, adj: i64) -> f64 {
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    (ss * a).min(ss * 0.5)
}

fn round1_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let dx1 = corner_radius(ss, av_val(geom, "adj", 16_667));
    let x1 = (w - dx1).max(0.0);
    let mut pts = vec![(0.0, 0.0), (x1, 0.0)];
    append_arc(&mut pts, dx1, dx1, 16_200_000.0, 5_400_000.0);
    pts.push((w, h));
    pts.push((0.0, h));
    pts
}

fn round2_same_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let tx1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let bx1 = corner_radius(ss, av_val(geom, "adj2", 0));
    let tx2 = (w - tx1).max(0.0);
    let by1 = (h - bx1).max(0.0);
    let mut pts = vec![(tx1, 0.0), (tx2, 0.0)];
    append_arc(&mut pts, tx1, tx1, 16_200_000.0, 5_400_000.0);
    pts.push((w, by1));
    append_arc(&mut pts, bx1, bx1, 0.0, 5_400_000.0);
    pts.push((bx1, h));
    append_arc(&mut pts, bx1, bx1, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, tx1));
    append_arc(&mut pts, tx1, tx1, 10_800_000.0, 5_400_000.0);
    pts
}

fn round2_diag_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let x1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let a = corner_radius(ss, av_val(geom, "adj2", 0));
    let x2 = (w - a).max(0.0);
    let y1 = (h - x1).max(0.0);
    let mut pts = vec![(x1, 0.0), (x2, 0.0)];
    append_arc(&mut pts, a, a, 16_200_000.0, 5_400_000.0);
    pts.push((w, y1));
    append_arc(&mut pts, x1, x1, 0.0, 5_400_000.0);
    pts.push((a, h));
    append_arc(&mut pts, a, a, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, x1));
    append_arc(&mut pts, x1, x1, 10_800_000.0, 5_400_000.0);
    pts
}

fn snip_round_rect_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let x1 = corner_radius(ss, av_val(geom, "adj1", 16_667));
    let dx2 = corner_radius(ss, av_val(geom, "adj2", 16_667));
    let x2 = (w - dx2).max(0.0);
    let mut pts = vec![(x1, 0.0), (x2, 0.0), (w, dx2), (w, h), (0.0, h), (0.0, x1)];
    append_arc(&mut pts, x1, x1, 10_800_000.0, 5_400_000.0);
    pts
}

fn donut_shape(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> PresetShape {
    let a = pin(av_val(geom, "adj", 25_000), 0, 50_000) as f64 / 100_000.0;
    let dr = ss * a;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let irx = (rx - dr).max(0.0);
    let iry = (ry - dr).max(0.0);
    let mut rings = vec![ellipse_ring(cx, cy, rx, ry, true)];
    if irx > 1e-6 && iry > 1e-6 {
        rings.push(ellipse_ring(cx, cy, irx, iry, false));
    }
    PresetShape {
        rings,
        strokes: Vec::new(),
    }
}

fn block_arc_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let st = pin_ang(av_val(geom, "adj1", 10_800_000) as f64);
    let en = pin_ang(av_val(geom, "adj2", 0) as f64);
    let sw = sweep_between(st, en);
    let a3 = pin(av_val(geom, "adj3", 25_000), 0, 50_000) as f64 / 100_000.0;
    let dr = ss * a3;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let irx = (rx - dr).max(0.0);
    let iry = (ry - dr).max(0.0);
    let mut pts = vec![ellipse_point(cx, cy, rx, ry, st)];
    append_arc(&mut pts, rx, ry, st, sw);
    pts.push(ellipse_point(cx, cy, irx, iry, en));
    append_arc(&mut pts, irx, iry, en, -sw);
    pts
}

fn wedge_rect_callout_poly(
    w: f64,
    h: f64,
    ss: f64,
    geom: Option<&Element>,
    rounded: bool,
) -> Vec<(f64, f64)> {
    let g = wedge_guides(w, h, geom);
    let u1 = if rounded {
        corner_radius(ss, av_val(geom, "adj3", 16_667))
    } else {
        0.0
    };
    if !rounded || u1 <= 1e-9 {
        return vec![
            (0.0, 0.0),
            (g.x1, 0.0),
            (g.xt, g.yt),
            (g.x2, 0.0),
            (w, 0.0),
            (w, g.y1),
            (g.xr, g.yr),
            (w, g.y2),
            (w, h),
            (g.x2, h),
            (g.xb, g.yb),
            (g.x1, h),
            (0.0, h),
            (0.0, g.y2),
            (g.xl, g.yl),
            (0.0, g.y1),
        ];
    }
    let u2 = (w - u1).max(0.0);
    let v2 = (h - u1).max(0.0);
    let mut pts = vec![(0.0, u1)];
    append_arc(&mut pts, u1, u1, 10_800_000.0, 5_400_000.0);
    pts.push((g.x1, 0.0));
    pts.push((g.xt, g.yt));
    pts.push((g.x2, 0.0));
    pts.push((u2, 0.0));
    append_arc(&mut pts, u1, u1, 16_200_000.0, 5_400_000.0);
    pts.push((w, g.y1));
    pts.push((g.xr, g.yr));
    pts.push((w, g.y2));
    pts.push((w, v2));
    append_arc(&mut pts, u1, u1, 0.0, 5_400_000.0);
    pts.push((g.x2, h));
    pts.push((g.xb, g.yb));
    pts.push((g.x1, h));
    pts.push((u1, h));
    append_arc(&mut pts, u1, u1, 5_400_000.0, 5_400_000.0);
    pts.push((0.0, g.y2));
    pts.push((g.xl, g.yl));
    pts.push((0.0, g.y1));
    pts
}

struct WedgeGuides {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
    xt: f64,
    yt: f64,
    xb: f64,
    yb: f64,
    xl: f64,
    yl: f64,
    xr: f64,
    yr: f64,
}

fn wedge_guides(w: f64, h: f64, geom: Option<&Element>) -> WedgeGuides {
    let dx_pos = w * av_val(geom, "adj1", -20_833) as f64 / 100_000.0;
    let dy_pos = h * av_val(geom, "adj2", 62_500) as f64 / 100_000.0;
    let hc = w * 0.5;
    let vc = h * 0.5;
    let x_pos = hc + dx_pos;
    let y_pos = vc + dy_pos;
    let dq = dx_pos * h / w.max(1e-12);
    let dz = dy_pos.abs() - dq.abs();
    let x1 = w * choose(dx_pos, 7.0, 2.0) / 12.0;
    let x2 = w * choose(dx_pos, 10.0, 5.0) / 12.0;
    let y1 = h * choose(dy_pos, 7.0, 2.0) / 12.0;
    let y2 = h * choose(dy_pos, 10.0, 5.0) / 12.0;
    let t1 = choose(dx_pos, 0.0, x_pos);
    let xl = choose(dz, 0.0, t1);
    let t2 = choose(dy_pos, x1, x_pos);
    let xt = choose(dz, t2, x1);
    let t3 = choose(dx_pos, x_pos, w);
    let xr = choose(dz, w, t3);
    let t4 = choose(dy_pos, x_pos, x1);
    let xb = choose(dz, t4, x1);
    let t5 = choose(dx_pos, y1, y_pos);
    let yl = choose(dz, y1, t5);
    let t6 = choose(dy_pos, 0.0, y_pos);
    let yt = choose(dz, t6, 0.0);
    let t7 = choose(dx_pos, y_pos, y1);
    let yr = choose(dz, y1, t7);
    let t8 = choose(dy_pos, y_pos, h);
    let yb = choose(dz, t8, h);
    WedgeGuides {
        x1,
        x2,
        y1,
        y2,
        xt,
        yt,
        xb,
        yb,
        xl,
        yl,
        xr,
        yr,
    }
}

fn wedge_ellipse_callout_poly(w: f64, h: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let dx_pos = w * av_val(geom, "adj1", -20_833) as f64 / 100_000.0;
    let dy_pos = h * av_val(geom, "adj2", 62_500) as f64 / 100_000.0;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let x_pos = cx + dx_pos;
    let y_pos = cy + dy_pos;
    // Official: pang = at2(dxPos*h, dyPos*w); start/end points use cos/sin (parametric).
    let pang_emu = (dy_pos * w).atan2(dx_pos * h) * 10_800_000.0 / std::f64::consts::PI;
    let st = pang_emu + 660_000.0;
    let en = pang_emu - 660_000.0;
    let (s1, c1) = emu_rad(st).sin_cos();
    let (s2, c2) = emu_rad(en).sin_cos();
    let (dx1, dy1) = (rx * c1, ry * s1);
    let (dx2, dy2) = (rx * c2, ry * s2);
    let st1 = dy1.atan2(dx1) * 10_800_000.0 / std::f64::consts::PI;
    let en1 = dy2.atan2(dx2) * 10_800_000.0 / std::f64::consts::PI;
    let sw1 = en1 - st1;
    let sw = if sw1 > 0.0 { sw1 } else { sw1 + OOXML_CIRCLE };
    let mut pts = vec![(x_pos, y_pos), (cx + dx1, cy + dy1)];
    append_arc(&mut pts, rx, ry, st1, sw);
    pts
}

fn border_callout_shape(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> PresetShape {
    let point = |adj_y: &str, def_y: i64, adj_x: &str, def_x: i64| -> (f64, f64) {
        (
            w * av_val(geom, adj_x, def_x) as f64 / 100_000.0,
            h * av_val(geom, adj_y, def_y) as f64 / 100_000.0,
        )
    };
    let mut leader = vec![
        point("adj1", 18_750, "adj2", -8_333),
        point("adj3", 112_500, "adj4", -38_333),
    ];
    if prst != "borderCallout1" {
        leader = vec![
            point("adj1", 18_750, "adj2", -8_333),
            point("adj3", 18_750, "adj4", -16_667),
        ];
        if prst == "borderCallout2" {
            leader.push(point("adj5", 112_500, "adj6", -46_667));
        } else {
            leader.push(point("adj5", 100_000, "adj6", -16_667));
            leader.push(point("adj7", 112_963, "adj8", -8_333));
        }
    }
    PresetShape {
        rings: vec![vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]],
        strokes: vec![leader],
    }
}

fn fill_rings(rgb: &mut [u8], width: u32, height: u32, rings: &[Vec<(f64, f64)>], color: [u8; 3]) {
    fill_rings_rgba(rgb, width, height, rings, color, 255);
}

fn fill_rings_rgba(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    color: [u8; 3],
    alpha: u8,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    if alpha == 255 {
        fill_poly_parts(rgb, width, height, &parts, color);
        return;
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return;
    };
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
            blend_src_over(rgb, width, height, px, py, color, cov);
        }
    }
}

fn fill_rings_pattern(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    origin_x: f64,
    origin_y: f64,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in &parts {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let min_x = min_x.floor() as i32 - 1;
    let max_x = max_x.ceil() as i32 + 1;
    let min_y = min_y.floor() as i32 - 1;
    let max_y = max_y.ceil() as i32 + 1;
    let dpi_f = dpi.get();
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, &parts);
            if cov > 0 {
                let lx = ((px as f64 + 0.5) - origin_x).floor() as i32;
                let ly = ((py as f64 + 0.5) - origin_y).floor() as i32;
                let (color, alpha) = patt.color_alpha_at(lx, ly, dpi_f);
                blend_pattern(rgb, width, height, px, py, color, alpha, cov);
            }
        }
    }
}

fn fill_rings_gradient(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[Vec<(f64, f64)>],
    grad: &LinearGrad,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) {
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return;
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return;
    };
    let gw = box_w.round().clamp(1.0, 100_000.0) as i32;
    let gh = box_h.round().clamp(1.0, 100_000.0) as i32;
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    let outline =
        shape_path_local_rings(grad, rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v);
    let translucent = grad_is_translucent(grad);
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let col = (lx - box_x).floor() as i32;
            let row = (ly - box_y).floor() as i32;
            if translucent {
                let (color, alpha) = grad_at_f_ex(grad, col, row, gw, gh, outline.as_deref());
                let a = alpha * (f64::from(cov) / 255.0);
                blend_f(rgb, width, height, px, py, color, a);
            } else {
                let (color, alpha) = grad_at_ex(grad, col, row, gw, gh, outline.as_deref());
                blend(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    color,
                    cover_byte(1.0, alpha).min(cov),
                );
            }
        }
    }
}

fn paint_rings_blip(
    pkg: &Package,
    part: &str,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Result<(), Error> {
    if box_w <= 0.0 || box_h <= 0.0 {
        return Ok(());
    }
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    if parts.is_empty() {
        return Ok(());
    }
    let Some((min_x, min_y, max_x, max_y)) = rings_pixel_bounds(&parts) else {
        return Ok(());
    };
    let Some(prepared) = prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)?
    else {
        return Ok(());
    };
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts);
            if cov == 0 {
                continue;
            }
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let Some((color, alpha)) = sample_prepared_blip(&prepared, lx, ly) else {
                continue;
            };
            blend(
                rgb,
                width,
                height,
                px,
                py,
                color,
                cover_byte(1.0, alpha).min(cov),
            );
        }
    }
    Ok(())
}

fn rings_pixel_bounds(parts: &[&[(f64, f64)]]) -> Option<(i32, i32, i32, i32)> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in parts {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return None;
    }
    Some((
        min_x.floor() as i32 - 1,
        min_y.floor() as i32 - 1,
        max_x.ceil() as i32 + 1,
        max_y.ceil() as i32 + 1,
    ))
}

fn parse_patt_fill(
    pkg: &Package,
    part: &str,
    fill: &Element,
) -> Result<super::pattern_fill::PatternFill, Error> {
    let prst = fill.attr("prst").ok_or_else(unsupported)?;
    let prst = super::pattern_fill::PatternPreset::parse(prst).ok_or_else(unsupported)?;
    let (fg, fg_a) =
        patt_slot_color(pkg, part, fill.child_by_local("fgClr"))?.unwrap_or(([0, 0, 0], 255));
    let (bg, bg_a) =
        patt_slot_color(pkg, part, fill.child_by_local("bgClr"))?.unwrap_or(([255, 255, 255], 255));
    Ok(super::pattern_fill::PatternFill {
        prst,
        fg,
        bg,
        fg_a,
        bg_a,
    })
}

fn patt_slot_color(
    pkg: &Package,
    part: &str,
    slot: Option<&Element>,
) -> Result<Option<([u8; 3], u8)>, Error> {
    let Some(slot) = slot else {
        return Ok(None);
    };
    let Some(clr) = only_child(slot) else {
        return Err(unsupported());
    };
    color_rgba(pkg, part, clr).ok_or_else(unsupported).map(Some)
}

fn blend_pattern(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    alpha: u8,
    cov: u8,
) {
    let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
    if alpha == 255 {
        blend(rgb, width, height, x, y, color, cov);
    } else {
        blend_src_over(rgb, width, height, x, y, color, cov);
    }
}

fn paint_patt_box(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
) {
    paint_patt_covered(rgb, width, height, x, y, w, h, patt, dpi, |_, _| 255);
}

fn paint_patt_covered(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    cover: impl Fn(i32, i32) -> u8,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let dpi_f = dpi.get();
    let x1 = x.saturating_add(w);
    let y1 = y.saturating_add(h);
    for py in y..y1 {
        for px in x..x1 {
            let cov = cover(px, py);
            if cov > 0 {
                let (color, alpha) = patt.color_alpha_at(px - x, py - y, dpi_f);
                blend_pattern(rgb, width, height, px, py, color, alpha, cov);
            }
        }
    }
}

fn fill_poly_parts(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rings: &[&[(f64, f64)]],
    color: [u8; 3],
) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pts in rings {
        for p in *pts {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let min_x = min_x.floor() as i32 - 1;
    let min_y = min_y.floor() as i32 - 1;
    let max_x = max_x.ceil() as i32 + 1;
    let max_y = max_y.ceil() as i32 + 1;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, rings);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn poly_cover_rings(x: f64, y: f64, rings: &[&[(f64, f64)]]) -> u8 {
    let mut inside = false;
    let mut min_d = f64::INFINITY;
    for pts in rings {
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[j];
            if ((a.1 > y) != (b.1 > y)) && (x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1 + 1e-15) + a.0)
            {
                inside = !inside;
            }
            min_d = min_d.min(dist_to_seg(x, y, a, b));
            j = i;
        }
    }
    if inside {
        if min_d >= 0.5 {
            255
        } else {
            ((min_d + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8
        }
    } else if min_d >= 0.5 {
        0
    } else {
        ((0.5 - min_d) * 255.0).round().clamp(0.0, 255.0) as u8
    }
}

fn preset_polygon(prst: &str, w: f64, h: f64, geom: Option<&Element>) -> Option<Vec<(f64, f64)>> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let ss = w.min(h);
    Some(match prst {
        "triangle" => {
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            vec![(w * adj, 0.0), (w, h), (0.0, h)]
        }
        "rtTriangle" => vec![(0.0, 0.0), (w, h), (0.0, h)],
        "diamond" | "flowChartDecision" => {
            vec![(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)]
        }
        "parallelogram" | "flowChartInputOutput" => {
            let adj = pin(av_val(geom, "adj", 25_000), 0, 100_000) as f64 / 100_000.0;
            let x = (w * adj).min(w);
            vec![(x, 0.0), (w, 0.0), (w - x, h), (0.0, h)]
        }
        "trapezoid" => {
            let adj = pin(av_val(geom, "adj", 25_000), 0, 50_000) as f64 / 100_000.0;
            let x = (w * adj).min(w / 2.0);
            vec![(x, 0.0), (w - x, 0.0), (w, h), (0.0, h)]
        }
        "flowChartProcess" => vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        "flowChartExtract" => vec![(w / 2.0, 0.0), (w, h), (0.0, h)],
        "flowChartMerge" => vec![(0.0, 0.0), (w, 0.0), (w / 2.0, h)],
        "pentagon" => regular_poly(5, w, h),
        "hexagon" => {
            let adj = pin(av_val(geom, "adj", 25_000), 0, 50_000) as f64 / 100_000.0;
            let x = (w * adj).min(w / 2.0);
            vec![
                (x, 0.0),
                (w - x, 0.0),
                (w, h / 2.0),
                (w - x, h),
                (x, h),
                (0.0, h / 2.0),
            ]
        }
        "heptagon" => regular_poly(7, w, h),
        "octagon" => {
            let adj = pin(av_val(geom, "adj", 29_289), 0, 50_000) as f64 / 100_000.0;
            let a = (ss * adj).min(w / 2.0).min(h / 2.0);
            vec![
                (a, 0.0),
                (w - a, 0.0),
                (w, a),
                (w, h - a),
                (w - a, h),
                (a, h),
                (0.0, h - a),
                (0.0, a),
            ]
        }
        "decagon" => regular_poly(10, w, h),
        "dodecagon" => regular_poly(12, w, h),
        "star4" => star_poly(4, w, h, av_val(geom, "adj", 12_500)),
        "star5" => star_poly(5, w, h, av_val(geom, "adj", 19_047)),
        "star6" => star_poly(6, w, h, av_val(geom, "adj", 28_868)),
        "star8" => star_poly(8, w, h, av_val(geom, "adj", 37_500)),
        "star16" => star_poly(16, w, h, av_val(geom, "adj", 37_500)),
        "star24" => star_poly(24, w, h, av_val(geom, "adj", 37_500)),
        "star32" => star_poly(32, w, h, av_val(geom, "adj", 37_500)),
        "plus" => plus_poly(w, h, ss, av_val(geom, "adj", 25_000)),
        "homePlate" => {
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            let tip = (ss * adj).min(w);
            let x = w - tip;
            vec![(0.0, 0.0), (x, 0.0), (w, h / 2.0), (x, h), (0.0, h)]
        }
        "chevron" => {
            let adj = pin(av_val(geom, "adj", 50_000), 0, 100_000) as f64 / 100_000.0;
            let x = (w * adj).min(w);
            vec![
                (0.0, 0.0),
                (x, 0.0),
                (w, h / 2.0),
                (x, h),
                (0.0, h),
                (w - x, h / 2.0),
            ]
        }
        "rightArrow" => right_arrow_poly(w, h, ss, geom, false),
        "leftArrow" => mirror_h(right_arrow_poly(w, h, ss, geom, false), w),
        "upArrow" => mirror_v(swap_xy(right_arrow_poly(h, w, ss, geom, false)), h),
        "downArrow" => swap_xy(right_arrow_poly(h, w, ss, geom, false)),
        "leftRightArrow" => left_right_arrow_poly(w, h, ss, geom),
        "upDownArrow" => swap_xy(left_right_arrow_poly(h, w, ss, geom)),
        "quadArrow" => quad_arrow_poly(w, h, ss, geom),
        "notchedRightArrow" => right_arrow_poly(w, h, ss, geom, true),
        "lightningBolt" => lightning_poly(w, h),
        "snip1Rect" => {
            let a = snip_len(ss, av_val(geom, "adj", 16_667), w, h);
            vec![(0.0, 0.0), (w - a, 0.0), (w, a), (w, h), (0.0, h)]
        }
        "snip2SameRect" => {
            let a = snip_len(ss, av_val(geom, "adj", 16_667), w, h);
            vec![(a, 0.0), (w - a, 0.0), (w, a), (w, h), (0.0, h), (0.0, a)]
        }
        "snip2DiagRect" => {
            let a1 = snip_len(ss, av_val(geom, "adj1", 16_667), w, h);
            let a2 = snip_len(ss, av_val(geom, "adj2", 16_667), w, h);
            vec![
                (a1, 0.0),
                (w, 0.0),
                (w, h - a2),
                (w - a2, h),
                (0.0, h),
                (0.0, a1),
            ]
        }
        _ => return None,
    })
}

fn snip_len(ss: f64, adj: i64, w: f64, h: f64) -> f64 {
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    (ss * a).min(w).min(h)
}

fn regular_poly(n: u32, w: f64, h: f64) -> Vec<(f64, f64)> {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    (0..n)
        .map(|i| {
            let ang =
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (n as f64);
            (cx + rx * ang.cos(), cy + ry * ang.sin())
        })
        .collect()
}

fn star_poly(n: u32, w: f64, h: f64, adj: i64) -> Vec<(f64, f64)> {
    let inner = pin(adj, 0, 50_000) as f64 / 50_000.0;
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let count = n * 2;
    (0..count)
        .map(|i| {
            let ang = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64) / (n as f64);
            let r = if i % 2 == 0 { 1.0 } else { inner };
            (cx + rx * r * ang.cos(), cy + ry * r * ang.sin())
        })
        .collect()
}

fn plus_poly(w: f64, h: f64, ss: f64, adj: i64) -> Vec<(f64, f64)> {
    // adj 是从中心到臂缘的一半厚度，相对 ss 的十万分之一；缺省 25000 时臂宽为 ss/4。
    let a = pin(adj, 0, 50_000) as f64 / 100_000.0;
    let half = (ss * a).min(w / 2.0).min(h / 2.0);
    let x1 = w / 2.0 - half;
    let x2 = w / 2.0 + half;
    let y1 = h / 2.0 - half;
    let y2 = h / 2.0 + half;
    vec![
        (x1, 0.0),
        (x2, 0.0),
        (x2, y1),
        (w, y1),
        (w, y2),
        (x2, y2),
        (x2, h),
        (x1, h),
        (x1, y2),
        (0.0, y2),
        (0.0, y1),
        (x1, y1),
    ]
}

fn right_arrow_poly(
    w: f64,
    h: f64,
    ss: f64,
    geom: Option<&Element>,
    notched: bool,
) -> Vec<(f64, f64)> {
    let a1 = pin(av_val(geom, "adj1", 50_000), 0, 100_000) as f64 / 100_000.0;
    let max2 = if ss > 0.0 {
        (100_000.0 * w / ss).min(100_000.0)
    } else {
        100_000.0
    };
    let a2 = pin(av_val(geom, "adj2", 50_000), 0, max2 as i64) as f64 / 100_000.0;
    let head = (ss * a2).min(w);
    let x1 = w - head;
    let shaft = (h * a1).min(h);
    let y1 = ((h - shaft) / 2.0).max(0.0);
    let y2 = h - y1;
    if notched && head < x1 {
        vec![
            (head, y1),
            (x1, y1),
            (x1, 0.0),
            (w, h / 2.0),
            (x1, h),
            (x1, y2),
            (head, y2),
            (0.0, h / 2.0),
        ]
    } else {
        vec![
            (0.0, y1),
            (x1, y1),
            (x1, 0.0),
            (w, h / 2.0),
            (x1, h),
            (x1, y2),
            (0.0, y2),
        ]
    }
}

fn left_right_arrow_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let a1 = pin(av_val(geom, "adj1", 50_000), 0, 100_000) as f64 / 100_000.0;
    let max2 = if ss > 0.0 {
        (50_000.0 * w / ss).min(50_000.0)
    } else {
        50_000.0
    };
    let a2 = pin(av_val(geom, "adj2", 50_000), 0, max2 as i64) as f64 / 100_000.0;
    let head = (ss * a2).min(w / 2.0);
    let x1 = head;
    let x2 = w - head;
    let shaft = (h * a1).min(h);
    let y1 = ((h - shaft) / 2.0).max(0.0);
    let y2 = h - y1;
    vec![
        (0.0, h / 2.0),
        (x1, 0.0),
        (x1, y1),
        (x2, y1),
        (x2, 0.0),
        (w, h / 2.0),
        (x2, h),
        (x2, y2),
        (x1, y2),
        (x1, h),
    ]
}

fn quad_arrow_poly(w: f64, h: f64, ss: f64, geom: Option<&Element>) -> Vec<(f64, f64)> {
    let a1 = pin(av_val(geom, "adj1", 22_500), 0, 50_000) as f64 / 100_000.0;
    let a2 = pin(av_val(geom, "adj2", 22_500), 0, 50_000) as f64 / 100_000.0;
    let a3 = pin(av_val(geom, "adj3", 22_500), 0, 50_000) as f64 / 100_000.0;
    let hl = (ss * a2).min(w / 2.0).min(h / 2.0);
    let hw = (ss * a1).min(w / 2.0).min(h / 2.0);
    let sh = (ss * a3 / 2.0).min(hw).min(w / 2.0).min(h / 2.0);
    let cx = w / 2.0;
    let cy = h / 2.0;
    vec![
        (cx, 0.0),
        (cx + hw, hl),
        (cx + sh, hl),
        (w - hl, cy - sh),
        (w - hl, cy - hw),
        (w, cy),
        (w - hl, cy + hw),
        (w - hl, cy + sh),
        (cx + sh, h - hl),
        (cx + hw, h - hl),
        (cx, h),
        (cx - hw, h - hl),
        (cx - sh, h - hl),
        (hl, cy + sh),
        (hl, cy + hw),
        (0.0, cy),
        (hl, cy - hw),
        (hl, cy - sh),
        (cx - sh, hl),
        (cx - hw, hl),
    ]
}

fn lightning_poly(w: f64, h: f64) -> Vec<(f64, f64)> {
    const UNIT: [(f64, f64); 11] = [
        (0.60, 0.00),
        (0.40, 0.36),
        (0.53, 0.36),
        (0.20, 0.76),
        (0.35, 0.76),
        (0.10, 1.00),
        (0.48, 0.62),
        (0.32, 0.62),
        (0.72, 0.28),
        (0.58, 0.28),
        (0.90, 0.00),
    ];
    UNIT.iter().map(|(x, y)| (w * x, h * y)).collect()
}

fn mirror_h(pts: Vec<(f64, f64)>, w: f64) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (w - x, y)).collect()
}

fn mirror_v(pts: Vec<(f64, f64)>, h: f64) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (x, h - y)).collect()
}

fn swap_xy(pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    pts.into_iter().map(|(x, y)| (y, x)).collect()
}

fn rgb_mask_cover(mask: &[u8], width: u32, height: u32, x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return 0;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    mask[i].max(mask[i + 1]).max(mask[i + 2])
}

fn rgb_mask_bounds(mask: &[u8], width: u32, height: u32) -> Option<(i32, i32, i32, i32)> {
    let mut x0 = i32::MAX;
    let mut y0 = i32::MAX;
    let mut x1 = i32::MIN;
    let mut y1 = i32::MIN;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            if rgb_mask_cover(mask, width, height, x, y) == 0 {
                continue;
            }
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}

fn connector_box(
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    stroke_f: f64,
    dpi: RenderDpi,
) -> (f64, f64, f64, f64) {
    let x0 = emu_f(x, dpi);
    let y0 = emu_f(y, dpi);
    let x1 = emu_f(x + cx, dpi);
    let y1 = emu_f(y + cy, dpi);
    let min_d = stroke_f.max(1.0);
    (
        x0.min(x1),
        y0.min(y1),
        (x1 - x0).abs().max(min_d),
        (y1 - y0).abs().max(min_d),
    )
}

fn paint_stroke_with_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    stroke_color: [u8; 3],
    mut paint_stroke: impl FnMut(&mut [u8], [u8; 3]) -> Result<(), Error>,
) -> Result<(), Error> {
    if effects.is_empty() {
        return paint_stroke(rgb, stroke_color);
    }
    let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
    paint_stroke(&mut mask, [255, 255, 255])?;
    let bounds = rgb_mask_bounds(&mask, width, height);
    if let Some((x0, y0, x1, y1)) = bounds {
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            shape_rot,
            box_x,
            box_y,
            box_w,
            box_h,
            flip_h,
            flip_v,
            x0,
            y0,
            x1,
            y1,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
            |px, py| (stroke_color, rgb_mask_cover(&mask, width, height, px, py)),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
            |px, py| (stroke_color, rgb_mask_cover(&mask, width, height, px, py)),
        )? {
            if let Some(inner) = effects.inner_shadow.as_ref() {
                super::outer_shadow::paint_inner_shadow(
                    rgb,
                    width,
                    height,
                    dpi,
                    inner,
                    shape_rot,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                );
            }
            return Ok(());
        }
    }
    paint_stroke(rgb, stroke_color)?;
    if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
        super::outer_shadow::paint_inner_shadow(
            rgb,
            width,
            height,
            dpi,
            inner,
            shape_rot,
            x0,
            y0,
            x1,
            y1,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
        );
    }
    Ok(())
}

fn paint_connector_stroke(
    pkg: &Package,
    part: &str,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    stroke: ConnectorStroke,
    sp_pr: &Element,
    mut paint_stroke: impl FnMut(&mut [u8], [u8; 3]) -> Result<(), Error>,
) -> Result<(), Error> {
    let three = super::shape3d::Shape3D::parse(sp_pr, dpi);
    let need_3d = three
        .as_ref()
        .is_some_and(|t| t.has_visible_extrusion() || t.has_bevel() || t.has_bevel_b());
    let mut three_mask = None;
    if need_3d {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        if let (Some(three), Some((x0, y0, x1, y1))) =
            (three.as_ref(), rgb_mask_bounds(&mask, width, height))
        {
            if three.projects_mesh() {
                super::shape3d::paint_projected_mesh(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    Some(stroke.color),
                );
                return Ok(());
            }
            if three.has_visible_extrusion() {
                super::shape3d::paint_extrusion(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    Some(stroke.color),
                );
            }
        }
        three_mask = Some(mask);
    }
    let ln = sp_pr.child_by_local("ln");
    let patt = ln
        .and_then(|ln| ln.child_by_local("pattFill"))
        .map(|fill| parse_patt_fill(pkg, part, fill))
        .transpose()?;
    let blip = ln.and_then(|ln| ln.child_by_local("blipFill"));
    if let Some(grad) = stroke.grad {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        apply_gradient_stroke_mask(rgb, width, height, &mask, &grad, box_x, box_y, box_w, box_h);
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else if let Some(patt) = patt {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        apply_patt_stroke_mask(rgb, width, height, &mask, patt, dpi, box_x, box_y);
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else if let Some(fill) = blip {
        let mut mask = vec![0_u8; (width as usize) * (height as usize) * 3];
        paint_stroke(&mut mask, [255, 255, 255])?;
        let bounds = rgb_mask_bounds(&mask, width, height);
        if !effects.is_empty() {
            if let Some((x0, y0, x1, y1)) = bounds {
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| rgb_mask_cover(&mask, width, height, px, py),
                    |px, py| (stroke.color, rgb_mask_cover(&mask, width, height, px, py)),
                );
            }
        }
        let dx = box_x.round() as i32;
        let dy = box_y.round() as i32;
        let dw = box_w.round().max(1.0) as u32;
        let dh = box_h.round().max(1.0) as u32;
        paint_blip_fill(
            pkg,
            part,
            fill,
            dx,
            dy,
            dw,
            dh,
            rgb,
            width,
            height,
            dpi,
            |px, py| rgb_mask_cover(&mask, width, height, px, py),
        )?;
        if let (Some((x0, y0, x1, y1)), Some(inner)) = (bounds, effects.inner_shadow.as_ref()) {
            super::outer_shadow::paint_inner_shadow(
                rgb,
                width,
                height,
                dpi,
                inner,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| rgb_mask_cover(&mask, width, height, px, py),
            );
        }
    } else {
        paint_stroke_with_effects(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            shape_rot,
            box_x,
            box_y,
            box_w,
            box_h,
            flip_h,
            flip_v,
            stroke.color,
            paint_stroke,
        )?;
    }
    if let (Some(three), Some(mask)) = (three.as_ref(), three_mask.as_ref()) {
        if let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) {
            let cover = |px, py| rgb_mask_cover(mask, width, height, px, py);
            super::shape3d::paint_material_face(rgb, width, height, three, x0, y0, x1, y1, cover);
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, three, x0, y0, x1, y1, cover);
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(rgb, width, height, three, x0, y0, x1, y1, cover);
            }
        }
    }
    Ok(())
}

fn apply_gradient_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    grad: &LinearGrad,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    let bx = box_x.round() as i32;
    let by = box_y.round() as i32;
    let bw = box_w.round().max(1.0) as i32;
    let bh = box_h.round().max(1.0) as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            let (color, alpha) = grad_at_px(grad, x, y, bx, by, bw, bh);
            if alpha == 0 {
                continue;
            }
            let cov = ((u16::from(cov) * u16::from(alpha)) / 255) as u8;
            blend(rgb, width, height, x, y, color, cov);
        }
    }
}

fn apply_patt_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    patt: super::pattern_fill::PatternFill,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    let bx = box_x.round() as i32;
    let by = box_y.round() as i32;
    let dpi_f = dpi.get();
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            let (color, alpha) = patt.color_alpha_at(x - bx, y - by, dpi_f);
            blend_pattern(rgb, width, height, x, y, color, alpha, cov);
        }
    }
}

fn paint_cxn(
    pkg: &Package,
    part: &str,
    cxn: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(sp_pr) = cxn.child_by_local("spPr") else {
        return Ok(());
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    match prst {
        "line" | "lineInv" | "straightConnector1" => {
            paint_line(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        "bentConnector2" | "bentConnector3" | "bentConnector4" | "bentConnector5" => {
            paint_elbow(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        "curvedConnector2" | "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            paint_curve(pkg, part, cxn, sp_pr, chain, rgb, width, height, dpi)
        }
        _ => Err(unsupported()),
    }
}

/// 水平、垂直或角到角的直线 / 直连接线。直角折线见 `paint_elbow`。弯曲连接符见 `paint_curve`。
/// 1 / 2 像素不透明平头实线仍走原来的对齐路径；虚线、箭头、圆头或方头、复合线和其它宽度走近似路径。
fn paint_line(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    // lineInv 是 line 沿竖直方向对调端点：从左下到右上。
    let inv = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        == Some("lineInv");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV") ^ inv;
    let (lx, ly, lcx, lcy) = xfrm_box(xfrm);
    let ang = rot_radians(xfrm.attr("rot"))?;
    let mapped = if let Some((x, y, cx, cy)) = turned_box(lx, ly, lcx, lcy, xfrm.attr("rot")) {
        Some(super::layout_check::map_emu(x, y, cx, cy, chain))
    } else {
        None
    };
    let (x, y, cx, cy) =
        mapped.unwrap_or_else(|| super::layout_check::map_emu(lx, ly, lcx, lcy, chain));
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let ang = if mapped.is_some() { 0.0 } else { ang };
    if style.exact_solid() && (sw == 1 || sw == 2) && mapped.is_some() {
        if cx != 0 && cy != 0 {
            let x0 = emu_px(if flip_h { x + cx } else { x }, dpi);
            let y0 = emu_px(if flip_v { y + cy } else { y }, dpi);
            let x1 = emu_px(if flip_h { x } else { x + cx }, dpi);
            let y1 = emu_px(if flip_v { y } else { y + cy }, dpi);
            if x0 == x1 && y0 == y1 {
                return Err(unsupported());
            }
        } else if cy != 0 {
            let y0 = emu_px(y, dpi);
            let y1 = emu_px(y + cy, dpi);
            if sw == 1 && y0 == y1 {
                return Err(unsupported());
            }
        }
    } else {
        let p0 = (
            emu_f(if flip_h { x + cx } else { x }, dpi),
            emu_f(if flip_v { y + cy } else { y }, dpi),
        );
        let p1 = (
            emu_f(if flip_h { x } else { x + cx }, dpi),
            emu_f(if flip_v { y } else { y + cy }, dpi),
        );
        let mid = (
            (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
            (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
        );
        let p0 = rotate_about(p0.0, p0.1, mid.0, mid.1, ang);
        let p1 = rotate_about(p1.0, p1.1, mid.0, mid.1, ang);
        if (p0.0 - p1.0).hypot(p0.1 - p1.1) <= 1e-9 {
            return Err(unsupported());
        }
    }
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) && mapped.is_some() {
                if cx == 0 || cy == 0 {
                    if cy == 0 {
                        paint_h_line(
                            rgb,
                            width,
                            height,
                            emu_px(x, dpi),
                            emu_px(x + cx, dpi),
                            emu_px(y, dpi),
                            sw,
                            color,
                        );
                        return Ok(());
                    }
                    let y0 = emu_px(y, dpi);
                    let y1 = emu_px(y + cy, dpi);
                    paint_v_line(rgb, width, height, emu_px(x, dpi), y0, y1, sw, color);
                    return Ok(());
                }
                let x0 = emu_px(if flip_h { x + cx } else { x }, dpi);
                let y0 = emu_px(if flip_v { y + cy } else { y }, dpi);
                let x1 = emu_px(if flip_h { x } else { x + cx }, dpi);
                let y1 = emu_px(if flip_v { y } else { y + cy }, dpi);
                if !paint_diag_line(rgb, width, height, x0, y0, x1, y1, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let p0 = (
                emu_f(if flip_h { x + cx } else { x }, dpi),
                emu_f(if flip_v { y + cy } else { y }, dpi),
            );
            let p1 = (
                emu_f(if flip_h { x } else { x + cx }, dpi),
                emu_f(if flip_v { y } else { y + cy }, dpi),
            );
            let mid = (
                (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
                (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
            );
            let p0 = rotate_about(p0.0, p0.1, mid.0, mid.1, ang);
            let p1 = rotate_about(p1.0, p1.1, mid.0, mid.1, ang);
            paint_styled_polyline(rgb, width, height, &[p0, p1], stroke_f, &style, color);
            Ok(())
        },
    )
}

/// 直线上的复合线：缺省或 `sng` 当单线；其它常见复合线画平行细线。
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineCompound {
    Sng,
    Dbl,
    ThickThin,
    ThinThick,
    Tri,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineCapKind {
    Flat,
    Round,
    Square,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineEndKind {
    Triangle,
    Arrow,
    Stealth,
    Diamond,
    Oval,
}

#[derive(Clone, Copy)]
struct LineEndStyle {
    kind: LineEndKind,
    width_mul: f64,
    len_mul: f64,
}

#[derive(Clone)]
struct LineStyle {
    cap: LineCapKind,
    compound: LineCompound,
    dash: Option<Vec<f64>>,
    head: Option<LineEndStyle>,
    tail: Option<LineEndStyle>,
}

impl LineStyle {
    fn exact_solid(&self) -> bool {
        self.cap == LineCapKind::Flat
            && self.compound == LineCompound::Sng
            && self.dash.is_none()
            && self.head.is_none()
            && self.tail.is_none()
    }
}

/// 非单线复合、箭头、非平头线帽或非实线虚线走 styled 折线；未知 token 仍失败。`cmpd="sng"` 实线按单线画。
fn reject_fancy_line(sp_pr: &Element) -> Result<(), Error> {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(());
    };
    if ln.attr("cap").is_some_and(|cap| cap != "flat") {
        return Err(unsupported());
    }
    if ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng") {
        return Err(unsupported());
    }
    if let Some(dash) = ln.child_by_local("prstDash") {
        if dash.attr("val").is_some_and(|val| val != "solid") {
            return Err(unsupported());
        }
    }
    if ln.child_by_local("custDash").is_some()
        || ln.child_by_local("headEnd").is_some()
        || ln.child_by_local("tailEnd").is_some()
    {
        return Err(unsupported());
    }
    Ok(())
}

fn parse_line_style(sp_pr: &Element, stroke_f: f64) -> Result<LineStyle, Error> {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(LineStyle {
            cap: LineCapKind::Flat,
            compound: LineCompound::Sng,
            dash: None,
            head: None,
            tail: None,
        });
    };
    parse_line_style_from_ln(ln, stroke_f)
}

fn parse_line_style_from_ln(ln: &Element, stroke_f: f64) -> Result<LineStyle, Error> {
    let cap = match ln.attr("cap").unwrap_or("flat") {
        "flat" => LineCapKind::Flat,
        "rnd" => LineCapKind::Round,
        "sq" => LineCapKind::Square,
        _ => return Err(unsupported()),
    };
    let compound = match ln.attr("cmpd").unwrap_or("sng") {
        "sng" => LineCompound::Sng,
        "dbl" => LineCompound::Dbl,
        "thickThin" => LineCompound::ThickThin,
        "thinThick" => LineCompound::ThinThick,
        "tri" => LineCompound::Tri,
        _ => return Err(unsupported()),
    };
    if ln.child_by_local("prstDash").is_some() && ln.child_by_local("custDash").is_some() {
        return Err(unsupported());
    }
    let dash = if let Some(cust) = ln.child_by_local("custDash") {
        Some(cust_dash_pattern(cust, stroke_f)?)
    } else if let Some(dash) = ln.child_by_local("prstDash") {
        preset_dash_pattern(dash.attr("val").unwrap_or("solid"), stroke_f)?
    } else {
        None
    };
    Ok(LineStyle {
        cap,
        compound,
        dash,
        head: parse_line_end(ln.child_by_local("headEnd"))?,
        tail: parse_line_end(ln.child_by_local("tailEnd"))?,
    })
}

/// Compound lines, arrow ends, non-flat caps, and non-solid dashes need the
/// styled polyline path. Solid flat single strokes keep the existing simple path.
fn ln_needs_styled_polyline(ln: &Element) -> bool {
    ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng")
        || ln.child_by_local("headEnd").is_some()
        || ln.child_by_local("tailEnd").is_some()
        || ln.attr("cap").is_some_and(|cap| cap != "flat")
        || ln.child_by_local("custDash").is_some()
        || ln
            .child_by_local("prstDash")
            .and_then(|d| d.attr("val"))
            .is_some_and(|val| val != "solid")
}

fn rect_outline_pts(x: i32, y: i32, w: i32, h: i32) -> Vec<(f64, f64)> {
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
}

/// Official `a:ln algn="in"` puts the outer stroke edge on the path (centerline
/// inset by half the stroke). `algn="ctr"` (default) keeps the stroke centered.
fn ln_align_inset_px(ln: Option<&Element>, stroke_f: f64) -> f64 {
    if stroke_f <= 0.0 {
        return 0.0;
    }
    match ln.and_then(|el| el.attr("algn")) {
        Some("in") => stroke_f * 0.5,
        _ => 0.0,
    }
}

fn inset_rect_xywh(x: i32, y: i32, w: i32, h: i32, inset: f64) -> Option<(i32, i32, i32, i32)> {
    if inset <= 0.0 {
        return Some((x, y, w, h));
    }
    let d = inset.round().max(0.0) as i32;
    if w <= 2 * d || h <= 2 * d {
        return None;
    }
    Some((x + d, y + d, w - 2 * d, h - 2 * d))
}

/// Inset a closed convex polyline by `inset` px (positive = inward). First point
/// must equal last. Non-convex or degenerate rings fall back to the input.
fn inset_closed_polyline(pts: &[(f64, f64)], inset: f64) -> Vec<(f64, f64)> {
    if inset <= 0.0 || pts.len() < 4 {
        return pts.to_vec();
    }
    let n = pts.len() - 1;
    if pts[0] != pts[n] {
        return pts.to_vec();
    }
    // Edge directions and inward normals (assuming CCW; flip if CW).
    let mut area = 0.0;
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        area += x0 * y1 - x1 * y0;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut edges = Vec::with_capacity(n);
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            return pts.to_vec();
        }
        // inward normal
        let nx = sign * (-dy) / len;
        let ny = sign * dx / len;
        edges.push((x0 + nx * inset, y0 + ny * inset, x1 + nx * inset, y1 + ny * inset));
    }
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (ax0, ay0, ax1, ay1) = edges[i];
        let (bx0, by0, bx1, by1) = edges[(i + 1) % n];
        let det = (ax1 - ax0) * (by1 - by0) - (ay1 - ay0) * (bx1 - bx0);
        if det.abs() <= 1e-9 {
            return pts.to_vec();
        }
        let t = ((bx0 - ax0) * (by1 - by0) - (by0 - ay0) * (bx1 - bx0)) / det;
        out.push((ax0 + t * (ax1 - ax0), ay0 + t * (ay1 - ay0)));
    }
    if let Some(first) = out.first().copied() {
        out.push(first);
    }
    out
}

/// 已知复合线或线端走已有折线栅格路径。未知 token 省略描边，不整页失败。
/// 闭合路径上官方不画 headEnd/tailEnd，这里也不发明。
fn paint_styled_ln_polylines(
    ln: &Element,
    color: [u8; 3],
    stroke_f: f64,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    lines: &[&[(f64, f64)]],
) -> bool {
    if stroke_f <= 0.0 || !ln_needs_styled_polyline(ln) {
        return false;
    }
    let Ok(style) = parse_line_style_from_ln(ln, stroke_f) else {
        return false;
    };
    let mut any = false;
    for line in lines {
        if line.len() < 2 {
            continue;
        }
        let closed = line.first() == line.last();
        let mut run = style.clone();
        if closed {
            run.head = None;
            run.tail = None;
        }
        paint_styled_polyline(rgb, width, height, line, stroke_f, &run, color);
        any = true;
    }
    any
}

fn paint_styled_shape_polylines(
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    lines: &[&[(f64, f64)]],
) -> bool {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return false;
    };
    let Ok(Some(color)) = stroke_color(sp_pr) else {
        return false;
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    let inset = ln_align_inset_px(Some(ln), stroke_f);
    if inset > 0.0 {
        let adjusted: Vec<Vec<(f64, f64)>> = lines
            .iter()
            .map(|line| {
                if line.len() >= 4 && line.first() == line.last() {
                    inset_closed_polyline(line, inset)
                } else {
                    line.to_vec()
                }
            })
            .collect();
        let refs: Vec<&[(f64, f64)]> = adjusted.iter().map(|v| v.as_slice()).collect();
        return paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &refs);
    }
    paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, lines)
}

fn preset_dash_pattern(name: &str, width: f64) -> Result<Option<Vec<f64>>, Error> {
    let pairs: &[(f64, f64)] = match name {
        "solid" => return Ok(None),
        "dash" => &[(4.0, 3.0)],
        "dashDot" => &[(4.0, 3.0), (1.0, 3.0)],
        "dot" => &[(1.0, 3.0)],
        "lgDash" => &[(8.0, 3.0)],
        "lgDashDot" => &[(8.0, 3.0), (1.0, 3.0)],
        "lgDashDotDot" => &[(8.0, 3.0), (1.0, 3.0), (1.0, 3.0)],
        "sysDash" => &[(3.0, 1.0)],
        "sysDot" => &[(1.0, 1.0)],
        "sysDashDot" => &[(3.0, 1.0), (1.0, 1.0)],
        "sysDashDotDot" => &[(3.0, 1.0), (1.0, 1.0), (1.0, 1.0)],
        _ => return Err(unsupported()),
    };
    if width <= 0.0 {
        return Err(unsupported());
    }
    Ok(Some(
        pairs
            .iter()
            .flat_map(|(on, off)| [*on * width, *off * width])
            .collect(),
    ))
}

fn cust_dash_pattern(cust: &Element, width: f64) -> Result<Vec<f64>, Error> {
    if width <= 0.0 {
        return Err(unsupported());
    }
    let mut out = Vec::new();
    for ds in cust.element_children() {
        if ds.local_name() != "ds" {
            return Err(unsupported());
        }
        let d = percent_emu(ds.attr("d").ok_or_else(unsupported)?)?;
        let sp = percent_emu(ds.attr("sp").ok_or_else(unsupported)?)?;
        out.push(d * width);
        out.push(sp * width);
    }
    if out.is_empty() || out.len() > 64 {
        return Err(unsupported());
    }
    Ok(out)
}

fn percent_emu(raw: &str) -> Result<f64, Error> {
    let n: f64 = raw.parse().map_err(|_| unsupported())?;
    if !n.is_finite() || n < 0.0 || n > 10_000_000.0 {
        return Err(unsupported());
    }
    Ok(n / 100_000.0)
}

fn parse_line_end(el: Option<&Element>) -> Result<Option<LineEndStyle>, Error> {
    let Some(el) = el else {
        return Ok(None);
    };
    let kind = match el.attr("type").unwrap_or("none") {
        "none" => return Ok(None),
        "triangle" => LineEndKind::Triangle,
        "arrow" => LineEndKind::Arrow,
        "stealth" => LineEndKind::Stealth,
        "diamond" => LineEndKind::Diamond,
        "oval" => LineEndKind::Oval,
        _ => return Err(unsupported()),
    };
    Ok(Some(LineEndStyle {
        kind,
        width_mul: end_mul(el.attr("w").unwrap_or("med"))?,
        len_mul: end_mul(el.attr("len").unwrap_or("med"))?,
    }))
}

fn end_mul(raw: &str) -> Result<f64, Error> {
    match raw {
        "sm" => Ok(2.0),
        "med" => Ok(3.0),
        "lg" => Ok(5.0),
        _ => Err(unsupported()),
    }
}

fn rot_radians(rot: Option<&str>) -> Result<f64, Error> {
    let Some(raw) = rot else {
        return Ok(0.0);
    };
    let n: i64 = raw.parse().map_err(|_| unsupported())?;
    let wrapped = n.rem_euclid(FULL_TURN);
    if wrapped == 0 {
        return Ok(0.0);
    }
    Ok(wrapped as f64 * std::f64::consts::PI / 10_800_000.0)
}

fn rotate_about(px: f64, py: f64, cx: f64, cy: f64, ang: f64) -> (f64, f64) {
    if ang == 0.0 {
        return (px, py);
    }
    let (sin, cos) = ang.sin_cos();
    let dx = px - cx;
    let dy = py - cy;
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

/// 画布坐标回到未旋转、未翻转的局部框。先逆旋转再取消翻转。
fn world_to_local(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> (f64, f64) {
    let (mut x, mut y) = rotate_about(x, y, cx, cy, -ang);
    if flip_h {
        x = 2.0 * cx - x;
    }
    if flip_v {
        y = 2.0 * cy - y;
    }
    (x, y)
}

/// 旋转后外接框，含 `pad` 像素边距。翻转不改变外接框。
fn turned_aabb(x: f64, y: f64, w: f64, h: f64, ang: f64, pad: f64) -> (i32, i32, i32, i32) {
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let pts = [
        rotate_about(x, y, cx, cy, ang),
        rotate_about(x + w, y, cx, cy, ang),
        rotate_about(x + w, y + h, cx, cy, ang),
        rotate_about(x, y + h, cx, cy, ang),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in pts {
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    (
        (min_x - pad).floor() as i32,
        (min_y - pad).floor() as i32,
        (max_x + pad).ceil() as i32,
        (max_y + pad).ceil() as i32,
    )
}

fn ellipse_cover_at(lx: f64, ly: f64, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    if rx <= 0.0 || ry <= 0.0 {
        return 0.0;
    }
    let nx = (lx - cx) / rx;
    let ny = (ly - cy) / ry;
    let unit = (nx * nx + ny * ny).sqrt();
    (0.5 - (unit - 1.0) * rx.min(ry)).clamp(0.0, 1.0)
}

fn inside_round_at(lx: f64, ly: f64, x: f64, y: f64, w: f64, h: f64, radius: f64) -> bool {
    if lx < x || ly < y || lx >= x + w || ly >= y + h {
        return false;
    }
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return true;
    }
    let (cx, cy) = if lx < x + r && ly < y + r {
        (x + r, y + r)
    } else if lx >= x + w - r && ly < y + r {
        (x + w - r, y + r)
    } else if lx < x + r && ly >= y + h - r {
        (x + r, y + h - r)
    } else if lx >= x + w - r && ly >= y + h - r {
        (x + w - r, y + h - r)
    } else {
        return true;
    };
    let dx = lx - cx;
    let dy = ly - cy;
    dx * dx + dy * dy <= r * r
}

fn rotate_pts(pts: &[(f32, f32)], cx: f64, cy: f64, ang: f64) -> Vec<(f32, f32)> {
    if ang == 0.0 {
        return pts.to_vec();
    }
    pts.iter()
        .map(|(x, y)| {
            let (nx, ny) = rotate_about(*x as f64, *y as f64, cx, cy, ang);
            (nx as f32, ny as f32)
        })
        .collect()
}

fn compound_stripes(kind: LineCompound, width: f64) -> Vec<(f64, f64)> {
    match kind {
        LineCompound::Sng => vec![(0.0, width)],
        LineCompound::Dbl => {
            let s = width / 3.0;
            vec![(-width / 3.0, s), (width / 3.0, s)]
        }
        LineCompound::ThickThin => {
            vec![(-0.375 * width, 0.25 * width), (0.25 * width, 0.5 * width)]
        }
        LineCompound::ThinThick => {
            vec![(-0.25 * width, 0.5 * width), (0.375 * width, 0.25 * width)]
        }
        LineCompound::Tri => {
            let s = width / 5.0;
            vec![(-0.4 * width, s), (0.0, s), (0.4 * width, s)]
        }
    }
}

const LINE_MITER_LIMIT: f64 = 8.0;

fn polyline_closed(pts: &[(f64, f64)]) -> bool {
    pts.len() >= 3
        && (pts[0].0 - pts[pts.len() - 1].0).hypot(pts[0].1 - pts[pts.len() - 1].1) <= 1e-9
}

fn dir_unit(from: (f64, f64), to: (f64, f64)) -> Option<(f64, f64)> {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        None
    } else {
        Some((dx / len, dy / len))
    }
}

fn cw_normal(dir: (f64, f64)) -> (f64, f64) {
    (dir.1, -dir.0)
}

fn offset_vertex(
    prev: Option<(f64, f64)>,
    curr: (f64, f64),
    next: Option<(f64, f64)>,
    offset: f64,
) -> (f64, f64) {
    let n_in = prev.and_then(|p| dir_unit(p, curr)).map(cw_normal);
    let n_out = next.and_then(|p| dir_unit(curr, p)).map(cw_normal);
    match (n_in, n_out) {
        (None, None) => curr,
        (Some(n), None) | (None, Some(n)) => (curr.0 + n.0 * offset, curr.1 + n.1 * offset),
        (Some(n_in), Some(n_out)) => {
            let den = 1.0 + n_in.0 * n_out.0 + n_in.1 * n_out.1;
            if den.abs() <= 1e-6 {
                return (curr.0 + n_out.0 * offset, curr.1 + n_out.1 * offset);
            }
            let mut mx = (n_in.0 + n_out.0) / den;
            let mut my = (n_in.1 + n_out.1) / den;
            let mlen = (mx * mx + my * my).sqrt();
            if mlen > LINE_MITER_LIMIT {
                let s = LINE_MITER_LIMIT / mlen;
                mx *= s;
                my *= s;
            }
            (curr.0 + mx * offset, curr.1 + my * offset)
        }
    }
}

/// 按相邻边法线求交得到尖角偏移。只用法线推每个顶点会让矩形复合线变成斜轨。
fn offset_polyline(pts: &[(f64, f64)], offset: f64) -> Vec<(f64, f64)> {
    if offset == 0.0 || pts.len() < 2 {
        return pts.to_vec();
    }
    let closed = polyline_closed(pts);
    let end = if closed { pts.len() - 1 } else { pts.len() };
    let work = &pts[..end];
    if work.len() < 2 {
        return pts.to_vec();
    }
    let n = work.len();
    let mut out = Vec::with_capacity(pts.len());
    for i in 0..n {
        let curr = work[i];
        let prev = if i > 0 {
            Some(work[i - 1])
        } else if closed {
            Some(work[n - 1])
        } else {
            None
        };
        let next = if i + 1 < n {
            Some(work[i + 1])
        } else if closed {
            Some(work[0])
        } else {
            None
        };
        out.push(offset_vertex(prev, curr, next, offset));
    }
    if closed {
        out.push(out[0]);
    }
    out
}

fn fill_stroke_miter(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    prev: (f64, f64),
    curr: (f64, f64),
    next: (f64, f64),
    half: f64,
    color: [u8; 3],
) {
    if half <= 0.0 {
        return;
    }
    let Some(d_in) = dir_unit(prev, curr) else {
        return;
    };
    let Some(d_out) = dir_unit(curr, next) else {
        return;
    };
    let n_in = cw_normal(d_in);
    let n_out = cw_normal(d_out);
    let den = 1.0 + n_in.0 * n_out.0 + n_in.1 * n_out.1;
    if den.abs() <= 1e-6 {
        return;
    }
    let mx = (n_in.0 + n_out.0) / den;
    let my = (n_in.1 + n_out.1) / den;
    if (mx * mx + my * my).sqrt() > LINE_MITER_LIMIT {
        return;
    }
    let a = (curr.0 + n_in.0 * half, curr.1 + n_in.1 * half);
    let b = (curr.0 + mx * half, curr.1 + my * half);
    let c = (curr.0 + n_out.0 * half, curr.1 + n_out.1 * half);
    fill_poly(rgb, width, height, &[a, b, c], color);
}

fn stroke_miter_joins(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    half: f64,
    color: [u8; 3],
) {
    let closed = polyline_closed(pts);
    let n = if closed { pts.len() - 1 } else { pts.len() };
    if n < 3 || half <= 0.0 {
        return;
    }
    let start = if closed { 0 } else { 1 };
    let end = if closed { n } else { n - 1 };
    for i in start..end {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        fill_stroke_miter(rgb, width, height, prev, curr, next, half, color);
    }
}

fn flatten_beziers(pts: &[(f32, f32)]) -> Vec<(f64, f64)> {
    if pts.len() < 4 {
        return pts.iter().map(|(x, y)| (*x as f64, *y as f64)).collect();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < pts.len() {
        let p0 = (pts[i].0 as f64, pts[i].1 as f64);
        let p1 = (pts[i + 1].0 as f64, pts[i + 1].1 as f64);
        let p2 = (pts[i + 2].0 as f64, pts[i + 2].1 as f64);
        let p3 = (pts[i + 3].0 as f64, pts[i + 3].1 as f64);
        if out.is_empty() {
            out.push(p0);
        }
        let steps = 16;
        for s in 1..=steps {
            let t = s as f64 / steps as f64;
            out.push(cubic_at(p0, p1, p2, p3, t));
        }
        i += 3;
    }
    out
}

fn cubic_at(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

fn polyline_len(pts: &[(f64, f64)]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

fn point_along(pts: &[(f64, f64)], dist: f64) -> Option<((f64, f64), (f64, f64))> {
    if pts.len() < 2 {
        return None;
    }
    let mut left = dist;
    for w in pts.windows(2) {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            continue;
        }
        if left <= len {
            let t = left / len;
            return Some(((w[0].0 + dx * t, w[0].1 + dy * t), (dx / len, dy / len)));
        }
        left -= len;
    }
    let last = pts[pts.len() - 1];
    let prev = pts[pts.len() - 2];
    let dx = last.0 - prev.0;
    let dy = last.1 - prev.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        return Some((last, (1.0, 0.0)));
    }
    Some((last, (dx / len, dy / len)))
}

fn trim_polyline(pts: &[(f64, f64)], head: f64, tail: f64) -> Vec<(f64, f64)> {
    let total = polyline_len(pts);
    if pts.len() < 2 || total <= head + tail + 1e-6 {
        return Vec::new();
    }
    let start = head.max(0.0);
    let end = (total - tail.max(0.0)).max(start);
    let Some((p0, _)) = point_along(pts, start) else {
        return Vec::new();
    };
    let Some((p1, _)) = point_along(pts, end) else {
        return Vec::new();
    };
    let mut out = vec![p0];
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let len = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let next = acc + len;
        if next > start + 1e-9 && acc < end - 1e-9 && next < end - 1e-9 && acc >= start {
            // fall through, add w[1] below if inside
        }
        if next > start + 1e-9 && next < end - 1e-9 {
            out.push(w[1]);
        }
        acc = next;
    }
    out.push(p1);
    out
}

fn dash_polylines(pts: &[(f64, f64)], pattern: &[f64]) -> Vec<Vec<(f64, f64)>> {
    if pattern.is_empty() {
        return vec![pts.to_vec()];
    }
    let period: f64 = pattern.iter().sum();
    if period <= 1e-9 {
        return vec![pts.to_vec()];
    }
    let mut out = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut on = true;
    let mut slot = 0usize;
    let mut remain = pattern[0];
    for w in pts.windows(2) {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-9 {
            continue;
        }
        let mut t0 = 0.0;
        let mut left = len;
        if current.is_empty() && on {
            current.push(w[0]);
        }
        while left > 1e-9 {
            if remain <= 1e-9 {
                if on && current.len() >= 2 {
                    out.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                slot = (slot + 1) % pattern.len();
                on = slot.is_multiple_of(2);
                remain = pattern[slot];
                if on {
                    let t = t0;
                    current.push((w[0].0 + dx * t / len, w[0].1 + dy * t / len));
                }
                continue;
            }
            let step = remain.min(left);
            t0 += step;
            left -= step;
            remain -= step;
            let p = (w[0].0 + dx * t0 / len, w[0].1 + dy * t0 / len);
            if on {
                if current.is_empty() {
                    current.push((
                        w[0].0 + dx * (t0 - step) / len,
                        w[0].1 + dy * (t0 - step) / len,
                    ));
                }
                current.push(p);
            }
        }
    }
    if on && current.len() >= 2 {
        out.push(current);
    }
    out
}

fn line_end_shaft_inset(end: LineEndStyle, stroke_f: f64) -> f64 {
    let hl = end.len_mul * stroke_f;
    match end.kind {
        // Official arrow keeps the shaft through the open chevron. Oval and
        // diamond are centered on the endpoint, so the shaft end sits under
        // the marker; trimming at the inner rim left a visible gap.
        LineEndKind::Arrow | LineEndKind::Oval | LineEndKind::Diamond => 0.0,
        // Triangle and stealth keep the tip on the endpoint; the shaft meets under the fill.
        LineEndKind::Triangle | LineEndKind::Stealth => hl * 0.75,
    }
}

fn paint_styled_polyline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    style: &LineStyle,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    let total = polyline_len(pts);
    if total <= 1e-9 {
        return;
    }
    let head_in = style
        .head
        .map(|e| line_end_shaft_inset(e, stroke_f))
        .unwrap_or(0.0);
    let tail_in = style
        .tail
        .map(|e| line_end_shaft_inset(e, stroke_f))
        .unwrap_or(0.0);
    let trimmed = trim_polyline(pts, head_in, tail_in);
    let runs = if let Some(pattern) = style.dash.as_deref() {
        if trimmed.len() >= 2 {
            dash_polylines(&trimmed, pattern)
        } else {
            Vec::new()
        }
    } else if trimmed.len() >= 2 {
        vec![trimmed]
    } else {
        Vec::new()
    };
    for (offset, stripe) in compound_stripes(style.compound, stroke_f) {
        for run in &runs {
            let shifted = offset_polyline(run, offset);
            stroke_open_polyline(rgb, width, height, &shifted, stripe, style.cap, color);
        }
    }
    if let Some(end) = style.head {
        if let Some((p, dir)) = point_along(pts, 0.0) {
            paint_line_end(
                rgb,
                width,
                height,
                p,
                (-dir.0, -dir.1),
                stroke_f,
                end,
                color,
            );
        }
    }
    if let Some(end) = style.tail {
        if let Some((p, dir)) = point_along(pts, total) {
            paint_line_end(rgb, width, height, p, dir, stroke_f, end, color);
        }
    }
}

fn stroke_open_polyline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    for w in pts.windows(2) {
        stroke_segment(rgb, width, height, w[0], w[1], stroke_f, cap, color);
    }
    if cap == LineCapKind::Round && pts.len() > 2 {
        let half = stroke_f * 0.5;
        let closed = polyline_closed(pts);
        let last = if closed { pts.len() - 1 } else { pts.len() - 1 };
        let start = if closed { 0 } else { 1 };
        for p in &pts[start..last] {
            fill_disc(rgb, width, height, p.0, p.1, half, color);
        }
        if closed {
            fill_disc(rgb, width, height, pts[0].0, pts[0].1, half, color);
        }
    } else {
        stroke_miter_joins(rgb, width, height, pts, stroke_f * 0.5, color);
    }
}

fn stroke_open_polyline_union(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f64, f64)],
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    if pts.len() < 2 || stroke_f <= 0.0 {
        return;
    }
    let half = stroke_f * 0.5;
    let pad =
        half + if cap == LineCapKind::Square {
            half
        } else {
            0.0
        } + 1.0;
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for w in pts.windows(2) {
        min_x = min_x.min((w[0].0.min(w[1].0) - pad).floor() as i32);
        min_y = min_y.min((w[0].1.min(w[1].1) - pad).floor() as i32);
        max_x = max_x.max((w[0].0.max(w[1].0) + pad).ceil() as i32);
        max_y = max_y.max((w[0].1.max(w[1].1) + pad).ceil() as i32);
    }
    min_x = min_x.max(0);
    min_y = min_y.max(0);
    max_x = max_x.min(width as i32 - 1);
    max_y = max_y.min(height as i32 - 1);
    if min_x > max_x || min_y > max_y {
        return;
    }
    let cov_w = (max_x - min_x + 1) as usize;
    let mut cov = vec![0u8; cov_w * (max_y - min_y + 1) as usize];
    for w in pts.windows(2) {
        let p0 = w[0];
        let p1 = w[1];
        let len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
        let smin_x = ((p0.0.min(p1.0) - pad).floor() as i32).max(min_x);
        let smin_y = ((p0.1.min(p1.1) - pad).floor() as i32).max(min_y);
        let smax_x = ((p0.0.max(p1.0) + pad).ceil() as i32).min(max_x);
        let smax_y = ((p0.1.max(p1.1) + pad).ceil() as i32).min(max_y);
        for py in smin_y..=smax_y {
            for px in smin_x..=smax_x {
                let c = segment_cover(px, py, p0, p1, len, half, cap);
                if c == 0 {
                    continue;
                }
                let i = (py - min_y) as usize * cov_w + (px - min_x) as usize;
                if c > cov[i] {
                    cov[i] = c;
                }
            }
        }
    }
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let c = cov[(py - min_y) as usize * cov_w + (px - min_x) as usize];
            if c > 0 {
                blend(rgb, width, height, px, py, color, c);
            }
        }
    }
}

fn stroke_segment(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    p0: (f64, f64),
    p1: (f64, f64),
    stroke_f: f64,
    cap: LineCapKind,
    color: [u8; 3],
) {
    let half = stroke_f * 0.5;
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len = (dx * dx + dy * dy).sqrt();
    let pad =
        half + if cap == LineCapKind::Square {
            half
        } else {
            0.0
        } + 1.0;
    let min_x = (p0.0.min(p1.0) - pad).floor() as i32;
    let min_y = (p0.1.min(p1.1) - pad).floor() as i32;
    let max_x = (p0.0.max(p1.0) + pad).ceil() as i32;
    let max_y = (p0.1.max(p1.1) + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let cov = segment_cover(px, py, p0, p1, len, half, cap);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn segment_cover(
    px: i32,
    py: i32,
    p0: (f64, f64),
    p1: (f64, f64),
    len: f64,
    half: f64,
    cap: LineCapKind,
) -> u8 {
    let cx = px as f64 + 0.5;
    let cy = py as f64 + 0.5;
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let ax = cx - p0.0;
    let ay = cy - p0.1;
    let (t, dist) = if len <= 1e-9 {
        (0.0, (ax * ax + ay * ay).sqrt())
    } else {
        let t = (ax * dx + ay * dy) / (len * len);
        match cap {
            LineCapKind::Flat => {
                if t < 0.0 || t > 1.0 {
                    return 0;
                }
                let sx = p0.0 + t * dx;
                let sy = p0.1 + t * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
            LineCapKind::Round => {
                let tc = t.clamp(0.0, 1.0);
                let sx = p0.0 + tc * dx;
                let sy = p0.1 + tc * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
            LineCapKind::Square => {
                let e = if len > 0.0 { half / len } else { 0.0 };
                if t < -e || t > 1.0 + e {
                    return 0;
                }
                let tc = t.clamp(-e, 1.0 + e);
                let sx = p0.0 + tc * dx;
                let sy = p0.1 + tc * dy;
                (t, (cx - sx).hypot(cy - sy))
            }
        }
    };
    let _ = t;
    aa_cover(half, dist)
}

fn aa_cover(half: f64, dist: f64) -> u8 {
    let lo = half - 0.5;
    let hi = half + 0.5;
    if dist <= lo {
        255
    } else if dist >= hi {
        0
    } else {
        ((hi - dist) * 255.0).round().clamp(0.0, 255.0) as u8
    }
}

fn fill_disc(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    color: [u8; 3],
) {
    if radius <= 0.0 {
        return;
    }
    let pad = radius + 1.0;
    let min_x = (cx - pad).floor() as i32;
    let min_y = (cy - pad).floor() as i32;
    let max_x = (cx + pad).ceil() as i32;
    let max_y = (cy + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let dist = (px as f64 + 0.5 - cx).hypot(py as f64 + 0.5 - cy);
            let cov = aa_cover(radius, dist);
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

fn fill_poly(rgb: &mut [u8], width: u32, height: u32, pts: &[(f64, f64)], color: [u8; 3]) {
    fill_poly_parts(rgb, width, height, &[pts], color);
}

fn dist_to_seg(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-18 {
        return (x - a.0).hypot(y - a.1);
    }
    let t = ((x - a.0) * dx + (y - a.1) * dy) / len2;
    let t = t.clamp(0.0, 1.0);
    (x - (a.0 + t * dx)).hypot(y - (a.1 + t * dy))
}

fn paint_line_end(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    tip: (f64, f64),
    dir: (f64, f64),
    stroke_f: f64,
    end: LineEndStyle,
    color: [u8; 3],
) {
    let mut dx = dir.0;
    let mut dy = dir.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        dx = 1.0;
        dy = 0.0;
    } else {
        dx /= len;
        dy /= len;
    }
    let px = -dy;
    let py = dx;
    let hw = end.width_mul * stroke_f * 0.5;
    let hl = end.len_mul * stroke_f;
    let back = (tip.0 - dx * hl, tip.1 - dy * hl);
    match end.kind {
        LineEndKind::Triangle => {
            fill_poly(
                rgb,
                width,
                height,
                &[
                    tip,
                    (back.0 + px * hw, back.1 + py * hw),
                    (back.0 - px * hw, back.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Arrow => {
            // Official arrow is an open chevron: two barbs stroked at the line
            // width with round caps, tip on the endpoint, interior not filled.
            let left = (back.0 + px * hw, back.1 + py * hw);
            let right = (back.0 - px * hw, back.1 - py * hw);
            stroke_segment(
                rgb,
                width,
                height,
                tip,
                left,
                stroke_f,
                LineCapKind::Round,
                color,
            );
            stroke_segment(
                rgb,
                width,
                height,
                tip,
                right,
                stroke_f,
                LineCapKind::Round,
                color,
            );
        }
        LineEndKind::Stealth => {
            let notch = (tip.0 - dx * hl * 0.65, tip.1 - dy * hl * 0.65);
            fill_poly(
                rgb,
                width,
                height,
                &[
                    tip,
                    (back.0 + px * hw, back.1 + py * hw),
                    notch,
                    (back.0 - px * hw, back.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Diamond => {
            // Official diamond is centered on the endpoint and extends past it.
            let outer = (tip.0 + dx * hl * 0.5, tip.1 + dy * hl * 0.5);
            let inner = (tip.0 - dx * hl * 0.5, tip.1 - dy * hl * 0.5);
            fill_poly(
                rgb,
                width,
                height,
                &[
                    outer,
                    (tip.0 + px * hw, tip.1 + py * hw),
                    inner,
                    (tip.0 - px * hw, tip.1 - py * hw),
                ],
                color,
            );
        }
        LineEndKind::Oval => {
            // Official oval is centered on the endpoint and extends past it.
            let outer = (tip.0 + dx * hl * 0.5, tip.1 + dy * hl * 0.5);
            let inner = (tip.0 - dx * hl * 0.5, tip.1 - dy * hl * 0.5);
            fill_rotated_ellipse(rgb, width, height, outer, inner, hw, color);
        }
    }
}

fn fill_rotated_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    tip: (f64, f64),
    back: (f64, f64),
    hw: f64,
    color: [u8; 3],
) {
    let cx = (tip.0 + back.0) * 0.5;
    let cy = (tip.1 + back.1) * 0.5;
    let ax = (tip.0 - back.0) * 0.5;
    let ay = (tip.1 - back.1) * 0.5;
    let alen = (ax * ax + ay * ay).sqrt().max(1e-9);
    let ux = ax / alen;
    let uy = ay / alen;
    let vx = -uy;
    let vy = ux;
    let rx = alen;
    let ry = hw;
    let pad = rx.max(ry) + 1.0;
    let min_x = (cx - pad).floor() as i32;
    let min_y = (cy - pad).floor() as i32;
    let max_x = (cx + pad).ceil() as i32;
    let max_y = (cy + pad).ceil() as i32;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let dx = px as f64 + 0.5 - cx;
            let dy = py as f64 + 0.5 - cy;
            let u = (dx * ux + dy * uy) / rx;
            let v = (dx * vx + dy * vy) / ry;
            let f = u * u + v * v;
            // Coverage uses pixel-space distance to the ellipse edge. Feeding
            // the normalized radius to aa_cover(1.0, .) soft-blurs the disc.
            let cov = if f <= 1e-18 {
                255
            } else {
                let g = f.sqrt();
                let gx = u * (ux / rx) + v * (vx / ry);
                let gy = u * (uy / rx) + v * (vy / ry);
                let grad_g = (gx * gx + gy * gy).sqrt() / g;
                let dist = if grad_g > 1e-12 {
                    (g - 1.0) / grad_g
                } else {
                    g - 1.0
                };
                aa_cover(0.0, dist)
            };
            if cov > 0 {
                blend(rgb, width, height, px, py, color, cov);
            }
        }
    }
}

/// 1 像素和 2 像素不透明实线斜线走 GDI+ 抗锯齿，覆盖率与 PowerPoint 16.0 对齐。
fn paint_diag_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_line(x0, y0, x1, y1, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

/// 1 像素横线两端是约 75% 覆盖；2 像素横线是实心，不含终点像素，并向上加一像素。
fn paint_h_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    x1: i32,
    y: i32,
    sw: i32,
    color: [u8; 3],
) {
    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    if sw == 2 {
        for py in (y - 1)..y + 1 {
            for px in lo..hi {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
        return;
    }
    for px in lo..=hi {
        let cov = if px == lo || px == hi { 191 } else { 255 };
        blend(rgb, width, height, px, y, color, cov);
    }
}

/// 2 像素竖线与横线同一套取整。1 像素竖线只涂一列，起点约 5/8 覆盖、终点约 7/8 覆盖。
fn paint_v_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y0: i32,
    y1: i32,
    sw: i32,
    color: [u8; 3],
) {
    let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    if sw == 2 {
        for px in (x - 1)..x + 1 {
            for py in lo..hi {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
        return;
    }
    for py in lo..=hi {
        let cov = if py == lo {
            159
        } else if py == hi {
            223
        } else {
            255
        };
        blend(rgb, width, height, x, py, color, cov);
    }
}

/// 直角折线连接符。`bentConnector2` 是 L，`bentConnector3` 是带 `adj1` 的 Z。
/// `bentConnector4` 带 `adj1` / `adj2`，`bentConnector5` 再带 `adj3`，转折按 ECMA-376 预设几何。
/// 不透明实线 1 或 2 像素仍走原来的对齐路径，可带翻转。虚线、箭头、圆头或方头、复合线、其它宽度或非直角旋转走近似路径。1 像素无像素偏移，2 像素半像素偏移，圆角接缝，平头线帽。
fn paint_elbow(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let ang = rot_radians(xfrm.attr("rot"))?;
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let pts = elbow_points(
        prst,
        x,
        y,
        cx,
        cy,
        flip_h,
        flip_v,
        elbow_adj(sp_pr, "adj1"),
        elbow_adj(sp_pr, "adj2"),
        elbow_adj(sp_pr, "adj3"),
        dpi,
    );
    if pts.is_empty() {
        return Err(unsupported());
    }
    let mid = (
        (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
        (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
    );
    let pts = rotate_pts(&pts, mid.0, mid.1, ang);
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) {
                if !paint_elbow_line(rgb, width, height, &pts, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let pts: Vec<(f64, f64)> = pts
                .iter()
                .map(|(px, py)| (*px as f64, *py as f64))
                .collect();
            paint_styled_polyline(rgb, width, height, &pts, stroke_f, &style, color);
            Ok(())
        },
    )
}

fn elbow_adj(sp_pr: &Element, name: &str) -> i64 {
    sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.child_by_local("avLst"))
        .and_then(|list| {
            list.element_children()
                .find(|el| el.attr("name") == Some(name))
        })
        .and_then(|gd| gd.attr("fmla"))
        .and_then(|fmla| fmla.strip_prefix("val "))
        .and_then(|raw| raw.parse::<i64>().ok())
        .unwrap_or(50_000)
}

fn elbow_points(
    prst: &str,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    flip_h: bool,
    flip_v: bool,
    adj1: i64,
    adj2: i64,
    adj3: i64,
    dpi: RenderDpi,
) -> Vec<(f32, f32)> {
    let along = |len: i64, adj: i64| (len as i128 * adj as i128 / 100_000) as i64;
    let raw = match prst {
        "bentConnector2" => vec![(x, y), (x + cx, y), (x + cx, y + cy)],
        "bentConnector3" => {
            let mid = x + along(cx, adj1);
            vec![(x, y), (mid, y), (mid, y + cy), (x + cx, y + cy)]
        }
        "bentConnector4" => {
            let x1 = x + along(cx, adj1);
            let y2 = y + along(cy, adj2);
            vec![(x, y), (x1, y), (x1, y2), (x + cx, y2), (x + cx, y + cy)]
        }
        "bentConnector5" => {
            let x1 = x + along(cx, adj1);
            let y2 = y + along(cy, adj2);
            let x3 = x + along(cx, adj3);
            vec![
                (x, y),
                (x1, y),
                (x1, y2),
                (x3, y2),
                (x3, y + cy),
                (x + cx, y + cy),
            ]
        }
        _ => return Vec::new(),
    };
    raw.into_iter()
        .map(|(px, py)| {
            let px = if flip_h { x + cx - (px - x) } else { px };
            let py = if flip_v { y + cy - (py - y) } else { py };
            (emu_f(px, dpi) as f32, emu_f(py, dpi) as f32)
        })
        .collect()
}

fn paint_elbow_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f32, f32)],
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_polyline(pts, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

/// 弯曲连接符。`curvedConnector2` 是一段三次贝塞尔，`curvedConnector3` 是带 `adj1` 的两段三次贝塞尔。
/// `curvedConnector4` / `curvedConnector5` 按同一套 ECMA-376 预设再加 `adj2` / `adj3` 的多段三次贝塞尔。
/// 不透明实线 1 或 2 像素仍走原来的对齐路径，可带翻转。虚线、箭头、圆头或方头、复合线、其它宽度或非直角旋转走近似路径。1 像素无像素偏移，2 像素半像素偏移，圆角接缝，平头线帽。
/// 控制点按 ECMA-376 预设几何做 EMU 整数运算后再换成分数像素。
fn paint_curve(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let ang = rot_radians(xfrm.attr("rot"))?;
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx == 0 && cy == 0 {
        return Err(unsupported());
    }
    let stroke = connector_stroke(pkg, part, sp, sp_pr, dpi)?;
    let stroke_f = stroke.width;
    if stroke_f <= 0.0 {
        return Err(unsupported());
    }
    let style = parse_line_style(sp_pr, stroke_f)?;
    let sw = stroke_f.round().max(0.0) as i32;
    let pts = curve_points(
        prst,
        x,
        y,
        cx,
        cy,
        flip_h,
        flip_v,
        elbow_adj(sp_pr, "adj1"),
        elbow_adj(sp_pr, "adj2"),
        elbow_adj(sp_pr, "adj3"),
        dpi,
    );
    if pts.is_empty() {
        return Err(unsupported());
    }
    let mid = (
        (emu_f(x, dpi) + emu_f(x + cx, dpi)) * 0.5,
        (emu_f(y, dpi) + emu_f(y + cy, dpi)) * 0.5,
    );
    let pts = rotate_pts(&pts, mid.0, mid.1, ang);
    let (box_x, box_y, box_w, box_h) = connector_box(x, y, cx, cy, stroke_f, dpi);
    paint_connector_stroke(
        pkg,
        part,
        rgb,
        width,
        height,
        dpi,
        &effects,
        ang,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        stroke,
        sp_pr,
        |rgb, color| {
            if style.exact_solid() && (sw == 1 || sw == 2) {
                if !paint_curve_line(rgb, width, height, &pts, sw, color) {
                    return Err(unsupported());
                }
                return Ok(());
            }
            let flat = flatten_beziers(&pts);
            paint_styled_polyline(rgb, width, height, &flat, stroke_f, &style, color);
            Ok(())
        },
    )
}

fn curve_points(
    prst: &str,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    flip_h: bool,
    flip_v: bool,
    adj1: i64,
    adj2: i64,
    adj3: i64,
    dpi: RenderDpi,
) -> Vec<(f32, f32)> {
    let w = cx;
    let h = cy;
    let raw = match prst {
        "curvedConnector2" => {
            let wd2 = w / 2;
            let hd2 = h / 2;
            vec![(0, 0), (wd2, 0), (w, hd2), (w, h)]
        }
        "curvedConnector3" => {
            let x2 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x1 = x2 / 2;
            let x3 = (w + x2) / 2;
            let hd4 = h / 4;
            let vc = h / 2;
            let y3 = (h as i128 * 3 / 4) as i64;
            vec![
                (0, 0),
                (x1, 0),
                (x2, hd4),
                (x2, vc),
                (x2, y3),
                (x3, h),
                (w, h),
            ]
        }
        "curvedConnector4" => {
            let x2 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x1 = x2 / 2;
            let x3 = (w + x2) / 2;
            let x4 = (x2 + x3) / 2;
            let x5 = (x3 + w) / 2;
            let y4 = (h as i128 * adj2 as i128 / 100_000) as i64;
            let y1 = y4 / 2;
            let y2 = y1 / 2;
            let y3 = (y1 + y4) / 2;
            let y5 = (h + y4) / 2;
            vec![
                (0, 0),
                (x1, 0),
                (x2, y2),
                (x2, y1),
                (x2, y3),
                (x4, y4),
                (x3, y4),
                (x5, y4),
                (w, y5),
                (w, h),
            ]
        }
        "curvedConnector5" => {
            let x3 = (w as i128 * adj1 as i128 / 100_000) as i64;
            let x6 = (w as i128 * adj3 as i128 / 100_000) as i64;
            let x1 = (x3 + x6) / 2;
            let x2 = x3 / 2;
            let x4 = (x3 + x1) / 2;
            let x5 = (x6 + x1) / 2;
            let x7 = (x6 + w) / 2;
            let y4 = (h as i128 * adj2 as i128 / 100_000) as i64;
            let y1 = y4 / 2;
            let y2 = y1 / 2;
            let y3 = (y1 + y4) / 2;
            let y5 = (h + y4) / 2;
            let y6 = (y5 + y4) / 2;
            let y7 = (y5 + h) / 2;
            vec![
                (0, 0),
                (x2, 0),
                (x3, y2),
                (x3, y1),
                (x3, y3),
                (x4, y4),
                (x1, y4),
                (x5, y4),
                (x6, y6),
                (x6, y5),
                (x6, y7),
                (x7, h),
                (w, h),
            ]
        }
        _ => return Vec::new(),
    };
    raw.into_iter()
        .map(|(px, py)| {
            let px = x + px;
            let py = y + py;
            let px = if flip_h { x + cx - (px - x) } else { px };
            let py = if flip_v { y + cy - (py - y) } else { py };
            (emu_f(px, dpi) as f32, emu_f(py, dpi) as f32)
        })
        .collect()
}

fn paint_curve_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    pts: &[(f32, f32)],
    sw: i32,
    color: [u8; 3],
) -> bool {
    fill_device_beziers(pts, sw, |px, py, cov| {
        blend(rgb, width, height, px, py, color, cov);
    })
}

fn paint_rect(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if let Some(three) = super::shape3d::Shape3D::parse(sp_pr, dpi) {
        if three.projects_mesh() || three.has_visible_extrusion() {
            if let Some(xfrm) = sp_pr.child_by_local("xfrm") {
                let (x, y, cx, cy) = map_box(xfrm, chain);
                let (x, y, w, h) = (
                    emu_px(x, dpi),
                    emu_px(y, dpi),
                    emu_px(cx, dpi),
                    emu_px(cy, dpi),
                );
                if w > 0 && h > 0 {
                    let face = sp_pr.child_by_local("solidFill").and_then(opaque_rgb);
                    if three.projects_mesh() {
                        super::shape3d::paint_projected_mesh(
                            rgb,
                            width,
                            height,
                            &three,
                            x,
                            y,
                            x + w,
                            y + h,
                            |px, py| super::shape3d::rect_cover(px, py, x, y, w, h),
                            face,
                        );
                        let effects = parse_shape_effects(pkg, part, sp_pr)?;
                        paint_rect_inner_and_tx(
                            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y,
                            w, h,
                        );
                        return Ok(());
                    }
                    super::shape3d::paint_extrusion(
                        rgb,
                        width,
                        height,
                        &three,
                        x,
                        y,
                        x + w,
                        y + h,
                        |px, py| super::shape3d::rect_cover(px, py, x, y, w, h),
                        face,
                    );
                }
            }
        }
    }
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    if !effects.is_empty()
        && paint_rect_effects(pkg, part, sp_pr, chain, dpi, rgb, width, height, &effects)?
    {
        if let Some(xfrm) = sp_pr.child_by_local("xfrm") {
            let (x, y, cx, cy) = map_box(xfrm, chain);
            let (x, y, w, h) = (
                emu_px(x, dpi),
                emu_px(y, dpi),
                emu_px(cx, dpi),
                emu_px(cy, dpi),
            );
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
        }
        return Ok(());
    }
    if let Some(stroked) = stroked_rect(pkg, part, sp_pr, chain, dpi)? {
        if !paint_stroked_rect(
            rgb,
            width,
            height,
            stroked.x,
            stroked.y,
            stroked.w,
            stroked.h,
            stroked.fill,
            stroked.stroke,
            stroked.sw,
        ) {
            return Err(unsupported());
        }
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, stroked.x, stroked.y,
            stroked.w, stroked.h,
        );
        return Ok(());
    }
    if let Some((color, x, y, w, h)) = plain_rect(sp, chain, dpi) {
        fill_rect(rgb, width, height, x, y, w, h, color);
        overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some((color, alpha, x, y, w, h)) = translucent_rect(sp, chain, dpi) {
        blend_rect(rgb, width, height, x, y, w, h, color, alpha);
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some((x, y, w, h)) = plain_box(sp, chain, dpi) {
        if uses_bg_fill(sp) {
            paint_bg_fill(rgb, bg, width, height, x, y, x + w, y + h, |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            });
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
        if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            fill_rect(rgb, width, height, x, y, w, h, color);
            overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
        if let Some(color) = style_plain_fill(pkg, part, sp) {
            fill_rect(rgb, width, height, x, y, w, h, color);
            overlay_resolved_rect_stroke(pkg, part, sp, sp_pr, rgb, width, height, x, y, w, h, dpi);
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
            );
            return Ok(());
        }
    }
    if paint_rotated_opaque_rect(pkg, part, sp, sp_pr, chain, rgb, width, height, dpi)? {
        paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, &effects);
        return Ok(());
    }
    if paint_turned_rect_grad_or_blip(
        pkg, part, sp, sp_pr, chain, rgb, width, height, dpi, &effects,
    )? {
        return Ok(());
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    if non_right_angle(sp_pr) {
        // 先画出填充和能稳定的描边，不再因非直角旋转加任何描边就整页失败。
        paint_turned_rect_remainder(
            pkg, part, sp, sp_pr, chain, rgb, bg, width, height, dpi, &effects,
        )?;
        return Ok(());
    }
    if rotated(sp_pr) {
        if let Some(fill) = sp_pr.child_by_local("pattFill") {
            let patt = parse_patt_fill(pkg, part, fill)?;
            let (x, y, cx, cy) = map_box(xfrm, chain);
            let xf = emu_f(x, dpi);
            let yf = emu_f(y, dpi);
            let wf = emu_f(cx, dpi);
            let hf = emu_f(cy, dpi);
            let ang = rot_radians(xfrm.attr("rot"))?;
            let cxp = xf + wf / 2.0;
            let cyp = yf + hf / 2.0;
            let ring = [
                rotate_about(xf, yf, cxp, cyp, ang),
                rotate_about(xf + wf, yf, cxp, cyp, ang),
                rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
                rotate_about(xf, yf + hf, cxp, cyp, ang),
            ];
            fill_rings_pattern(rgb, width, height, &[ring.to_vec()], patt, dpi, xf, yf);
            overlay_turned_rect_line(
                pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
            )?;
            let (tx, ty, tw, th) = (
                emu_px(x, dpi),
                emu_px(y, dpi),
                emu_px(cx, dpi),
                emu_px(cy, dpi),
            );
            paint_rect_inner_and_tx(
                pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, tx, ty, tw, th,
            );
        }
        return Ok(());
    }
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    if sp_pr.child_by_local("noFill").is_some() && line_is_clear(sp_pr) {
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if sp_pr.child_by_local("gradFill").is_some() {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_gradient(rgb, width, height, x, y, w, h, grad);
        }
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_blip_fill(
            pkg,
            part,
            fill,
            x,
            y,
            w as u32,
            h as u32,
            rgb,
            width,
            height,
            dpi,
            |_, _| 255,
        )?;
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_patt_box(rgb, width, height, x, y, w, h, patt, dpi);
        overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
        return Ok(());
    }
    // 直角矩形：简单 1/2 像素实线已在前面画过。这里补画被那些路径跳过的填充，
    // 以及已知虚线、非 1/2 像素实线、或无 a:ln 时的 lnRef 描边，以及已知复合线或线端。
    // 未知线型仍省略，不整页失败。
    let leftover_fill = leftover_axis_rect_fill(pkg, part, sp_pr)?;
    let fancy_line = parse_shape_line_fill(pkg, part, sp_pr)?.is_some();
    let resolved = resolved_shape_stroke(pkg, part, sp, sp_pr, dpi);
    let styled = sp_pr
        .child_by_local("ln")
        .is_some_and(ln_needs_styled_polyline);
    if leftover_fill.is_some() || fancy_line || resolved.is_some() || styled {
        if let Some((color, alpha)) = leftover_fill {
            if alpha == 255 {
                fill_rect(rgb, width, height, x, y, w, h, color);
            } else {
                blend_rect(rgb, width, height, x, y, w, h, color, alpha);
            }
        }
        let outline = rect_outline_pts(x, y, w, h);
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
        } else if let Some(stroke) = resolved {
            paint_rect_outline_stroke(rgb, width, height, x, y, w, h, &stroke);
        } else if fancy_line {
            overlay_rect_line(pkg, part, sp_pr, rgb, width, height, x, y, w, h, dpi)?;
        }
        paint_rect_inner_and_tx(
            pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, &effects, x, y, w, h,
        );
    }
    Ok(())
}

enum ShapeLineFill {
    Patt(super::pattern_fill::PatternFill),
    Grad(LinearGrad),
    Solid { color: [u8; 3], alpha: u8 },
    Blip,
}

fn parse_shape_line_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
) -> Result<Option<ShapeLineFill>, Error> {
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(None);
    }
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return Ok(None);
    };
    if let Some(el) = ln.child_by_local("pattFill") {
        return Ok(Some(ShapeLineFill::Patt(parse_patt_fill(pkg, part, el)?)));
    }
    if let Some(el) = ln.child_by_local("gradFill") {
        return Ok(shape_gradient_el(pkg, part, el).map(ShapeLineFill::Grad));
    }
    if ln.child_by_local("blipFill").is_some() {
        return Ok(Some(ShapeLineFill::Blip));
    }
    if ln.child_by_local("grpFill").is_some() {
        return Ok(None);
    }
    if let Some(fill) = ln.child_by_local("solidFill") {
        if stroke_color(sp_pr)?.is_some() {
            return Ok(None);
        }
        if let Some(clr) = only_child(fill) {
            if let Some((color, alpha)) = color_rgba(pkg, part, clr) {
                if alpha == 0 {
                    return Ok(None);
                }
                return Ok(Some(ShapeLineFill::Solid { color, alpha }));
            }
        }
    }
    Ok(None)
}

fn apply_shape_line_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    fill: &ShapeLineFill,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    match fill {
        ShapeLineFill::Patt(patt) => {
            apply_patt_stroke_mask(rgb, width, height, mask, *patt, dpi, box_x, box_y);
        }
        ShapeLineFill::Grad(grad) => {
            apply_gradient_stroke_mask(rgb, width, height, mask, grad, box_x, box_y, box_w, box_h);
        }
        ShapeLineFill::Solid { color, alpha } => {
            apply_solid_stroke_mask(rgb, width, height, mask, *color, *alpha);
        }
        ShapeLineFill::Blip => {
            if let Some(el) = sp_pr
                .child_by_local("ln")
                .and_then(|ln| ln.child_by_local("blipFill"))
            {
                let dx = box_x.round() as i32;
                let dy = box_y.round() as i32;
                let dw = box_w.round().max(1.0) as u32;
                let dh = box_h.round().max(1.0) as u32;
                paint_blip_fill(
                    pkg,
                    part,
                    el,
                    dx,
                    dy,
                    dw,
                    dh,
                    rgb,
                    width,
                    height,
                    dpi,
                    |px, py| rgb_mask_cover(mask, width, height, px, py),
                )?;
            }
        }
    }
    Ok(())
}

fn apply_solid_stroke_mask(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    mask: &[u8],
    color: [u8; 3],
    alpha: u8,
) {
    let Some((x0, y0, x1, y1)) = rgb_mask_bounds(mask, width, height) else {
        return;
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = rgb_mask_cover(mask, width, height, x, y);
            if cov == 0 {
                continue;
            }
            if alpha == 255 {
                blend(rgb, width, height, x, y, color, cov);
            } else {
                let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
                blend_src_over(rgb, width, height, x, y, color, cov);
            }
        }
    }
}

fn write_mask_cover(mask: &mut [u8], width: u32, height: u32, x: i32, y: i32, cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    mask[i] = mask[i].max(cov);
    mask[i + 1] = mask[i + 1].max(cov);
    mask[i + 2] = mask[i + 2].max(cov);
}

fn blank_rgb_mask(width: u32, height: u32) -> Vec<u8> {
    vec![0u8; width as usize * height as usize * 3]
}

fn paint_rect_outline_mask(
    mask: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    stroke_f: f64,
    align_in: bool,
) {
    if w <= 0 || h <= 0 || stroke_f <= 0.0 {
        return;
    }
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    let mut pts = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    if align_in {
        pts = inset_closed_polyline(&pts, stroke_f * 0.5);
    }
    stroke_open_polyline(
        mask,
        width,
        height,
        &pts,
        stroke_f,
        LineCapKind::Flat,
        [255, 255, 255],
    );
}

fn leftover_axis_rect_fill(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
) -> Result<Option<([u8; 3], u8)>, Error> {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(clr) = only_child(fill) {
            if let Some(pair) = color_rgba(pkg, part, clr) {
                return Ok(Some(pair));
            }
        }
        if let Some(color) = opaque_rgb(fill) {
            return Ok(Some((color, 255)));
        }
    }
    if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
        return Ok(Some((color, 255)));
    }
    Ok(None)
}

fn overlay_rect_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line_is_clear(sp_pr) {
        return Ok(());
    }
    if w > 0 && h > 0 {
        let outline = rect_outline_pts(x, y, w, h);
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
            return Ok(());
        }
    }
    if let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? {
        let stroke_f = stroke_width_f(sp_pr, dpi);
        if stroke_f > 0.0 && w > 0 && h > 0 {
            let mut mask = blank_rgb_mask(width, height);
            let align_in = sp_pr.child_by_local("ln").and_then(|ln| ln.attr("algn")) == Some("in");
            paint_rect_outline_mask(&mut mask, width, height, x, y, w, h, stroke_f, align_in);
            apply_shape_line_fill(
                pkg,
                part,
                sp_pr,
                rgb,
                width,
                height,
                &mask,
                &fill,
                dpi,
                f64::from(x),
                f64::from(y),
                f64::from(w),
                f64::from(h),
            )?;
        }
        return Ok(());
    }
    if let Ok(Some(stroke)) = stroke_color(sp_pr) {
        let sw = stroke_px(sp_pr, dpi);
        if sw == 1 || sw == 2 {
            let _ = paint_stroked_rect(rgb, width, height, x, y, w, h, None, stroke, sw);
        }
    }
    Ok(())
}

fn ellipse_outline_polyline(oval: &Oval, turned: bool) -> Vec<(f64, f64)> {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = (oval.w / 2.0).max(0.0);
    let ry = (oval.h / 2.0).max(0.0);
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    // Dense enough for dash gaps on typical slide export sizes; closed ring.
    let steps = ((rx + ry) * 0.75).clamp(48.0, 256.0) as usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..steps {
        let t = std::f64::consts::TAU * (i as f64) / (steps as f64);
        let mut x = cx + rx * t.cos();
        let mut y = cy + ry * t.sin();
        if oval.flip_h {
            x = 2.0 * cx - x;
        }
        if oval.flip_v {
            y = 2.0 * cy - y;
        }
        if turned && oval.ang.abs() > 1e-12 {
            let (x2, y2) = rotate_about(x, y, cx, cy, oval.ang);
            x = x2;
            y = y2;
        }
        pts.push((x, y));
    }
    if let Some(first) = pts.first().copied() {
        pts.push(first);
    }
    pts
}

fn paint_styled_ellipse_outline(
    ln: &Element,
    color: [u8; 3],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    oval: &Oval,
    turned: bool,
) {
    let Ok(style) = parse_line_style_from_ln(ln, oval.stroke_f) else {
        return;
    };
    let mut pts = ellipse_outline_polyline(oval, turned);
    if pts.len() < 2 {
        return;
    }
    let inset = ln_align_inset_px(Some(ln), oval.stroke_f);
    if inset > 0.0 {
        pts = inset_closed_polyline(&pts, inset);
    }
    // Closed dash/compound/cap outlines reuse the polyline path (same as diamond/triangle).
    paint_styled_polyline(rgb, width, height, &pts, oval.stroke_f, &style, color);
}

fn overlay_ellipse_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    oval: &Oval,
    turned: bool,
) -> Result<(), Error> {
    if oval.stroke_f <= 0.0 || oval.w <= 0.0 || oval.h <= 0.0 {
        return Ok(());
    }
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln_needs_styled_polyline(ln) {
            if let Ok(Some(color)) = stroke_color(sp_pr) {
                paint_styled_ellipse_outline(ln, color, rgb, width, height, oval, turned);
            }
            return Ok(());
        }
    }
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    let mut mask = blank_rgb_mask(width, height);
    if turned {
        paint_ellipse_turned_outline_mask(&mut mask, width, height, oval);
    } else {
        paint_ellipse_outline_mask(&mut mask, width, height, oval);
    }
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, oval.x, oval.y, oval.w, oval.h,
    )?;
    Ok(())
}

fn paint_ellipse_outline_mask(mask: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let half = oval.stroke_f / 2.0;
    let (outer_rx, outer_ry, inner_rx, inner_ry) = if oval.align_in {
        (rx, ry, (rx - oval.stroke_f).max(0.0), (ry - oval.stroke_f).max(0.0))
    } else {
        (rx + half, ry + half, (rx - half).max(0.0), (ry - half).max(0.0))
    };
    let x0 = (oval.x - half).floor() as i32 - 1;
    let y0 = (oval.y - half).floor() as i32 - 1;
    let x1 = (oval.x + oval.w + half).ceil() as i32 + 1;
    let y1 = (oval.y + oval.h + half).ceil() as i32 + 1;
    for py in y0..y1 {
        for px in x0..x1 {
            let outer = ellipse_cover(px, py, cx, cy, outer_rx, outer_ry);
            let inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                ellipse_cover(px, py, cx, cy, inner_rx, inner_ry)
            } else {
                0.0
            };
            let cov = cover_byte((outer - inner).clamp(0.0, 1.0), 255);
            write_mask_cover(mask, width, height, px, py, cov);
        }
    }
}

fn paint_ellipse_turned_outline_mask(mask: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let half = oval.stroke_f / 2.0;
    let (outer_rx, outer_ry, inner_rx, inner_ry) = if oval.align_in {
        (rx, ry, (rx - oval.stroke_f).max(0.0), (ry - oval.stroke_f).max(0.0))
    } else {
        (rx + half, ry + half, (rx - half).max(0.0), (ry - half).max(0.0))
    };
    let pad = oval.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad);
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                oval.ang,
                oval.flip_h,
                oval.flip_v,
            );
            let outer = ellipse_cover_at(lx, ly, cx, cy, outer_rx, outer_ry);
            let inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                ellipse_cover_at(lx, ly, cx, cy, inner_rx, inner_ry)
            } else {
                0.0
            };
            let cov = cover_byte((outer - inner).clamp(0.0, 1.0), 255);
            write_mask_cover(mask, width, height, px, py, cov);
        }
    }
}

fn overlay_round_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    round: &Round,
    turned: bool,
) -> Result<(), Error> {
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    if round.stroke_f <= 0.0 || round.wf <= 0.0 || round.hf <= 0.0 {
        return Ok(());
    }
    let mut mask = blank_rgb_mask(width, height);
    paint_round_outline_mask(&mut mask, width, height, round, turned);
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, round.xf, round.yf, round.wf,
        round.hf,
    )?;
    Ok(())
}

fn paint_round_outline_mask(mask: &mut [u8], width: u32, height: u32, round: &Round, turned: bool) {
    let half = round.stroke_f / 2.0;
    let x = round.xf;
    let y = round.yf;
    let w = round.wf;
    let h = round.hf;
    let r = round.radius_f;
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = if turned {
        turned_aabb(x, y, w, h, round.ang, pad)
    } else {
        (
            (x - half).floor() as i32 - 1,
            (y - half).floor() as i32 - 1,
            (x + w + half).ceil() as i32 + 1,
            (y + h + half).ceil() as i32 + 1,
        )
    };
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let iw = (w - round.stroke_f).max(0.0);
    let ih = (h - round.stroke_f).max(0.0);
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = if turned {
                world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    round.ang,
                    round.flip_h,
                    round.flip_v,
                )
            } else {
                (f64::from(px) + 0.5, f64::from(py) + 0.5)
            };
            let outer = inside_round_at(
                lx,
                ly,
                x - half,
                y - half,
                w + round.stroke_f,
                h + round.stroke_f,
                r + half,
            );
            let inner = iw > 0.0
                && ih > 0.0
                && inside_round_at(lx, ly, x + half, y + half, iw, ih, (r - half).max(0.0));
            if outer && !inner {
                write_mask_cover(mask, width, height, px, py, 255);
            }
        }
    }
}

fn overlay_geom_lines(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    lines: &[&[(f64, f64)]],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? else {
        return Ok(());
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    if stroke_f <= 0.0 || lines.is_empty() {
        return Ok(());
    }
    let mut mask = blank_rgb_mask(width, height);
    for line in lines {
        stroke_open_polyline(
            &mut mask,
            width,
            height,
            line,
            stroke_f,
            LineCapKind::Round,
            [255, 255, 255],
        );
    }
    apply_shape_line_fill(
        pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, box_x, box_y, box_w, box_h,
    )?;
    Ok(())
}

fn turned_rect_ring(
    xf: f64,
    yf: f64,
    wf: f64,
    hf: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Vec<(f64, f64)> {
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map = |px: f64, py: f64| {
        let mut qx = px;
        let mut qy = py;
        if flip_h {
            qx = 2.0 * cxp - qx;
        }
        if flip_v {
            qy = 2.0 * cyp - qy;
        }
        rotate_about(qx, qy, cxp, cyp, ang)
    };
    vec![
        map(xf, yf),
        map(xf + wf, yf),
        map(xf + wf, yf + hf),
        map(xf, yf + hf),
    ]
}

fn overlay_turned_rect_line(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    ring: &[(f64, f64)],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
) -> Result<(), Error> {
    if line_is_clear(sp_pr) || ring.len() < 4 {
        return Ok(());
    }
    let mut closed = ring.to_vec();
    if closed.first() != closed.last() {
        closed.push(ring[0]);
    }
    if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[closed.as_slice()]) {
        return Ok(());
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(());
    }
    let stroke_f = stroke_width_f(sp_pr, dpi);
    if stroke_f <= 0.0 {
        return Ok(());
    }
    let mut pts = ring.to_vec();
    pts.push(ring[0]);
    let mut mask = blank_rgb_mask(width, height);
    stroke_open_polyline(
        &mut mask,
        width,
        height,
        &pts,
        stroke_f,
        LineCapKind::Flat,
        [255, 255, 255],
    );
    if let Some(fill) = parse_shape_line_fill(pkg, part, sp_pr)? {
        apply_shape_line_fill(
            pkg, part, sp_pr, rgb, width, height, &mask, &fill, dpi, box_x, box_y, box_w, box_h,
        )?;
        return Ok(());
    }
    if let Ok(Some(color)) = stroke_color(sp_pr) {
        apply_solid_stroke_mask(rgb, width, height, &mask, color, 255);
    }
    Ok(())
}

fn paint_turned_rect_remainder(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(());
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let ring = turned_rect_ring(xf, yf, wf, hf, ang, flip_h, flip_v);
    let rings = [ring.clone()];
    if uses_bg_fill(sp) {
        let parts: [&[(f64, f64)]; 1] = [ring.as_slice()];
        if let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&parts) {
            paint_bg_fill(rgb, bg, width, height, x0, y0, x1 + 1, y1 + 1, |px, py| {
                poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &parts)
            });
        }
    } else if let Some((color, alpha)) = leftover_axis_rect_fill(pkg, part, sp_pr)? {
        fill_rings_rgba(rgb, width, height, &rings, color, alpha);
    } else if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        fill_rings_pattern(rgb, width, height, &rings, patt, dpi, xf, yf);
    } else if sp_pr.child_by_local("gradFill").is_some() {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_rings_gradient(
                rgb, width, height, &rings, &grad, xf, yf, wf, hf, ang, flip_h, flip_v,
            );
        }
    } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
        let _ = paint_rings_blip(
            pkg, part, fill, rgb, width, height, dpi, &rings, xf, yf, wf, hf, ang, flip_h, flip_v,
        );
    }
    overlay_turned_rect_line(
        pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
    )?;
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    paint_rect_inner_and_tx(
        pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, effects, tx, ty, tw, th,
    );
    Ok(())
}

fn paint_ellipse(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(mut oval) = oval_box(pkg, part, sp, sp_pr, chain, dpi)? else {
        return Ok(());
    };
    // Fancy/dash outlines are painted by overlay_ellipse_line via styled polyline.
    // Clear oval.stroke so fill_ellipse_device does not also lay a solid ring underneath.
    if sp_pr
        .child_by_local("ln")
        .is_some_and(ln_needs_styled_polyline)
    {
        oval.stroke = None;
    }
    if oval_is_turned(&oval) {
        return paint_ellipse_turned(
            pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &oval, &effects,
        );
    }
    if !effects.is_empty() {
        let cx = oval.x + oval.w / 2.0;
        let cy = oval.y + oval.h / 2.0;
        let rx = oval.w / 2.0;
        let ry = oval.h / 2.0;
        let x0 = oval.x.floor() as i32 - 1;
        let y0 = oval.y.floor() as i32 - 1;
        let x1 = (oval.x + oval.w).ceil() as i32 + 1;
        let y1 = (oval.y + oval.h).ceil() as i32 + 1;
        let sampler = shape_fill_sampler(
            pkg, part, sp_pr, oval.x, oval.y, oval.w, oval.h, 0.0, false, false, dpi,
        )
        .with_ellipse_outline(oval.w, oval.h);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            &effects,
            0.0,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            false,
            false,
            x0,
            y0,
            x1,
            y1,
            |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            &effects,
            x0,
            y0,
            x1,
            y1,
            |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                &effects,
                0.0,
                x0,
                y0,
                x1,
                y1,
                |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            );
            paint_tx(
                pkg,
                part,
                sp,
                oval.x.round() as i32,
                oval.y.round() as i32,
                oval.w.round() as i32,
                oval.h.round() as i32,
                rgb,
                width,
                height,
                dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        if w > 0 && h > 0 {
            let cx = oval.x + oval.w / 2.0;
            let cy = oval.y + oval.h / 2.0;
            let rx = oval.w / 2.0;
            let ry = oval.h / 2.0;
            paint_blip_fill(
                pkg,
                part,
                fill,
                x,
                y,
                w as u32,
                h as u32,
                rgb,
                width,
                height,
                dpi,
                |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
            )?;
        }
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        if w > 0 && h > 0 {
            let cx = oval.x + oval.w / 2.0;
            let cy = oval.y + oval.h / 2.0;
            let rx = oval.w / 2.0;
            let ry = oval.h / 2.0;
            paint_patt_covered(rgb, width, height, x, y, w, h, patt, dpi, |px, py| {
                cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255)
            });
        }
    }
    if uses_bg_fill(sp) {
        let cx = oval.x + oval.w / 2.0;
        let cy = oval.y + oval.h / 2.0;
        let rx = oval.w / 2.0;
        let ry = oval.h / 2.0;
        let x0 = oval.x.floor() as i32 - 1;
        let y0 = oval.y.floor() as i32 - 1;
        let x1 = (oval.x + oval.w).ceil() as i32 + 1;
        let y1 = (oval.y + oval.h).ceil() as i32 + 1;
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, |px, py| {
            cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255)
        });
    } else {
        fill_ellipse(rgb, width, height, &oval);
    }
    overlay_ellipse_line(pkg, part, sp_pr, rgb, width, height, dpi, &oval, false)?;
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let x0 = oval.x.floor() as i32 - 1;
    let y0 = oval.y.floor() as i32 - 1;
    let x1 = (oval.x + oval.w).ceil() as i32 + 1;
    let y1 = (oval.y + oval.h).ceil() as i32 + 1;
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        &effects,
        0.0,
        x0,
        y0,
        x1,
        y1,
        |px, py| cover_byte(ellipse_cover(px, py, cx, cy, rx, ry), 255),
    );
    paint_tx(
        pkg,
        part,
        sp,
        oval.x.round() as i32,
        oval.y.round() as i32,
        oval.w.round() as i32,
        oval.h.round() as i32,
        rgb,
        width,
        height,
        dpi,
    );
    Ok(())
}

fn paint_round(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let effects = parse_shape_effects(pkg, part, sp_pr)?;
    let Some(round) = round_box(pkg, part, sp, sp_pr, chain, dpi)? else {
        return Ok(());
    };
    if round_is_turned(&round) {
        return paint_round_turned(
            pkg, part, sp, sp_pr, rgb, bg, width, height, dpi, &round, &effects,
        );
    }
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            f64::from(round.x),
            f64::from(round.y),
            f64::from(round.w),
            f64::from(round.h),
            0.0,
            false,
            false,
            dpi,
        )
        .with_round_outline(f64::from(round.w), f64::from(round.h), round.radius_f);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            &effects,
            0.0,
            f64::from(round.x),
            f64::from(round.y),
            f64::from(round.w),
            f64::from(round.h),
            false,
            false,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            &effects,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                &effects,
                0.0,
                round.x,
                round.y,
                round.x + round.w,
                round.y + round.h,
                |px, py| {
                    if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                        255
                    } else {
                        0
                    }
                },
            );
            paint_tx(
                pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_blip_fill(
            pkg,
            part,
            fill,
            round.x,
            round.y,
            round.w as u32,
            round.h as u32,
            rgb,
            width,
            height,
            dpi,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_patt_covered(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            patt,
            dpi,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        );
    }
    let inset = round
        .stroke
        .map(|_| {
            stroke_inset(round.radius_f, round.stroke_f)
                .min(round.w / 2)
                .min(round.h / 2)
        })
        .unwrap_or(0);
    if let Some(color) = round.stroke {
        if inset > 0 {
            paint_round_corners(
                rgb,
                width,
                height,
                round.x,
                round.y,
                round.w,
                round.h,
                round.edge_r,
                round.edge_b,
                inset,
                round.radius_f,
                round.stroke_f,
                round.fill,
                round.grad.as_ref(),
                color,
            );
        }
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(
            rgb,
            bg,
            width,
            height,
            round.x,
            round.y,
            round.x + round.w,
            round.y + round.h,
            |px, py| {
                if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                    255
                } else {
                    0
                }
            },
        );
    } else if inset == 0
        && fill_round_device(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            round.radius_f,
            round.fill,
            round.grad.as_ref(),
        )
    {
        // 无描边时用 GDI+ 圆角覆盖率铺渐变或纯色。
    } else {
        fill_round(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            round.edge_r,
            round.edge_b,
            round.radius,
            inset,
            round.fill,
            round.grad.as_ref(),
        );
    }
    if let Some(color) = round.stroke {
        stroke_round(
            rgb,
            width,
            height,
            round.x,
            round.y,
            round.w,
            round.h,
            inset,
            round.stroke_px,
            round.edge_r,
            round.edge_b,
            color,
        );
    }
    overlay_round_line(pkg, part, sp_pr, rgb, width, height, dpi, &round, false)?;
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        &effects,
        0.0,
        round.x,
        round.y,
        round.x + round.w,
        round.y + round.h,
        |px, py| {
            if inside_round(px, py, round.x, round.y, round.w, round.h, round.radius) {
                255
            } else {
                0
            }
        },
    );
    paint_tx(
        pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
    );
    Ok(())
}

fn paint_ellipse_turned(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    oval: &Oval,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let cx = oval.x + oval.w / 2.0;
    let cy = oval.y + oval.h / 2.0;
    let rx = oval.w / 2.0;
    let ry = oval.h / 2.0;
    let pad = oval.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad);
    let cover = |px: i32, py: i32| -> u8 {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cx,
            cy,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
        );
        cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255)
    };
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            dpi,
        )
        .with_ellipse_outline(oval.w, oval.h);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            oval.ang,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.flip_h,
            oval.flip_v,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb, width, height, dpi, effects, oval.ang, x0, y0, x1, y1, cover,
            );
            paint_tx(
                pkg,
                part,
                sp,
                oval.x.round() as i32,
                oval.y.round() as i32,
                oval.w.round() as i32,
                oval.h.round() as i32,
                rgb,
                width,
                height,
                dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_turned_blip(
            pkg,
            part,
            fill,
            rgb,
            width,
            height,
            dpi,
            oval.x,
            oval.y,
            oval.w,
            oval.h,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            x0,
            y0,
            x1,
            y1,
            |lx, ly| cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255),
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_turned_patt(
            rgb,
            width,
            height,
            dpi,
            patt,
            oval.x,
            oval.y,
            x0,
            y0,
            x1,
            y1,
            cx,
            cy,
            oval.ang,
            oval.flip_h,
            oval.flip_v,
            |lx, ly| cover_byte(ellipse_cover_at(lx, ly, cx, cy, rx, ry), 255),
        );
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, cover);
    } else {
        fill_ellipse_turned(rgb, width, height, oval);
    }
    overlay_ellipse_line(pkg, part, sp_pr, rgb, width, height, dpi, oval, true)?;
    paint_inner_shadow_if_any(
        rgb, width, height, dpi, effects, oval.ang, x0, y0, x1, y1, cover,
    );
    paint_tx(
        pkg,
        part,
        sp,
        oval.x.round() as i32,
        oval.y.round() as i32,
        oval.w.round() as i32,
        oval.h.round() as i32,
        rgb,
        width,
        height,
        dpi,
    );
    Ok(())
}

fn paint_round_turned(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    round: &Round,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<(), Error> {
    let cx = round.xf + round.wf / 2.0;
    let cy = round.yf + round.hf / 2.0;
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(round.xf, round.yf, round.wf, round.hf, round.ang, pad);
    let cover = |px: i32, py: i32| -> u8 {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cx,
            cy,
            round.ang,
            round.flip_h,
            round.flip_v,
        );
        if inside_round_at(
            lx,
            ly,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.radius_f,
        ) {
            255
        } else {
            0
        }
    };
    if !effects.is_empty() {
        let sampler = shape_fill_sampler(
            pkg,
            part,
            sp_pr,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.ang,
            round.flip_h,
            round.flip_v,
            dpi,
        )
        .with_round_outline(round.wf, round.hf, round.radius_f);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            round.ang,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.flip_h,
            round.flip_v,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        );
        if paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            cover,
            |px, py| sampler.color_at(px, py),
        )? {
            paint_inner_shadow_if_any(
                rgb, width, height, dpi, effects, round.ang, x0, y0, x1, y1, cover,
            );
            paint_tx(
                pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
            );
            return Ok(());
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_turned_blip(
            pkg,
            part,
            fill,
            rgb,
            width,
            height,
            dpi,
            round.xf,
            round.yf,
            round.wf,
            round.hf,
            round.ang,
            round.flip_h,
            round.flip_v,
            x0,
            y0,
            x1,
            y1,
            |lx, ly| {
                if inside_round_at(
                    lx,
                    ly,
                    round.xf,
                    round.yf,
                    round.wf,
                    round.hf,
                    round.radius_f,
                ) {
                    255
                } else {
                    0
                }
            },
        )?;
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        let patt = parse_patt_fill(pkg, part, fill)?;
        paint_turned_patt(
            rgb,
            width,
            height,
            dpi,
            patt,
            round.xf,
            round.yf,
            x0,
            y0,
            x1,
            y1,
            cx,
            cy,
            round.ang,
            round.flip_h,
            round.flip_v,
            |lx, ly| {
                if inside_round_at(
                    lx,
                    ly,
                    round.xf,
                    round.yf,
                    round.wf,
                    round.hf,
                    round.radius_f,
                ) {
                    255
                } else {
                    0
                }
            },
        );
    }
    if uses_bg_fill(sp) {
        paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, cover);
    } else {
        fill_round_turned(rgb, width, height, round);
    }
    overlay_round_line(pkg, part, sp_pr, rgb, width, height, dpi, round, true)?;
    paint_inner_shadow_if_any(
        rgb, width, height, dpi, effects, round.ang, x0, y0, x1, y1, cover,
    );
    paint_tx(
        pkg, part, sp, round.x, round.y, round.w, round.h, rgb, width, height, dpi,
    );
    Ok(())
}

fn paint_turned_patt(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    patt: super::pattern_fill::PatternFill,
    origin_x: f64,
    origin_y: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    cover_at: impl Fn(f64, f64) -> u8,
) {
    let dpi_f = dpi.get();
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let cov = cover_at(lx, ly);
            if cov == 0 {
                continue;
            }
            let dx = (lx - origin_x).floor() as i32;
            let dy = (ly - origin_y).floor() as i32;
            let (color, alpha) = patt.color_alpha_at(dx, dy, dpi_f);
            blend_pattern(rgb, width, height, px, py, color, alpha, cov);
        }
    }
}

fn paint_turned_blip(
    pkg: &Package,
    part: &str,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover_at: impl Fn(f64, f64) -> u8,
) -> Result<(), Error> {
    if box_w <= 0.0 || box_h <= 0.0 {
        return Ok(());
    }
    let Some(prepared) = prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)?
    else {
        return Ok(());
    };
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let cov = cover_at(lx, ly);
            if cov == 0 {
                continue;
            }
            let Some((color, alpha)) = sample_prepared_blip(&prepared, lx, ly) else {
                continue;
            };
            blend(
                rgb,
                width,
                height,
                px,
                py,
                color,
                cover_byte(1.0, alpha).min(cov),
            );
        }
    }
    Ok(())
}

struct Oval {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fill: RgbaFill,
    grad: Option<LinearGrad>,
    stroke: Option<[u8; 3]>,
    /// 描边宽度，单位是像素。12700 EMU 是 1.333。
    stroke_f: f64,
    /// `a:ln algn="in"` keeps the stroke inside the ellipse path.
    align_in: bool,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
}

struct Round {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: RgbaFill,
    grad: Option<LinearGrad>,
    radius: i32,
    /// 圆角半径，单位是像素，保留 EMU 的小数。
    radius_f: f64,
    stroke: Option<[u8; 3]>,
    stroke_px: i32,
    /// 描边宽度，单位是像素，不四舍五入。12700 EMU 是 1.333。
    stroke_f: f64,
    edge_r: i32,
    edge_b: i32,
    xf: f64,
    yf: f64,
    wf: f64,
    hf: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
}

fn oval_box(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<Oval>, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let (ex, ey, ecx, ecy) = map_box(xfrm, chain);
    let (w, h) = (emu_f(ecx, dpi), emu_f(ecy, dpi));
    if w <= 0.0 || h <= 0.0 || emu_px(ecx, dpi) <= 0 || emu_px(ecy, dpi) <= 0 {
        return Ok(None);
    }
    let (fill, grad) = shape_paint(pkg, part, sp_pr, Some(sp))?;
    Ok(Some(Oval {
        x: emu_f(ex, dpi),
        y: emu_f(ey, dpi),
        w,
        h,
        fill,
        grad,
        stroke: stroke_color(sp_pr)?,
        stroke_f: stroke_width_f(sp_pr, dpi),
        align_in: sp_pr
            .child_by_local("ln")
            .and_then(|ln| ln.attr("algn"))
            == Some("in"),
        ang: rot_radians(xfrm.attr("rot"))?,
        flip_h: crate::xml::attr_is_true(xfrm, "flipH"),
        flip_v: crate::xml::attr_is_true(xfrm, "flipV"),
    }))
}

fn round_box(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<Round>, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let (ex, ey, ecx, ecy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(ex, dpi),
        emu_px(ey, dpi),
        emu_px(ecx, dpi),
        emu_px(ecy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    let (fill, grad) = shape_paint(pkg, part, sp_pr, Some(sp))?;
    Ok(Some(Round {
        x,
        y,
        w,
        h,
        fill,
        grad,
        radius: round_radius(sp_pr, w, h),
        radius_f: round_radius_f(sp_pr, emu_f(ecx, dpi), emu_f(ecy, dpi)),
        stroke: stroke_color(sp_pr)?,
        stroke_px: stroke_px(sp_pr, dpi),
        stroke_f: stroke_width_f(sp_pr, dpi),
        edge_r: emu_px(ex.saturating_add(ecx), dpi),
        edge_b: emu_px(ey.saturating_add(ecy), dpi),
        xf: emu_f(ex, dpi),
        yf: emu_f(ey, dpi),
        wf: emu_f(ecx, dpi),
        hf: emu_f(ecy, dpi),
        ang: rot_radians(xfrm.attr("rot"))?,
        flip_h: crate::xml::attr_is_true(xfrm, "flipH"),
        flip_v: crate::xml::attr_is_true(xfrm, "flipV"),
    }))
}

fn rotated(sp_pr: &Element) -> bool {
    sp_pr
        .child_by_local("xfrm")
        .and_then(|xfrm| xfrm.attr("rot"))
        .is_some_and(|raw| raw.parse::<i64>().ok().unwrap_or(1) != 0)
}

#[derive(Clone, Copy)]
struct RgbaFill {
    color: [u8; 3],
    alpha: u8,
    on: bool,
}

fn empty_fill() -> RgbaFill {
    RgbaFill {
        color: [0, 0, 0],
        alpha: 0,
        on: false,
    }
}

/// 纯色、两色直线渐变，或两停点 `circle`/`rect`/`shape` 路径渐变。图片填充由调用方另画。解析不了的渐变让整页失败。
fn shape_paint(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    sp: Option<&Element>,
) -> Result<(RgbaFill, Option<LinearGrad>), Error> {
    if sp_pr.child_by_local("noFill").is_some() {
        return Ok((empty_fill(), None));
    }
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        let clr = only_child(fill).ok_or_else(unsupported)?;
        let (color, alpha) = color_rgba(pkg, part, clr).ok_or_else(unsupported)?;
        return Ok((
            RgbaFill {
                color,
                alpha,
                on: true,
            },
            None,
        ));
    }
    if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
        return Ok((
            RgbaFill {
                color: grad.start.color,
                alpha: grad.start.alpha,
                on: true,
            },
            Some(grad),
        ));
    }
    if sp_pr.child_by_local("gradFill").is_some() {
        // 无法解析时跳过填充，不再整页失败。页底仍走原来的铺白路径。
        return Ok((empty_fill(), None));
    }
    if let Some(color) = sp.and_then(|sp| style_plain_fill(pkg, part, sp)) {
        return Ok((
            RgbaFill {
                color,
                alpha: 255,
                on: true,
            },
            None,
        ));
    }
    // blipFill 由 paint_* 另画；这里不当成纯色，避免盖住图片。
    Ok((empty_fill(), None))
}

fn stroke_px(sp_pr: &Element, dpi: RenderDpi) -> i32 {
    stroke_width_f(sp_pr, dpi).round().max(0.0) as i32
}

fn stroke_width_f(sp_pr: &Element, dpi: RenderDpi) -> f64 {
    let raw = sp_pr
        .child_by_local("ln")
        .and_then(|ln| ln.attr("w"))
        .unwrap_or("9525");
    raw.parse::<i64>()
        .map(|emu| emu_f(emu, dpi))
        .unwrap_or(0.0)
        .max(0.0)
}

/// 直线描边色：显式 `a:ln/a:solidFill`，或 `p:style` 的 `lnRef` 主题色。宽度缺省按 1 像素。

#[derive(Clone)]
struct ConnectorStroke {
    color: [u8; 3],
    width: f64,
    grad: Option<LinearGrad>,
}

fn connector_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Result<ConnectorStroke, Error> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("pattFill").is_some() || ln.child_by_local("blipFill").is_some() {
            return Ok(ConnectorStroke {
                color: [0, 0, 0],
                width: stroke_width_f(sp_pr, dpi),
                grad: None,
            });
        }
        if ln.child_by_local("gradFill").is_some() {
            if let Some(grad) = line_linear_gradient(pkg, part, sp_pr) {
                return Ok(ConnectorStroke {
                    color: grad.start.color,
                    width: stroke_width_f(sp_pr, dpi),
                    grad: Some(grad),
                });
            }
        }
    }
    let (color, width) = line_stroke(pkg, part, sp, sp_pr, dpi)?;
    Ok(ConnectorStroke {
        color,
        width,
        grad: None,
    })
}

fn line_linear_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    let mut grad = shape_gradient_el(
        pkg,
        part,
        sp_pr.child_by_local("ln")?.child_by_local("gradFill")?,
    )?;
    if grad.path.is_some() {
        grad.path = None;
        grad.ang = 0;
    }
    Some(grad)
}

fn line_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Result<([u8; 3], f64), Error> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("noFill").is_some() {
            return Err(unsupported());
        }
        let fill = ln.child_by_local("solidFill").ok_or_else(unsupported)?;
        let color = solid_line_color(pkg, part, fill)?;
        return Ok((color, stroke_width_f(sp_pr, dpi)));
    }
    if let Some(stroke) = style_ln_ref_stroke(pkg, part, sp, dpi) {
        return Ok((stroke.color, stroke.width));
    }
    Err(unsupported())
}

fn solid_line_color(pkg: &Package, part: &str, fill: &Element) -> Result<[u8; 3], Error> {
    if let Some(clr) = fill.child_by_local("srgbClr") {
        let (color, alpha) = rgba_of(fill).ok_or_else(unsupported)?;
        if alpha != 255 {
            return Err(unsupported());
        }
        let _ = clr;
        return Ok(color);
    }
    if let Some(clr) = fill.child_by_local("schemeClr") {
        return scheme_rgb(pkg, part, clr).ok_or_else(unsupported);
    }
    Err(unsupported())
}

fn rgba_of_color(clr: &Element) -> Option<([u8; 3], u8)> {
    if clr.local_name() != "srgbClr" {
        return None;
    }
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        if child.attr("val").unwrap_or("") != "100000" {
            return None;
        }
    }
    Some((parse_rgb(clr.attr("val")?)?, 255))
}

fn stroke_color(sp_pr: &Element) -> Result<Option<[u8; 3]>, Error> {
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    let Some(fill) = sp_pr
        .child_by_local("ln")
        .and_then(|ln| ln.child_by_local("solidFill"))
    else {
        return Ok(None);
    };
    let Some((color, alpha)) = rgba_of(fill) else {
        return Ok(None);
    };
    if alpha != 255 {
        return Ok(None);
    }
    Ok(Some(color))
}

fn rgba_of(fill: &Element) -> Option<([u8; 3], u8)> {
    let clr = fill.child_by_local("srgbClr")?;
    let mut alpha = 255u8;
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        let val: u32 = child.attr("val")?.parse().ok()?;
        alpha = ((u64::from(val.min(100_000)) * 255 + 50_000) / 100_000) as u8;
    }
    Some((parse_rgb(clr.attr("val")?)?, alpha))
}

#[derive(Clone, Copy)]
struct GradStop {
    color: [u8; 3],
    alpha: u8,
}

#[derive(Clone, Copy)]
enum PathKind {
    Circle,
    Rect,
    Shape,
}

#[derive(Clone, Copy)]
struct PathGrad {
    kind: PathKind,
    l: i64,
    t: i64,
    r: i64,
    b: i64,
}

#[derive(Clone)]
struct LinearGrad {
    start: GradStop,
    end: GradStop,
    ang: i64,
    path: Option<PathGrad>,
    stops: Vec<(i64, GradStop)>,
}

impl LinearGrad {
    fn ends(start: GradStop, end: GradStop, ang: i64, path: Option<PathGrad>) -> Self {
        Self {
            start,
            end,
            ang,
            path,
            stops: vec![(0, start), (100_000, end)],
        }
    }
}

fn linear_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    linear_gradient_el(pkg, part, sp_pr.child_by_local("gradFill")?)
}

fn linear_gradient_el(pkg: &Package, part: &str, grad: &Element) -> Option<LinearGrad> {
    let raw: Vec<&Element> = grad
        .child_by_local("gsLst")?
        .element_children()
        .filter(|el| el.local_name() == "gs")
        .collect();
    if raw.len() < 2 {
        return None;
    }
    let mut parsed: Vec<(i64, GradStop)> = Vec::with_capacity(raw.len());
    for el in raw {
        let pos = el.attr("pos").unwrap_or("0").parse::<i64>().ok()?;
        let (color, alpha) = gs_rgba(pkg, part, el)?;
        parsed.push((pos, GradStop { color, alpha }));
    }
    parsed.sort_by_key(|item| item.0);
    let start = parsed[0].1;
    let end = parsed[parsed.len() - 1].1;
    let built = LinearGrad {
        start,
        end,
        ang: 0,
        path: None,
        stops: parsed,
    };
    if let Some(lin) = grad.child_by_local("lin") {
        if grad.child_by_local("path").is_some() {
            return None;
        }
        let ang: i64 = lin.attr("ang").unwrap_or("0").parse().ok()?;
        return Some(LinearGrad { ang, ..built });
    }
    let path = grad.child_by_local("path")?;
    let kind = match path.attr("path")? {
        "circle" => PathKind::Circle,
        "rect" => PathKind::Rect,
        "shape" => PathKind::Shape,
        _ => return None,
    };
    let fill_to = path.child_by_local("fillToRect")?;
    let coord = |name: &str| match fill_to.attr(name) {
        None => Some(0),
        Some(raw) => raw.parse().ok(),
    };
    Some(LinearGrad {
        path: Some(PathGrad {
            kind,
            l: coord("l")?,
            t: coord("t")?,
            r: coord("r")?,
            b: coord("b")?,
        }),
        ..built
    })
}

/// 形状上的渐变：缺 fillToRect、缺 lin/path、或同时写了 lin 与 path 时尽量画出来，不再因此整页失败。
/// 页底仍走 linear_gradient，未覆盖的路径渐变继续铺白。
fn shape_gradient(pkg: &Package, part: &str, sp_pr: &Element) -> Option<LinearGrad> {
    shape_gradient_el(pkg, part, sp_pr.child_by_local("gradFill")?)
}

fn shape_gradient_el(pkg: &Package, part: &str, grad: &Element) -> Option<LinearGrad> {
    let raw: Vec<&Element> = grad
        .child_by_local("gsLst")?
        .element_children()
        .filter(|el| el.local_name() == "gs")
        .collect();
    let mut parsed: Vec<(i64, GradStop)> = Vec::new();
    for el in raw {
        let Some(pos) = el.attr("pos").unwrap_or("0").parse::<i64>().ok() else {
            continue;
        };
        let Some((color, alpha)) = gs_rgba(pkg, part, el) else {
            continue;
        };
        parsed.push((pos, GradStop { color, alpha }));
    }
    if parsed.is_empty() {
        return None;
    }
    parsed.sort_by_key(|item| item.0);
    if parsed.len() == 1 {
        let stop = parsed[0].1;
        parsed = vec![(0, stop), (100_000, stop)];
    }
    let start = parsed[0].1;
    let end = parsed[parsed.len() - 1].1;
    let built = LinearGrad {
        start,
        end,
        ang: 0,
        path: None,
        stops: parsed,
    };
    let lin = grad.child_by_local("lin");
    let path_el = grad.child_by_local("path");
    if let Some(path_el) = path_el {
        if let Some(path) = parse_shape_path_grad(path_el) {
            return Some(LinearGrad {
                path: Some(path),
                ..built
            });
        }
        if lin.is_none() {
            return Some(built);
        }
    }
    if let Some(lin) = lin {
        let ang: i64 = lin.attr("ang").unwrap_or("0").parse().unwrap_or(0);
        return Some(LinearGrad { ang, ..built });
    }
    Some(built)
}

fn parse_shape_path_grad(path: &Element) -> Option<PathGrad> {
    let kind = match path.attr("path")? {
        "circle" => PathKind::Circle,
        "rect" => PathKind::Rect,
        "shape" => PathKind::Shape,
        _ => return None,
    };
    let Some(fill_to) = path.child_by_local("fillToRect") else {
        // Office 省略 fillToRect 时按中心焦点画，不是全 0。
        return Some(PathGrad {
            kind,
            l: 50_000,
            t: 50_000,
            r: 50_000,
            b: 50_000,
        });
    };
    let coord = |name: &str| match fill_to.attr(name) {
        None => Some(0),
        Some(raw) => raw.parse().ok().or(Some(0)),
    };
    Some(PathGrad {
        kind,
        l: coord("l")?,
        t: coord("t")?,
        r: coord("r")?,
        b: coord("b")?,
    })
}

fn gs_rgba(pkg: &Package, part: &str, gs: &Element) -> Option<([u8; 3], u8)> {
    for child in gs.element_children() {
        if let Some(rgba) = color_rgba(pkg, part, child) {
            return Some(rgba);
        }
    }
    None
}

fn color_rgba(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    let mut rgb = match clr.local_name() {
        "srgbClr" => parse_rgb(clr.attr("val")?)?,
        "schemeClr" => scheme_rgb_val(pkg, part, clr.attr("val")?)?,
        "prstClr" => super::outer_shadow::preset_rgb(clr.attr("val")?)?,
        "sysClr" => parse_rgb(clr.attr("lastClr")?)?,
        "scrgbClr" => scrgb_rgb(clr)?,
        "hslClr" => hsl_clr_rgb(clr)?,
        _ => return None,
    };
    let mut alpha = 255u8;
    apply_color_transforms(&mut rgb, &mut alpha, clr)?;
    Some((rgb, alpha))
}

fn scrgb_rgb(clr: &Element) -> Option<[u8; 3]> {
    let ch = |name: &str| -> Option<u8> {
        let v: i64 = clr.attr(name)?.parse().ok()?;
        let v = v.clamp(0, 100_000);
        Some(((v * 255 + 50_000) / 100_000) as u8)
    };
    Some([ch("r")?, ch("g")?, ch("b")?])
}

fn hsl_clr_rgb(clr: &Element) -> Option<[u8; 3]> {
    let hue: i64 = clr.attr("hue").unwrap_or("0").parse().ok()?;
    let sat: i64 = clr.attr("sat").unwrap_or("0").parse().ok()?;
    let lum: i64 = clr.attr("lum").unwrap_or("0").parse().ok()?;
    let h = (hue as f64 / 21_600_000.0).rem_euclid(1.0);
    let s = (sat as f64 / 100_000.0).clamp(0.0, 1.0);
    let l = (lum as f64 / 100_000.0).clamp(0.0, 1.0);
    Some(dml_hsl_rgb(h, s, l))
}

fn percent_val(el: &Element) -> Option<i64> {
    el.attr("val")?.parse().ok()
}

fn apply_color_transforms(rgb: &mut [u8; 3], alpha: &mut u8, clr: &Element) -> Option<()> {
    for child in clr.element_children() {
        match child.local_name() {
            "alpha" => {
                let val = percent_val(child)?.clamp(0, 100_000);
                *alpha = ((val * 255 + 50_000) / 100_000) as u8;
            }
            "alphaMod" => {
                let val = percent_val(child)?.max(0);
                let next = i64::from(*alpha) * val / 100_000;
                *alpha = next.clamp(0, 255) as u8;
            }
            "alphaOff" => {
                let val = percent_val(child)?;
                let next = i64::from(*alpha)
                    + (val * 255 + if val >= 0 { 50_000 } else { -50_000 }) / 100_000;
                *alpha = next.clamp(0, 255) as u8;
            }
            "lumMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_lum_mod(*rgb, f);
            }
            "lumOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_lum_off(*rgb, f);
            }
            "satMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_sat_mod(*rgb, f);
            }
            "satOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_sat_off(*rgb, f);
            }
            "hueMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                *rgb = dml_hue_mod(*rgb, f);
            }
            "hueOff" => {
                let val = percent_val(child)?;
                *rgb = dml_hue_off(*rgb, val);
            }
            "tint" => {
                let f = (percent_val(child)? as f64 / 100_000.0).clamp(0.0, 1.0);
                *rgb = dml_tint(*rgb, f);
            }
            "shade" => {
                let f = (percent_val(child)? as f64 / 100_000.0).clamp(0.0, 1.0);
                *rgb = dml_shade(*rgb, f);
            }
            "lum" => {
                let f = (percent_val(child)?.clamp(0, 100_000) as f64) / 100_000.0;
                let (h, s, _) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, s, f);
            }
            "sat" => {
                let f = (percent_val(child)?.clamp(0, 100_000) as f64) / 100_000.0;
                let (h, _, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, f, l);
            }
            "hue" => {
                let val = percent_val(child)?;
                let h = (val as f64 / 21_600_000.0).rem_euclid(1.0);
                let (_, s, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb(h, s, l);
            }
            "redMod" | "greenMod" | "blueMod" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                let i = match child.local_name() {
                    "redMod" => 0,
                    "greenMod" => 1,
                    _ => 2,
                };
                let v = (f64::from(rgb[i]) * f).round().clamp(0.0, 255.0) as u8;
                rgb[i] = v;
            }
            "redOff" | "greenOff" | "blueOff" => {
                let f = percent_val(child)? as f64 / 100_000.0;
                let i = match child.local_name() {
                    "redOff" => 0,
                    "greenOff" => 1,
                    _ => 2,
                };
                let v = (f64::from(rgb[i]) + 255.0 * f).round().clamp(0.0, 255.0) as u8;
                rgb[i] = v;
            }
            "gray" => {
                let (_, _, l) = dml_rgb_hsl(*rgb);
                let y = (l * 255.0).round().clamp(0.0, 255.0) as u8;
                *rgb = [y, y, y];
            }
            "comp" => {
                let (h, s, l) = dml_rgb_hsl(*rgb);
                *rgb = dml_hsl_rgb((h + 0.5).rem_euclid(1.0), s, l);
            }
            "inv" => {
                *rgb = [255 - rgb[0], 255 - rgb[1], 255 - rgb[2]];
            }
            // 其余少见变换先忽略，不把整页卡死。
            _ => {}
        }
    }
    Some(())
}

fn dml_lum_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l * factor).clamp(0.0, 1.0))
}

fn dml_lum_off(rgb: [u8; 3], offset: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l + offset).clamp(0.0, 1.0))
}

fn dml_sat_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, (s * factor).clamp(0.0, 1.0), l)
}

fn dml_sat_off(rgb: [u8; 3], offset: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, (s + offset).clamp(0.0, 1.0), l)
}

fn dml_hue_mod(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb((h * factor).rem_euclid(1.0), s, l)
}

fn dml_hue_off(rgb: [u8; 3], offset: i64) -> [u8; 3] {
    // DrawingML hueOff 用 ST_Angle：60_000 = 1 度。
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb((h + offset as f64 / 21_600_000.0).rem_euclid(1.0), s, l)
}

fn dml_tint(rgb: [u8; 3], t: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l * (1.0 - t) + t).clamp(0.0, 1.0))
}

fn dml_shade(rgb: [u8; 3], t: f64) -> [u8; 3] {
    let (h, s, l) = dml_rgb_hsl(rgb);
    dml_hsl_rgb(h, s, (l * t).clamp(0.0, 1.0))
}

fn dml_rgb_hsl(rgb: [u8; 3]) -> (f64, f64, f64) {
    let r = f64::from(rgb[0]) / 255.0;
    let g = f64::from(rgb[1]) / 255.0;
    let b = f64::from(rgb[2]) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-8 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-8 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-8 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn dml_hsl_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    if s <= 1e-8 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        dml_hue_channel(p, q, h + 1.0 / 3.0),
        dml_hue_channel(p, q, h),
        dml_hue_channel(p, q, h - 1.0 / 3.0),
    ]
}

fn dml_hue_channel(p: f64, q: f64, mut t: f64) -> u8 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    let v = if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

fn round_adj(sp_pr: &Element) -> i64 {
    sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.child_by_local("avLst"))
        .and_then(|list| {
            list.element_children()
                .find(|el| el.attr("name") == Some("adj"))
        })
        .and_then(|gd| gd.attr("fmla"))
        .and_then(|fmla| fmla.strip_prefix("val "))
        .and_then(|raw| raw.parse::<i64>().ok())
        .unwrap_or(16_667)
}

fn round_radius(sp_pr: &Element, w: i32, h: i32) -> i32 {
    let adj = round_adj(sp_pr);
    let ss = i64::from(w.min(h).max(0));
    ((ss * adj) / 100_000).clamp(0, ss / 2) as i32
}

fn round_radius_f(sp_pr: &Element, w: f64, h: f64) -> f64 {
    let ss = w.min(h).max(0.0);
    (ss * round_adj(sp_pr) as f64 / 100_000.0).clamp(0.0, ss / 2.0)
}

/// 直边实色从这里开始。半径加上线宽后再四舍五入，拐角的过渡留在这一段外面。
fn stroke_inset(radius_f: f64, stroke_f: f64) -> i32 {
    if radius_f <= 0.0 || stroke_f <= 0.0 {
        return 0;
    }
    (radius_f + stroke_f).round() as i32
}

fn paint_frame(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(xfrm) = frame.child_by_local("xfrm") else {
        return Err(unsupported());
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (x, y, w, h) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Err(unsupported());
    }
    let Some(data) = frame
        .child_by_local("graphic")
        .and_then(|graphic| graphic.child_by_local("graphicData"))
    else {
        return Err(unsupported());
    };
    let uri = data.attr("uri").or_else(|| data.attr_local("uri"));
    if uri.is_some_and(|u| u.trim_end_matches('/') == crate::chart::CHARTEX_NS) {
        if let Some(chart) = data.child_by_local("chart") {
            paint_chartex(pkg, slide_part, chart, rgb, width, height, x, y, w, h, dpi);
        }
        return Ok(());
    }
    if let Some(chart) = data.child_by_local("chart") {
        return paint_chart(pkg, slide_part, chart, rgb, width, height, x, y, w, h, dpi);
    }
    if let Some(tbl) = data.child_by_local("tbl") {
        paint_table(pkg, slide_part, tbl, rgb, width, height, x, y, dpi)?;
        return Ok(());
    }
    let uri = data.attr("uri").or_else(|| data.attr_local("uri"));
    if uri.is_some_and(super::ole::is_ole_uri) {
        if let Some(pic) = super::ole::preview_pic(frame) {
            return blit_pic(pkg, slide_part, pic, chain, rgb, width, height, dpi);
        }
        return Err(unsupported());
    }
    if uri.is_some_and(crate::smartart::is_diagram_uri) {
        paint_smartart(pkg, slide_part, frame, rgb, width, height, dpi, x, y, w, h);
        return Ok(());
    }
    Err(unsupported())
}

fn paint_smartart(
    pkg: &Package,
    slide_part: &str,
    frame: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let ids = crate::smartart::rel_ids(frame);
    let Some(dm) = ids.dm.filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(data_part) = crate::opc::resolve_id(pkg, slide_part, &dm) else {
        return;
    };
    if paint_smartart_cache(
        pkg, slide_part, &data_part, rgb, width, height, dpi, x, y, w, h,
    ) {
        return;
    }
    let Ok(bytes) = pkg.get(&data_part) else {
        return;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return;
    };
    let nodes = smartart_nodes(&doc.root);
    if nodes.is_empty() || w <= 0 || h <= 0 {
        return;
    };
    let fill = theme_accent1(pkg).unwrap_or([0x4F, 0x81, 0xBD]);
    let stroke = theme_scheme(pkg, "lt1").unwrap_or([255, 255, 255]);
    let fonts = minor_fonts(pkg);
    let layout = ids
        .lo
        .as_deref()
        .and_then(|lo| crate::smartart::unique_id_of(pkg, slide_part, lo))
        .as_deref()
        .and_then(crate::smartart::family_of)
        .unwrap_or(crate::smartart::LayoutKind::List);
    let boxes = match layout {
        crate::smartart::LayoutKind::Org => smartart_org_boxes(&nodes, x, y, w, h),
        crate::smartart::LayoutKind::Cycle => smartart_cycle_boxes(nodes.len(), x, y, w, h),
        crate::smartart::LayoutKind::List => smartart_snake_boxes(nodes.len(), x, y, w, h),
    };
    if matches!(layout, crate::smartart::LayoutKind::Org) {
        paint_smartart_org_links(rgb, width, height, &nodes, &boxes, fill);
    }
    if matches!(layout, crate::smartart::LayoutKind::Cycle) {
        paint_smartart_cycle_arrows(rgb, width, height, &boxes, fill);
    }
    let ellipse = matches!(layout, crate::smartart::LayoutKind::Cycle);
    for (node, (bx, by, bw, bh)) in nodes.iter().zip(boxes) {
        paint_smartart_node(
            rgb, width, height, dpi, bx, by, bw, bh, fill, stroke, 3, ellipse, &node.text, &fonts,
        );
    }
}

fn theme_scheme(pkg: &Package, name: &str) -> Option<[u8; 3]> {
    let bytes = pkg.get("/ppt/theme/theme1.xml").ok()?;
    let doc = crate::xml::parse(bytes).ok()?;
    theme_color(&doc.root, name)
}

fn paint_smartart_cache(
    pkg: &Package,
    slide_part: &str,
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
    let Ok(caches) = crate::smartart::collect_drawing_caches(pkg, slide_part, data_part) else {
        return false;
    };
    let mut painted = false;
    for part in caches {
        let Ok(bytes) = pkg.get(&part) else {
            continue;
        };
        let Ok(doc) = crate::xml::parse(bytes) else {
            continue;
        };
        if paint_smartart_sp_tree(
            pkg, &doc.root, rgb, width, height, dpi, frame_x, frame_y, frame_w, frame_h,
        ) {
            painted = true;
        }
    }
    painted
}

fn paint_smartart_sp_tree(
    pkg: &Package,
    root: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
) -> bool {
    let Some(tree) = find_local_named(root, "spTree") else {
        return false;
    };
    let group = tree
        .child_by_local("grpSpPr")
        .and_then(|el| el.child_by_local("xfrm"));
    let (ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy) =
        group.map(xfrm_child_space).unwrap_or((0, 0, 0, 0));
    let fonts = minor_fonts(pkg);
    let mut painted = false;
    for el in tree.element_children() {
        let name = el.local_name();
        if name != "sp" && name != "cxnSp" {
            continue;
        }
        let Some(sp_pr) = el.child_by_local("spPr") else {
            continue;
        };
        let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
            continue;
        };
        let (bx, by, bw, bh) = map_dsp_box(
            xfrm, ch_off_x, ch_off_y, ch_ext_cx, ch_ext_cy, frame_x, frame_y, frame_w, frame_h, dpi,
        );
        if bw <= 0 || bh <= 0 {
            continue;
        }
        if name == "cxnSp" {
            let color = sp_pr
                .child_by_local("ln")
                .and_then(|ln| solid_or_scheme(pkg, ln))
                .unwrap_or([0x59, 0x59, 0x59]);
            paint_smartart_line(
                rgb,
                width,
                height,
                bx + bw / 2,
                by,
                bx + bw / 2,
                by + bh,
                color,
            );
            painted = true;
            continue;
        }
        let fill = sp_pr
            .child_by_local("solidFill")
            .and_then(|el| solid_or_scheme(pkg, el))
            .or_else(|| theme_accent1(pkg))
            .unwrap_or([0x4F, 0x81, 0xBD]);
        let (stroke, stroke_px) = match sp_pr.child_by_local("ln") {
            Some(ln) => {
                let color = solid_or_scheme(pkg, ln).unwrap_or([255, 255, 255]);
                let w = ln
                    .attr("w")
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|emu| emu_px(emu, dpi).max(1))
                    .unwrap_or(3);
                (color, w)
            }
            None => ([255, 255, 255], 0),
        };
        let prst = sp_pr
            .child_by_local("prstGeom")
            .and_then(|el| el.attr("prst"))
            .unwrap_or("roundRect");
        let ellipse = prst == "ellipse" || prst == "oval";
        let square = prst == "rect";
        let text = dsp_shape_text(el);
        paint_smartart_node_ex(
            rgb, width, height, dpi, bx, by, bw, bh, fill, stroke, stroke_px, ellipse, square,
            &text, &fonts,
        );
        painted = true;
    }
    painted
}

fn find_local_named<'a>(root: &'a Element, local: &str) -> Option<&'a Element> {
    if root.local_name() == local {
        return Some(root);
    }
    ink_descendants(root)
        .into_iter()
        .find(|el| el.local_name() == local)
}

fn xfrm_child_space(xfrm: &Element) -> (i64, i64, i64, i64) {
    let ch_off = xfrm.child_by_local("chOff");
    let ch_ext = xfrm.child_by_local("chExt");
    (
        attr_i64(ch_off, "x").unwrap_or(0),
        attr_i64(ch_off, "y").unwrap_or(0),
        attr_i64(ch_ext, "cx").unwrap_or(0),
        attr_i64(ch_ext, "cy").unwrap_or(0),
    )
}

fn attr_i64(el: Option<&Element>, name: &str) -> Option<i64> {
    el.and_then(|e| e.attr(name))?.parse().ok()
}

fn map_dsp_box(
    xfrm: &Element,
    ch_off_x: i64,
    ch_off_y: i64,
    ch_ext_cx: i64,
    ch_ext_cy: i64,
    frame_x: i32,
    frame_y: i32,
    frame_w: i32,
    frame_h: i32,
    dpi: RenderDpi,
) -> (i32, i32, i32, i32) {
    let off = xfrm.child_by_local("off");
    let ext = xfrm.child_by_local("ext");
    let ox = attr_i64(off, "x").unwrap_or(0);
    let oy = attr_i64(off, "y").unwrap_or(0);
    let cx = attr_i64(ext, "cx").unwrap_or(0);
    let cy = attr_i64(ext, "cy").unwrap_or(0);
    if ch_ext_cx > 0 && ch_ext_cy > 0 {
        let x = frame_x
            + ((ox - ch_off_x) as f64 * f64::from(frame_w) / ch_ext_cx as f64).round() as i32;
        let y = frame_y
            + ((oy - ch_off_y) as f64 * f64::from(frame_h) / ch_ext_cy as f64).round() as i32;
        let w = (cx as f64 * f64::from(frame_w) / ch_ext_cx as f64).round() as i32;
        let h = (cy as f64 * f64::from(frame_h) / ch_ext_cy as f64).round() as i32;
        (x, y, w.max(1), h.max(1))
    } else {
        (
            frame_x + emu_px(ox, dpi),
            frame_y + emu_px(oy, dpi),
            emu_px(cx, dpi).max(1),
            emu_px(cy, dpi).max(1),
        )
    }
}

fn solid_or_scheme(pkg: &Package, el: &Element) -> Option<[u8; 3]> {
    if let Some(color) = opaque_rgb(el) {
        return Some(color);
    }
    let solid = if el.local_name() == "solidFill" {
        Some(el)
    } else {
        el.child_by_local("solidFill")
    };
    let fill = solid.or(Some(el))?;
    if let Some(color) = opaque_rgb(fill) {
        return Some(color);
    }
    let scheme = fill
        .child_by_local("schemeClr")
        .and_then(|c| c.attr("val"))?;
    theme_scheme(pkg, scheme)
}

fn dsp_shape_text(sp: &Element) -> String {
    let Some(tx) = sp.child_by_local("txBody") else {
        return String::new();
    };
    let mut text = String::new();
    for el in ink_descendants(tx) {
        if el.local_name() == "t" {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&el.text_content());
        }
    }
    text
}

fn paint_smartart_node(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
    ellipse: bool,
    text: &str,
    fonts: &MinorFonts,
) {
    paint_smartart_node_ex(
        rgb, width, height, dpi, bx, by, bw, bh, fill, stroke, stroke_px, ellipse, false, text,
        fonts,
    );
}

fn paint_smartart_node_ex(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
    ellipse: bool,
    square: bool,
    text: &str,
    fonts: &MinorFonts,
) {
    if bw <= 0 || bh <= 0 {
        return;
    }
    if ellipse {
        fill_smartart_ellipse(rgb, width, height, bx, by, bw, bh, fill, stroke, stroke_px);
    } else {
        let radius = if square {
            0
        } else {
            ((bw.min(bh) as f64) * 16667.0 / 100_000.0).round() as i32
        };
        fill_round(
            rgb,
            width,
            height,
            bx,
            by,
            bw,
            bh,
            bx + bw,
            by + bh,
            radius.max(0),
            0,
            RgbaFill {
                color: fill,
                alpha: 255,
                on: true,
            },
            None,
        );
        if stroke_px > 0 {
            stroke_smartart_round(
                rgb,
                width,
                height,
                bx,
                by,
                bw,
                bh,
                radius.max(0),
                stroke_px,
                stroke,
            );
        }
    }
    if text.is_empty() {
        return;
    }
    // Official body text occupies about 40% of the node height, not the full inner box.
    let pad = ((bh.min(bw) as f64) * 0.28).round() as i32;
    let pad = pad.max(stroke_px.max(2) + 2);
    let inner_w = (bw - pad * 2).max(1);
    let inner_h = (bh - pad * 2).max(1);
    let mut pt = 65.0_f64;
    let mut line = smartart_text_line(text, pt, dpi, fonts);
    while pt > 8.0 {
        if piece_width(&line, text) <= f64::from(inner_w) && line_em(&line) <= f64::from(inner_h) {
            break;
        }
        pt -= 1.0;
        line = smartart_text_line(text, pt, dpi, fonts);
    }
    paint_text_block(
        &[line],
        bx + pad,
        by + pad,
        bx + bw - pad,
        by + bh - pad,
        "ctr",
        false,
        rgb,
        width,
        height,
    );
}

fn smartart_text_line(text: &str, pt: f64, dpi: RenderDpi, fonts: &MinorFonts) -> TextLine {
    TextLine {
        text: text.to_string(),
        px: dpi.pt_to_px_font(pt) as f32,
        bold: false,
        italic: false,
        color: [255, 255, 255],
        latin: fonts.latin.clone(),
        ea: fonts.ea.clone(),
        cs: String::new(),
        sym: String::new(),
        lang: "zh-CN".to_string(),
        align: "ctr".to_string(),
        space_before: 0.0,
        space_after: 0.0,
        margin_left: 0.0,
        first_indent: 0.0,
        hang_bullet: String::new(),
        alpha: 255,
        spc_px: 0.0,
        small_cap_px: 0.0,
        small_cap: Vec::new(),
        baseline_dy: 0.0,
    }
}

fn stroke_smartart_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    stroke_px: i32,
    color: [u8; 3],
) {
    let inset = stroke_px.max(1);
    if w <= inset * 2 || h <= inset * 2 {
        return;
    }
    let inner_r = (radius - inset).max(0);
    for py in y..y + h {
        for px in x..x + w {
            if !inside_round(px, py, x, y, w, h, radius) {
                continue;
            }
            if inside_round(
                px,
                py,
                x + inset,
                y + inset,
                w - inset * 2,
                h - inset * 2,
                inner_r,
            ) {
                continue;
            }
            blend(rgb, width, height, px, py, color, 255);
        }
    }
}

fn fill_smartart_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: [u8; 3],
    stroke: [u8; 3],
    stroke_px: i32,
) {
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let rx = f64::from(w) * 0.5;
    let ry = f64::from(h) * 0.5;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let inner_rx = (rx - f64::from(stroke_px.max(0))).max(0.0);
    let inner_ry = (ry - f64::from(stroke_px.max(0))).max(0.0);
    for py in y..y + h {
        for px in x..x + w {
            let dx = (f64::from(px) + 0.5 - cx) / rx;
            let dy = (f64::from(py) + 0.5 - cy) / ry;
            if dx * dx + dy * dy > 1.0 {
                continue;
            }
            let color = if stroke_px > 0 && inner_rx > 0.0 && inner_ry > 0.0 {
                let ix = (f64::from(px) + 0.5 - cx) / inner_rx;
                let iy = (f64::from(py) + 0.5 - cy) / inner_ry;
                if ix * ix + iy * iy > 1.0 {
                    stroke
                } else {
                    fill
                }
            } else {
                fill
            };
            blend(rgb, width, height, px, py, color, 255);
        }
    }
}

fn paint_smartart_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
) {
    if x0 == x1 {
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in ya..=yb {
            for dx in -1..=1 {
                blend(rgb, width, height, x0 + dx, y, color, 255);
            }
        }
        return;
    }
    if y0 == y1 {
        let (xa, xb) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in xa..=xb {
            for dy in -1..=1 {
                blend(rgb, width, height, x, y0 + dy, color, 255);
            }
        }
    }
}

struct SmartArtNode {
    model_id: String,
    parent: Option<String>,
    text: String,
    asst: bool,
}

fn smartart_nodes(root: &Element) -> Vec<SmartArtNode> {
    let mut out = Vec::new();
    for pt in ink_descendants(root) {
        if pt.local_name() != "pt" {
            continue;
        }
        let typ = pt.attr("type").unwrap_or("");
        if typ == "doc" || typ == "pres" || typ == "parTrans" || typ == "sibTrans" {
            continue;
        }
        let Some(model_id) = pt.attr("modelId") else {
            continue;
        };
        let mut text = String::new();
        for el in ink_descendants(pt) {
            if el.local_name() == "t" {
                text.push_str(&el.text_content());
            }
        }
        out.push(SmartArtNode {
            model_id: model_id.to_string(),
            parent: None,
            text,
            asst: typ == "asst",
        });
    }
    let mut parent_of = std::collections::HashMap::<String, String>::new();
    for cxn in ink_descendants(root) {
        if cxn.local_name() != "cxn" {
            continue;
        }
        let Some(src) = cxn.attr("srcId") else {
            continue;
        };
        let Some(dest) = cxn.attr("destId") else {
            continue;
        };
        if out.iter().any(|n| n.model_id == src) {
            parent_of.insert(dest.to_string(), src.to_string());
        }
    }
    for node in &mut out {
        node.parent = parent_of.get(&node.model_id).cloned();
    }
    out
}

fn smartart_snake_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let cols = (n as f64).sqrt().ceil() as usize;
    let cols = cols.max(1);
    let rows = n.div_ceil(cols);
    let pad_y = ((h as f64) * 25.0 / 300.0).round() as i32;
    let gap = ((w.min(h) as f64) * 17.0 / 300.0).round() as i32;
    let inner_h = (h - pad_y * 2).max(1);
    let box_h = (((inner_h - gap * (rows as i32 - 1).max(0)) as f64) / rows as f64).round() as i32;
    let box_w = (((w - gap * (cols as i32 - 1).max(0)) as f64) / cols as f64).round() as i32;
    let box_h = box_h.max(1);
    let box_w = box_w.max(1);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = i / cols;
        let c = i % cols;
        let row_count = if r + 1 == rows { n - r * cols } else { cols };
        let row_w = row_count as i32 * box_w + (row_count as i32 - 1) * gap;
        let ox = if row_count < cols {
            x + (w - row_w) / 2
        } else {
            x
        };
        out.push((
            ox + c as i32 * (box_w + gap),
            y + pad_y + r as i32 * (box_h + gap),
            box_w,
            box_h,
        ));
    }
    out
}

fn smartart_has_child(nodes: &[SmartArtNode], i: usize) -> bool {
    nodes
        .iter()
        .any(|c| c.parent.as_deref() == Some(nodes[i].model_id.as_str()))
}

fn smartart_asst_leaf(nodes: &[SmartArtNode], i: usize) -> bool {
    nodes[i].asst && !smartart_has_child(nodes, i)
}

fn smartart_org_boxes(
    nodes: &[SmartArtNode],
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Vec<(i32, i32, i32, i32)> {
    let n = nodes.len();
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let id_at: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.model_id.as_str(), i))
        .collect();
    let mut depth = vec![0usize; n];
    for i in 0..n {
        if smartart_asst_leaf(nodes, i) {
            continue;
        }
        let mut d = 0;
        let mut cur = nodes[i].parent.as_deref();
        let mut guard = 0;
        while let Some(p) = cur {
            if let Some(&pi) = id_at.get(p) {
                if !smartart_asst_leaf(nodes, pi) {
                    d += 1;
                }
                cur = nodes[pi].parent.as_deref();
            } else {
                break;
            }
            guard += 1;
            if guard > n {
                break;
            }
        }
        depth[i] = d;
    }
    let regular: Vec<usize> = (0..n).filter(|&i| !smartart_asst_leaf(nodes, i)).collect();
    let max_depth = regular.iter().map(|&i| depth[i]).max().unwrap_or(0);
    let mut band_after = vec![false; max_depth + 1];
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pd = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .map(|pi| depth[pi])
            .unwrap_or(0);
        if pd < band_after.len() {
            band_after[pd] = true;
        }
    }
    let mut row_of_depth = vec![0usize; max_depth + 1];
    let mut row = 0usize;
    for d in 0..=max_depth {
        row_of_depth[d] = row;
        row += 1;
        if band_after[d] {
            row += 1;
        }
    }
    let rows = row.max(1);
    let mut row_counts = vec![0i32; rows];
    for &i in &regular {
        row_counts[row_of_depth[depth[i]]] += 1;
    }
    let max_cols = row_counts.iter().copied().max().unwrap_or(1).max(1);
    let pad_y = ((h as f64) * 25.0 / 300.0).round() as i32;
    let gap = ((w.min(h) as f64) * 17.0 / 300.0).round() as i32;
    let inner_h = (h - pad_y * 2).max(1);
    let box_h = (((inner_h - gap * (rows as i32 - 1).max(0)) as f64) / rows as f64).round() as i32;
    let box_w = (((w - gap * (max_cols - 1).max(0)) as f64) / max_cols as f64).round() as i32;
    let box_h = box_h.max(1);
    let box_w = box_w.max(1);
    let mut row_index = vec![0i32; rows];
    let mut out = vec![(0, 0, 0, 0); n];
    for &i in &regular {
        let r = row_of_depth[depth[i]];
        let c = row_index[r];
        row_index[r] += 1;
        let row_count = row_counts[r];
        let row_w = row_count * box_w + (row_count - 1) * gap;
        let ox = x + (w - row_w) / 2;
        out[i] = (
            ox + c * (box_w + gap),
            y + pad_y + r as i32 * (box_h + gap),
            box_w,
            box_h,
        );
    }
    let mut asst_counts: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    let mut asst_index: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pi = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .unwrap_or(0);
        *asst_counts.entry(pi).or_insert(0) += 1;
    }
    for i in 0..n {
        if !smartart_asst_leaf(nodes, i) {
            continue;
        }
        let pi = nodes[i]
            .parent
            .as_deref()
            .and_then(|p| id_at.get(p).copied())
            .unwrap_or(0);
        let k = *asst_counts.get(&pi).unwrap_or(&1);
        let j = asst_index.entry(pi).or_insert(0);
        let idx = *j;
        *j += 1;
        let (px, _py, pw, _ph) = out[pi];
        let parent_cx = px + pw / 2;
        let pd = depth.get(pi).copied().unwrap_or(0);
        let band_row = row_of_depth.get(pd).copied().unwrap_or(0) + 1;
        let band_y = y + pad_y + band_row as i32 * (box_h + gap);
        let total_w = k * box_w + (k - 1) * gap;
        let mut start_x = parent_cx - gap - total_w;
        if start_x < x {
            start_x = x;
        }
        out[i] = (start_x + idx * (box_w + gap), band_y, box_w, box_h);
    }
    out
}

fn smartart_cycle_boxes(n: usize, x: i32, y: i32, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    if n == 0 || w <= 0 || h <= 0 {
        return Vec::new();
    }
    let pad = ((w.min(h) as f64) * 12.0 / 300.0).round() as i32;
    let size = (((w.min(h) as f64) * 0.28).round() as i32).max(8);
    let cx = f64::from(x) + f64::from(w) * 0.5;
    let cy = f64::from(y) + f64::from(h) * 0.5;
    let radius = (f64::from(w.min(h)) * 0.5 - f64::from(size) * 0.5 - f64::from(pad)).max(0.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // stAng=0 in DrawingML starts at 3 o'clock; first official cycle node is at the top.
        let ang = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (i as f64) / (n as f64);
        let bx = (cx + radius * ang.cos() - f64::from(size) * 0.5).round() as i32;
        let by = (cy + radius * ang.sin() - f64::from(size) * 0.5).round() as i32;
        out.push((bx, by, size, size));
    }
    out
}

fn paint_smartart_cycle_arrows(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    let n = boxes.len();
    if n < 2 {
        return;
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    for &(x, y, w, h) in boxes {
        cx += f64::from(x) + f64::from(w) * 0.5;
        cy += f64::from(y) + f64::from(h) * 0.5;
    }
    cx /= n as f64;
    cy /= n as f64;
    for i in 0..n {
        let (x0, y0, w0, h0) = boxes[i];
        let (x1, y1, w1, h1) = boxes[(i + 1) % n];
        let ax = f64::from(x0) + f64::from(w0) * 0.5;
        let ay = f64::from(y0) + f64::from(h0) * 0.5;
        let bx = f64::from(x1) + f64::from(w1) * 0.5;
        let by = f64::from(y1) + f64::from(h1) * 0.5;
        let r0 = f64::from(w0.min(h0)) * 0.5;
        let r1 = f64::from(w1.min(h1)) * 0.5;
        let a0 = (ay - cy).atan2(ax - cx);
        let a1 = (by - cy).atan2(bx - cx);
        let radius = (((ax - cx).hypot(ay - cy) + (bx - cx).hypot(by - cy)) * 0.5).max(1.0);
        let half0 = (r0 / radius).clamp(0.0, 0.95).asin();
        let half1 = (r1 / radius).clamp(0.0, 0.95).asin();
        let pad = 0.12;
        let start = a0 + half0 + pad;
        let mut end = a1 - half1 - pad;
        while end <= start {
            end += std::f64::consts::TAU;
        }
        if end - start < 0.15 {
            continue;
        }
        let shaft = (radius * 0.16).clamp(5.0, 16.0);
        let outer = radius + shaft * 0.5;
        let inner = (radius - shaft * 0.5).max(1.0);
        let head_len = (end - start) * 0.35;
        let head_len = head_len.clamp(0.18, 0.45);
        let head_ang = end - head_len;
        if head_ang <= start {
            continue;
        }
        let flare = shaft * 1.25;
        let steps = (((head_ang - start) * 10.0).ceil() as i32).clamp(6, 24);
        let mut pts = Vec::with_capacity((steps as usize + 1) * 2 + 4);
        for s in 0..=steps {
            let t = start + (head_ang - start) * (f64::from(s) / f64::from(steps));
            pts.push((cx + outer * t.cos(), cy + outer * t.sin()));
        }
        pts.push((
            cx + (radius + flare) * head_ang.cos(),
            cy + (radius + flare) * head_ang.sin(),
        ));
        pts.push((cx + radius * end.cos(), cy + radius * end.sin()));
        pts.push((
            cx + (radius - flare) * head_ang.cos(),
            cy + (radius - flare) * head_ang.sin(),
        ));
        for s in 0..=steps {
            let t = head_ang - (head_ang - start) * (f64::from(s) / f64::from(steps));
            pts.push((cx + inner * t.cos(), cy + inner * t.sin()));
        }
        fill_poly(rgb, width, height, &pts, color);
    }
}

fn paint_smartart_org_links(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    nodes: &[SmartArtNode],
    boxes: &[(i32, i32, i32, i32)],
    color: [u8; 3],
) {
    let id_at: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.model_id.as_str(), i))
        .collect();
    for (i, node) in nodes.iter().enumerate() {
        let Some(parent) = node.parent.as_deref() else {
            continue;
        };
        let Some(&pi) = id_at.get(parent) else {
            continue;
        };
        let (cx, cy, cw, _ch) = boxes[i];
        let (px, py, pw, ph) = boxes[pi];
        let child_x = cx + cw / 2;
        let child_y = cy;
        let parent_x = px + pw / 2;
        let parent_y = py + ph;
        let mid_y = (parent_y + child_y) / 2;
        paint_smartart_line(
            rgb, width, height, parent_x, parent_y, parent_x, mid_y, color,
        );
        paint_smartart_line(rgb, width, height, parent_x, mid_y, child_x, mid_y, color);
        paint_smartart_line(rgb, width, height, child_x, mid_y, child_x, child_y, color);
    }
}

fn paint_chartex(
    pkg: &Package,
    slide_part: &str,
    chart: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) {
    let Some(rid) = chart.attr_local("id").filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(part) = opc::resolve_id(pkg, slide_part, rid) else {
        return;
    };
    let Ok(bytes) = pkg.get(&part) else {
        return;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return;
    };
    let theme = pkg.get("/ppt/theme/theme1.xml").ok();
    // Official-like insertChart funnel is painted close enough. Any other
    // ChartEx layout is skipped and does not fail the slide.
    let Ok(png) = crate::xlsx::render_chartex_at(&doc.root, w as u32, h as u32, theme, dpi) else {
        return;
    };
    let Ok(image) = decode_png(&png) else {
        return;
    };
    let _ = paint_image(rgb, width, height, x, y, w as u32, h as u32, &image, None);
}

fn paint_chart(
    pkg: &Package,
    slide_part: &str,
    chart: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(rid) = chart.attr_local("id").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let part = opc::resolve_id(pkg, slide_part, rid).map_err(|_| unsupported())?;
    let bytes = pkg.get(&part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let theme = pkg.get("/ppt/theme/theme1.xml").ok();
    // 还不能画的不完整或未列出图表变体：跳过该图表，继续画其余页面。不改 Excel 合同。
    let png =
        match crate::xlsx::render_clustered_chart_at(&doc.root, w as u32, h as u32, theme, dpi) {
            Ok(png) => png,
            Err(_) => return Ok(()),
        };
    let image = decode_png(&png)?;
    paint_image(rgb, width, height, x, y, w as u32, h as u32, &image, None)?;
    Ok(())
}

fn paint_table(
    pkg: &Package,
    part: &str,
    tbl: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let col_emus: Vec<i64> = tbl
        .child_by_local("tblGrid")
        .map(|grid| {
            grid.element_children()
                .filter(|el| el.local_name() == "gridCol")
                .map(|col| col.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(0))
                .collect()
        })
        .unwrap_or_default();
    let fonts = minor_fonts(pkg);
    let style = medium_style2_look(tbl);
    let accent1 = style.and_then(|_| medium_style2_accent_color(pkg, tbl));
    let style1 = medium_style1_look(tbl);
    let accent_s1 = style1.and_then(|_| medium_style1_accent_color(pkg, tbl));
    let style4 = medium_style4_look(tbl);
    let accent_s4 = style4.and_then(|_| medium_style4_accent_color(pkg, tbl));
    let style_dk2 = dark_style2_look(tbl);
    let colors_dk2 = style_dk2.and_then(|_| dark_style2_colors(pkg, tbl));
    let style_ls1 = light_style1_look(tbl);
    let accent_ls1 = style_ls1.and_then(|_| light_style1_accent_color(pkg, tbl));
    let style_ls2 = light_style2_look(tbl);
    let accent_ls2 = style_ls2.and_then(|_| light_style2_accent_color(pkg, tbl));
    let style_ls3 = light_style3_look(tbl);
    let accent_ls3 = style_ls3.and_then(|_| light_style3_accent_color(pkg, tbl));
    let style_ms3 = medium_style3_look(tbl);
    let accent_ms3 = style_ms3.and_then(|_| medium_style3_accent_color(pkg, tbl));
    let dk1_ms3 = style_ms3.and_then(|_| theme_scheme_color(pkg, "dk1"));
    let style_dk1 = dark_style1_look(tbl);
    let accent_dk1 = style_dk1.and_then(|_| dark_style1_accent_color(pkg, tbl));
    let dk1_dk1 = style_dk1.and_then(|_| theme_scheme_color(pkg, "dk1"));
    let rows: Vec<&Element> = tbl
        .element_children()
        .filter(|el| el.local_name() == "tr")
        .collect();
    let row_emus: Vec<i64> = rows
        .iter()
        .map(|tr| tr.attr("h").and_then(|raw| raw.parse().ok()).unwrap_or(0))
        .collect();
    let xs = table_grid_edges(x, &col_emus, dpi);
    let ys = table_grid_edges(y, &row_emus, dpi);
    // 横向合并：锚格 `gridSpan`，后续格 `hMerge`。纵向合并：锚格 `rowSpan`，后续格 `vMerge`。
    // 填色和文字铺满合并框；默认灰边在合并内部不画内线。同时有两种合并的矩形块也可以画。
    // 缺锚格、缺继续标记、或合并重叠时仍尽量画，不再因此整页失败。
    if xs.len() < 2 {
        return Err(unsupported());
    }
    let grid = read_table_grid(&rows, xs.len() - 1)?;
    for span in &grid.spans {
        let px = xs[span.col];
        let py = ys[span.row];
        let cw = xs[span.col + span.col_span] - px;
        let ch = ys[span.row + span.row_span] - py;
        let tc = grid.cells[span.row][span.col];
        let pr = tc.child_by_local("tcPr");
        if let Some(fill) = pr.and_then(|pr| pr.child_by_local("pattFill")) {
            let patt = parse_patt_fill(pkg, part, fill)?;
            paint_patt_box(rgb, width, height, px, py, cw, ch, patt, dpi);
        } else if let Some(el) = pr.and_then(|pr| pr.child_by_local("gradFill")) {
            let Some(grad) = shape_gradient_el(pkg, part, el) else {
                return Err(unsupported());
            };
            fill_gradient(rgb, width, height, px, py, cw, ch, grad);
        } else if let Some((color, alpha)) = pr
            .and_then(|pr| pr.child_by_local("solidFill"))
            .and_then(|fill| solid_fill_rgba(pkg, part, fill))
        {
            if alpha == 255 {
                fill_rect(rgb, width, height, px, py, cw, ch, color);
            } else {
                blend_rect(rgb, width, height, px, py, cw, ch, color, alpha);
            }
        } else if let Some(color) = medium_style2_cell_fill(
            style,
            accent1,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = medium_style1_cell_fill(
            style1,
            accent_s1,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = medium_style4_cell_fill(
            style4,
            accent_s4,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = dark_style2_cell_fill(
            style_dk2,
            colors_dk2,
            span.row,
            span.col,
            grid.cells.len(),
            xs.len().saturating_sub(1),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if light_style2_header_cell(style_ls2, span.row) {
            if let Some(color) = accent_ls2 {
                fill_rect(rgb, width, height, px, py, cw, ch, color);
            }
        } else if light_style1_band_cell(style_ls1, span.row, span.col) {
            if let Some(color) = accent_ls1 {
                blend_rect(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    cw,
                    ch,
                    color,
                    LIGHT_STYLE_1_BAND_ALPHA,
                );
            }
        } else if light_style1_band_cell(style_ls3, span.row, span.col) {
            if let Some(color) = accent_ls3 {
                blend_rect(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    cw,
                    ch,
                    color,
                    LIGHT_STYLE_1_BAND_ALPHA,
                );
            }
        } else if let Some(color) = medium_style3_cell_fill(
            style_ms3,
            accent_ms3,
            dk1_ms3,
            span.row,
            span.col,
            xs.len().saturating_sub(1),
            grid.cells.len(),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        } else if let Some(color) = dark_style1_cell_fill(
            style_dk1,
            accent_dk1,
            dk1_dk1,
            span.row,
            span.col,
            xs.len().saturating_sub(1),
            grid.cells.len(),
        ) {
            fill_rect(rgb, width, height, px, py, cw, ch, color);
        }
    }
    if let Some(look) = style {
        if look.first_row {
            paint_medium_style2_header_bottom_bar(rgb, width, height, &xs, &ys, dpi, &grid);
        }
        if look.last_row {
            paint_medium_style2_last_row_top_bar(rgb, width, height, &xs, &ys, dpi, &grid);
        }
    }
    if style_ms3.is_some_and(|look| look.first_row && look.band_row) {
        if let Some(color) = dk1_ms3 {
            paint_medium_style3_dk1_bars(rgb, width, height, &xs, &ys, dpi, &grid, color);
            if style_ms3.is_some_and(|look| look.last_row) {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    }
    if let Some(look) = style_dk1 {
        if look.first_row && look.band_row {
            paint_dark_style1_header_bottom_bar(rgb, width, height, &xs, &ys, dpi, &grid);
            if look.last_row {
                paint_dark_style1_white_h_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    ys.len().saturating_sub(2),
                );
            }
            if look.first_col {
                paint_dark_style1_inner_col_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    1,
                    look.last_row,
                );
            }
            if look.last_col && xs.len() >= 3 {
                paint_dark_style1_inner_col_bar(
                    rgb,
                    width,
                    height,
                    &xs,
                    &ys,
                    dpi,
                    &grid,
                    xs.len() - 2,
                    look.last_row,
                );
            }
        }
    }
    if style_dk2.is_some_and(|look| look.last_row) {
        if let Some(colors) = colors_dk2 {
            paint_medium_style1_last_row_top_bar(
                rgb, width, height, &xs, &ys, dpi, &grid, colors.bar,
            );
        }
    }
    if should_paint_default_table_grid(tbl) {
        let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
        let horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
        paint_default_table_grid(
            rgb,
            width,
            height,
            &xs,
            &ys,
            dpi,
            &vertical_runs,
            &horizontal_runs,
            [0, 0, 0],
            true,
        );
    } else if let Some((color, inner_verticals)) =
        medium_style_grid_stroke(pkg, tbl, style, accent_s1, accent_s4)
    {
        let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
        let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
        // Medium Style 1 lastRow 顶边是主题槽双线，不是普通 2px 50% 内横线，也不是复合线交叉。
        let ms1_last_row_top = style1.is_some_and(|look| look.last_row) && ys.len() >= 3;
        if ms1_last_row_top {
            let edge_index = ys.len() - 2;
            if edge_index < horizontal_runs.len() {
                horizontal_runs[edge_index] = Vec::new();
            }
        }
        paint_default_table_grid(
            rgb,
            width,
            height,
            &xs,
            &ys,
            dpi,
            &vertical_runs,
            &horizontal_runs,
            color,
            inner_verticals,
        );
        if ms1_last_row_top {
            if let Some(accent) = accent_s1 {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, accent,
                );
            }
        }
    } else if let Some(color) = accent_ls2 {
        if !table_has_explicit_cell_line(tbl) {
            let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
            let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
            // Official lastRow top is the Medium Style 1 double bar in the
            // header-slot color, not the 50% insideH grid and not a fixed dk1 bar.
            let ls2_last_row_top = style_ls2
                .is_some_and(|look| look.first_row && look.band_row && look.last_row)
                && ys.len() >= 3;
            if ls2_last_row_top {
                let edge_index = ys.len() - 2;
                if edge_index < horizontal_runs.len() {
                    horizontal_runs[edge_index] = Vec::new();
                }
            }
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                color,
                false,
            );
            if ls2_last_row_top {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    } else if let Some(color) = accent_ls3 {
        if !table_has_explicit_cell_line(tbl) {
            let vertical_runs = default_grid_vertical_runs(&grid, &ys, xs.len());
            let mut horizontal_runs = default_grid_horizontal_runs(&grid, &xs, ys.len());
            // Official lastRow top replaces the 50% insideH line with the
            // Medium Style 1 double bar in the header-slot color, not a fixed dk1 bar.
            let ls3_last_row_top = style_ls3
                .is_some_and(|look| look.first_row && look.band_row && look.last_row)
                && ys.len() >= 3;
            if ls3_last_row_top {
                let edge_index = ys.len() - 2;
                if edge_index < horizontal_runs.len() {
                    horizontal_runs[edge_index] = Vec::new();
                }
            }
            paint_default_table_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &vertical_runs,
                &horizontal_runs,
                color,
                true,
            );
            if style_ls3.is_some_and(|look| look.first_row) {
                paint_light_style3_header_bottom_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
            if ls3_last_row_top {
                paint_medium_style1_last_row_top_bar(
                    rgb, width, height, &xs, &ys, dpi, &grid, color,
                );
            }
        }
    } else if let Some(color) = accent_ls1 {
        if !table_has_explicit_cell_line(tbl) {
            paint_light_style1_grid(
                rgb,
                width,
                height,
                &xs,
                &ys,
                dpi,
                &grid,
                color,
                style_ls1.is_some_and(|look| look.first_row),
                style_ls1.is_some_and(|look| look.last_row),
            );
        }
    }
    paint_explicit_table_borders(pkg, part, &grid, &xs, &ys, dpi, rgb, width, height);
    for span in &grid.spans {
        let px = xs[span.col];
        let py = ys[span.row];
        let cw = xs[span.col + span.col_span] - px;
        let ch = ys[span.row + span.row_span] - py;
        paint_cell_text(
            pkg,
            part,
            grid.cells[span.row][span.col],
            &fonts,
            medium_style2_accent_text(
                style,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || medium_style1_header_text(style1, span.row)
                || dark_style2_header_text(style_dk2, span.row)
                || light_style2_header_text(style_ls2, span.row)
                || medium_style3_header_text(style_ms3, span.row)
                || medium_style3_side_text(
                    style_ms3,
                    span.row,
                    span.col,
                    grid.cells.len(),
                    xs.len().saturating_sub(1),
                )
                || dark_style1_header_text(style_dk1, span.row),
            medium_style1_emphasis_bold(
                style1,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || dark_style2_emphasis_bold(
                style_dk2,
                span.row,
                span.col,
                grid.cells.len(),
                xs.len().saturating_sub(1),
            ) || dark_style1_emphasis_bold(style_dk1, span.row, grid.cells.len())
                || medium_style3_emphasis_bold(
                    style_ms3,
                    span.row,
                    span.col,
                    grid.cells.len(),
                    xs.len().saturating_sub(1),
                )
                || light_style_last_row_bold(style_ls1, span.row, grid.cells.len())
                || light_style_last_row_bold(style_ls2, span.row, grid.cells.len())
                || light_style_last_row_bold(style_ls3, span.row, grid.cells.len()),
            dark_style1_light_text(style_dk1, span.row),
            px,
            py,
            cw,
            ch,
            rgb,
            width,
            height,
            dpi,
        );
    }
    Ok(())
}

fn attr_on_true(el: &Element, local: &str) -> bool {
    matches!(
        el.attr_local(local).map(str::trim),
        Some("1") | Some("true") | Some("True")
    )
}

fn cell_grid_span(tc: &Element) -> Result<usize, Error> {
    cell_span_attr(tc, "gridSpan")
}

fn cell_row_span(tc: &Element) -> Result<usize, Error> {
    cell_span_attr(tc, "rowSpan")
}

fn cell_span_attr(tc: &Element, local: &str) -> Result<usize, Error> {
    match tc.attr_local(local).map(str::trim) {
        None | Some("") => Ok(1),
        Some(raw) => {
            let n: usize = raw.parse().map_err(|_| unsupported())?;
            if !(1..=64).contains(&n) {
                return Err(unsupported());
            }
            Ok(n)
        }
    }
}

#[derive(Clone, Copy)]
struct MergeSpan {
    row: usize,
    col: usize,
    row_span: usize,
    col_span: usize,
}

struct TableGrid<'a> {
    cells: Vec<Vec<&'a Element>>,
    spans: Vec<MergeSpan>,
}

fn read_table_grid<'a>(rows: &[&'a Element], cols: usize) -> Result<TableGrid<'a>, Error> {
    if cols == 0 || rows.is_empty() {
        return Err(unsupported());
    }
    let mut cells = Vec::with_capacity(rows.len());
    for tr in rows {
        let tcs: Vec<&Element> = tr
            .element_children()
            .filter(|el| el.local_name() == "tc")
            .collect();
        if tcs.len() != cols {
            return Err(unsupported());
        }
        cells.push(tcs);
    }
    let nrows = cells.len();
    let mut owner: Vec<Vec<Option<usize>>> = vec![vec![None; cols]; nrows];
    let mut spans = Vec::new();
    for r in 0..nrows {
        let mut c = 0usize;
        while c < cols {
            if owner[r][c].is_some() {
                c += 1;
                continue;
            }
            let tc = cells[r][c];
            // 只有继续标记、还没有锚格认领的格子稍后按独立 1x1 画。
            if attr_on_true(tc, "hMerge") || attr_on_true(tc, "vMerge") {
                c += 1;
                continue;
            }
            let want_col = cell_grid_span(tc)?;
            let want_row = cell_row_span(tc)?;
            let (row_span, col_span) = free_span_size(&owner, r, c, want_row, want_col);
            if row_span == 0 || col_span == 0 {
                c += 1;
                continue;
            }
            let idx = spans.len();
            spans.push(MergeSpan {
                row: r,
                col: c,
                row_span,
                col_span,
            });
            for dr in 0..row_span {
                for dc in 0..col_span {
                    owner[r + dr][c + dc] = Some(idx);
                }
            }
            c += col_span;
        }
    }
    // 缺锚格的继续格按自己的填色画成 1x1，不整页失败。
    for r in 0..nrows {
        for c in 0..cols {
            if owner[r][c].is_none() {
                let idx = spans.len();
                spans.push(MergeSpan {
                    row: r,
                    col: c,
                    row_span: 1,
                    col_span: 1,
                });
                owner[r][c] = Some(idx);
            }
        }
    }
    Ok(TableGrid { cells, spans })
}

/// 从锚格起取不被已有合并占用的最大前缀矩形；越出网格的跨度直接截断。
fn free_span_size(
    owner: &[Vec<Option<usize>>],
    row: usize,
    col: usize,
    mut row_span: usize,
    mut col_span: usize,
) -> (usize, usize) {
    let nrows = owner.len();
    let ncols = owner.first().map(|r| r.len()).unwrap_or(0);
    row_span = row_span.min(nrows.saturating_sub(row));
    col_span = col_span.min(ncols.saturating_sub(col));
    if row_span == 0 || col_span == 0 {
        return (0, 0);
    }
    let rect_free = |rs: usize, cs: usize| {
        (0..rs).all(|dr| (0..cs).all(|dc| owner[row + dr][col + dc].is_none()))
    };
    if rect_free(row_span, col_span) {
        return (row_span, col_span);
    }
    let mut best_rs = 0usize;
    let mut best_cs = 0usize;
    for rs in 1..=row_span {
        let mut cs = col_span;
        while cs > 0 && !rect_free(rs, cs) {
            cs -= 1;
        }
        if cs > 0 && rs * cs >= best_rs * best_cs {
            best_rs = rs;
            best_cs = cs;
        }
    }
    (best_rs, best_cs)
}

fn merge_covers_vertical_edge(grid: &TableGrid<'_>, row: usize, edge: usize) -> bool {
    grid.spans.iter().any(|span| {
        span.row <= row
            && row < span.row + span.row_span
            && span.col < edge
            && edge < span.col + span.col_span
    })
}

fn merge_covers_horizontal_edge(grid: &TableGrid<'_>, col: usize, edge: usize) -> bool {
    grid.spans.iter().any(|span| {
        span.col <= col
            && col < span.col + span.col_span
            && span.row < edge
            && edge < span.row + span.row_span
    })
}

const TABLE_GRID_LN: &[&str] = &["lnL", "lnR", "lnT", "lnB", "lnTlToBr", "lnBlToTr"];
const TABLE_ORTHO_LN: &[&str] = &["lnL", "lnR", "lnT", "lnB"];
/// 去掉表样式且单元格没有显式边线时，PowerPoint 16.0 用 2 像素、50% 黑叠在已有像素上画网格。
const DEFAULT_TABLE_GRID_PX: i32 = 2;
/// MS-OE376「No Style, Table Grid」。官方与去掉 tableStyleId 的默认 2px 50% 黑网格相同。
const TABLE_GRID_STYLE_ID: &str = "{5940675A-B579-460E-94D1-54222C63F5DA}";

fn is_builtin_table_grid_style(id: &str) -> bool {
    id.trim().eq_ignore_ascii_case(TABLE_GRID_STYLE_ID)
}

struct ResolvedStroke {
    color: [u8; 3],
    width: f64,
    dash: Option<Vec<f64>>,
    /// 主题 lnRef 实线按官方 3px 整数格出图；显式 a:ln 仍走已有折线抗锯齿。
    pixel_aligned: bool,
    /// `a:ln algn="in"`: stroke sits inside the path (official Slide.Export).
    align_in: bool,
}

fn line_style_width(pkg: &Package, part: &str, idx: u32, dpi: RenderDpi) -> Option<f64> {
    let theme = part_theme(pkg, part)?;
    let ln = line_style_el(&theme.root, idx)?;
    let w_emu: i64 = ln.attr("w")?.parse().ok()?;
    Some(emu_f(w_emu, dpi).max(0.0))
}

fn style_ln_ref_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    let reference = sp.child_by_local("style")?.child_by_local("lnRef")?;
    let idx: u32 = reference.attr("idx")?.parse().ok()?;
    if idx == 0 {
        return None;
    }
    let (color, alpha) = color_rgba(pkg, part, only_child(reference)?)?;
    if alpha != 255 {
        return None;
    }
    // Official paints idx=2 (25400 EMU) as 3 opaque device pixels; keep rounded width
    // for this solid lnRef outline. Dash period still uses unrounded emu_f elsewhere.
    let width = line_style_width(pkg, part, idx, dpi).unwrap_or(1.0).round();
    if width <= 0.0 {
        return None;
    }
    Some(ResolvedStroke {
        color,
        width,
        dash: None,
        pixel_aligned: true,
        align_in: false,
    })
}

fn table_line_stroke(
    pkg: &Package,
    part: &str,
    ln: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    if ln.child_by_local("noFill").is_some() {
        return None;
    }
    let color = solid_fill_rgb(pkg, part, ln.child_by_local("solidFill")?)?;
    let w_emu: i64 = ln
        .attr("w")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(9525);
    let width = emu_f(w_emu, dpi).max(0.0);
    if width <= 0.0 {
        return None;
    }
    let dash = if let Some(name) = ln.child_by_local("prstDash").and_then(|el| el.attr("val")) {
        match preset_dash_pattern(name, width) {
            Ok(pattern) => pattern,
            Err(_) => return None,
        }
    } else {
        None
    };
    Some(ResolvedStroke {
        color,
        width,
        dash,
        pixel_aligned: false,
        align_in: ln.attr("algn") == Some("in"),
    })
}

fn explicit_ln_stroke(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    let ln = sp_pr.child_by_local("ln")?;
    if ln.child_by_local("noFill").is_some() {
        return None;
    }
    if ln.attr("cap").is_some_and(|cap| cap != "flat") {
        return None;
    }
    if ln.attr("cmpd").is_some_and(|cmpd| cmpd != "sng") {
        return None;
    }
    if ln.child_by_local("custDash").is_some() {
        return None;
    }
    table_line_stroke(pkg, part, ln, dpi)
}

fn resolved_shape_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    dpi: RenderDpi,
) -> Option<ResolvedStroke> {
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.child_by_local("noFill").is_some() {
            return None;
        }
        if let Some(stroke) = explicit_ln_stroke(pkg, part, sp_pr, dpi) {
            return Some(stroke);
        }
        let has_fill = ln.child_by_local("solidFill").is_some()
            || ln.child_by_local("gradFill").is_some()
            || ln.child_by_local("pattFill").is_some()
            || ln.child_by_local("blipFill").is_some();
        if !has_fill {
            return style_ln_ref_stroke(pkg, part, sp, dpi);
        }
        return None;
    }
    style_ln_ref_stroke(pkg, part, sp, dpi)
}

fn paint_dash_segment(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    p0: (f64, f64),
    p1: (f64, f64),
    stroke: &ResolvedStroke,
) {
    let pts = [p0, p1];
    let runs = if let Some(pattern) = stroke.dash.as_deref() {
        dash_polylines(&pts, pattern)
    } else {
        vec![pts.to_vec()]
    };
    for run in runs {
        stroke_open_polyline(
            rgb,
            width,
            height,
            &run,
            stroke.width,
            LineCapKind::Flat,
            stroke.color,
        );
    }
}

fn paint_rect_outline_stroke(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    stroke: &ResolvedStroke,
) {
    if w <= 0 || h <= 0 || stroke.width <= 0.0 {
        return;
    }
    // 主题 lnRef 实线走与单元格正交边框相同的整数 fill_rect：idx=2（25400 EMU）官方为 3px 实心。
    // 显式 a:ln 实线仍走折线抗锯齿，避免改已锁定的 1px 描边。
    if stroke.dash.is_none() && stroke.pixel_aligned {
        let sw = stroke.width.round().clamp(1.0, 100_000.0) as i32;
        if stroke.align_in {
            // Official algn=in: stroke fills inward from the path edge.
            if w >= sw && h >= sw {
                fill_rect(rgb, width, height, x, y, w, sw, stroke.color);
                fill_rect(rgb, width, height, x, y + h - sw, w, sw, stroke.color);
                fill_rect(rgb, width, height, x, y, sw, h, stroke.color);
                fill_rect(rgb, width, height, x + w - sw, y, sw, h, stroke.color);
            }
        } else {
            let half = sw / 2;
            fill_rect(rgb, width, height, x - half, y - half, w + sw, sw, stroke.color);
            fill_rect(rgb, width, height, x - half, y + h - half, w + sw, sw, stroke.color);
            fill_rect(rgb, width, height, x - half, y - half, sw, h + sw, stroke.color);
            fill_rect(rgb, width, height, x + w - half, y - half, sw, h + sw, stroke.color);
        }
        return;
    }
    let x0 = f64::from(x);
    let y0 = f64::from(y);
    let x1 = f64::from(x + w);
    let y1 = f64::from(y + h);
    let mut pts = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    if stroke.align_in {
        pts = inset_closed_polyline(&pts, stroke.width * 0.5);
    }
    let runs = if let Some(pattern) = stroke.dash.as_deref() {
        dash_polylines(&pts, pattern)
    } else {
        vec![pts]
    };
    for run in runs {
        stroke_open_polyline(
            rgb,
            width,
            height,
            &run,
            stroke.width,
            LineCapKind::Flat,
            stroke.color,
        );
    }
}

fn overlay_resolved_rect_stroke(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) {
    let outline = rect_outline_pts(x, y, w, h);
    if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &[outline.as_slice()]) {
        return;
    }
    if let Some(stroke) = resolved_shape_stroke(pkg, part, sp, sp_pr, dpi) {
        paint_rect_outline_stroke(rgb, width, height, x, y, w, h, &stroke);
    }
}

fn paint_explicit_cell_diagonal(
    pkg: &Package,
    part: &str,
    pr: &Element,
    name: &str,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let Some(ln) = pr.child_by_local(name) else {
        return;
    };
    if ln_needs_styled_polyline(ln) {
        if let Some(color) = ln
            .child_by_local("solidFill")
            .and_then(|fill| solid_fill_rgb(pkg, part, fill))
        {
            let w_emu: i64 = ln
                .attr("w")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or(9525);
            let stroke_f = emu_f(w_emu, dpi).max(0.0);
            let pts = [
                (f64::from(x0), f64::from(y0)),
                (f64::from(x1), f64::from(y1)),
            ];
            if paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &[&pts]) {
                return;
            }
        }
        return;
    }
    let Some(stroke) = table_line_stroke(pkg, part, ln, dpi) else {
        return;
    };
    paint_dash_segment(
        rgb,
        width,
        height,
        (f64::from(x0), f64::from(y0)),
        (f64::from(x1), f64::from(y1)),
        &stroke,
    );
}

fn ln_same_compound_stroke(
    pkg: &Package,
    part: &str,
    a: &Element,
    b: &Element,
    dpi: RenderDpi,
) -> bool {
    if a.child_by_local("noFill").is_some() || b.child_by_local("noFill").is_some() {
        return false;
    }
    if !ln_needs_styled_polyline(a) || !ln_needs_styled_polyline(b) {
        return false;
    }
    let Some(ca) = a
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    let Some(cb) = b
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    if ca != cb {
        return false;
    }
    let wa: i64 = a.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(9525);
    let wb: i64 = b.attr("w").and_then(|raw| raw.parse().ok()).unwrap_or(9525);
    if wa != wb {
        return false;
    }
    let fa = emu_f(wa, dpi).max(0.0);
    let fb = emu_f(wb, dpi).max(0.0);
    let Ok(sa) = parse_line_style_from_ln(a, fa) else {
        return false;
    };
    let Ok(sb) = parse_line_style_from_ln(b, fb) else {
        return false;
    };
    sa.cap == sb.cap && sa.compound == sb.compound && sa.dash == sb.dash
}

/// 四边同款复合线按四条独立边交叉出图：内轨穿过垂直方向的空隙，
/// 顶到对外轨的内沿，转角留出方形空隙。形状闭合描边仍走尖角路径。
fn paint_matching_cell_compound_rect(
    pkg: &Package,
    part: &str,
    pr: &Element,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) -> bool {
    let Some(ln_l) = pr.child_by_local("lnL") else {
        return false;
    };
    let Some(ln_r) = pr.child_by_local("lnR") else {
        return false;
    };
    let Some(ln_t) = pr.child_by_local("lnT") else {
        return false;
    };
    let Some(ln_b) = pr.child_by_local("lnB") else {
        return false;
    };
    if !ln_needs_styled_polyline(ln_l) {
        return false;
    }
    if !ln_same_compound_stroke(pkg, part, ln_l, ln_r, dpi)
        || !ln_same_compound_stroke(pkg, part, ln_l, ln_t, dpi)
        || !ln_same_compound_stroke(pkg, part, ln_l, ln_b, dpi)
    {
        return false;
    }
    let Some(color) = ln_l
        .child_by_local("solidFill")
        .and_then(|fill| solid_fill_rgb(pkg, part, fill))
    else {
        return false;
    };
    let w_emu: i64 = ln_l
        .attr("w")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(9525);
    let stroke_f = emu_f(w_emu, dpi).max(0.0);
    let Ok(mut style) = parse_line_style_from_ln(ln_l, stroke_f) else {
        return false;
    };
    // Official table frames do not invent headEnd/tailEnd at the crossings.
    style.head = None;
    style.tail = None;
    let x0f = f64::from(x0);
    let y0f = f64::from(y0);
    let x1f = f64::from(x1);
    let y1f = f64::from(y1);
    // Extend each side by half the stroke so inner rails run through the
    // perpendicular gutter and over the outer rail, matching official
    // full-width rails and the square gutter window.
    let pad = stroke_f * 0.5;
    let top = [(x0f - pad, y0f), (x1f + pad, y0f)];
    let right = [(x1f, y0f - pad), (x1f, y1f + pad)];
    let bottom = [(x1f + pad, y1f), (x0f - pad, y1f)];
    let left = [(x0f, y1f + pad), (x0f, y0f - pad)];
    for line in [&top, &right, &bottom, &left] {
        paint_styled_polyline(rgb, width, height, line, stroke_f, &style, color);
    }
    true
}

/// 单元格显式边框：正交实线按已有描边色和 EMU 线宽出图；已知 prstDash 复用已有虚线折线路；
/// 对角线 lnTlToBr / lnBlToTr 同样出图。未知虚线省略，不整页失败。
fn paint_explicit_table_borders(
    pkg: &Package,
    part: &str,
    grid: &TableGrid<'_>,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    for span in &grid.spans {
        let Some(pr) = grid.cells[span.row][span.col].child_by_local("tcPr") else {
            continue;
        };
        let x0 = xs[span.col];
        let y0 = ys[span.row];
        let x1 = xs[span.col + span.col_span];
        let y1 = ys[span.row + span.row_span];
        if !paint_matching_cell_compound_rect(
            pkg, part, pr, x0, y0, x1, y1, dpi, rgb, width, height,
        ) {
            paint_explicit_cell_edge(
                pkg, part, pr, "lnL", true, x0, y0, y1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnR", true, x1, y0, y1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnT", false, y0, x0, x1, dpi, rgb, width, height,
            );
            paint_explicit_cell_edge(
                pkg, part, pr, "lnB", false, y1, x0, x1, dpi, rgb, width, height,
            );
        }
        paint_explicit_cell_diagonal(
            pkg, part, pr, "lnTlToBr", x0, y0, x1, y1, dpi, rgb, width, height,
        );
        paint_explicit_cell_diagonal(
            pkg, part, pr, "lnBlToTr", x0, y1, x1, y0, dpi, rgb, width, height,
        );
    }
}

fn paint_explicit_cell_edge(
    pkg: &Package,
    part: &str,
    pr: &Element,
    name: &str,
    vertical: bool,
    pos: i32,
    a0: i32,
    a1: i32,
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let Some(ln) = pr.child_by_local(name) else {
        return;
    };
    if ln.child_by_local("noFill").is_some() {
        return;
    }
    if ln_needs_styled_polyline(ln) {
        if let Some(color) = ln
            .child_by_local("solidFill")
            .and_then(|fill| solid_fill_rgb(pkg, part, fill))
        {
            let w_emu: i64 = ln
                .attr("w")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or(9525);
            let stroke_f = emu_f(w_emu, dpi).max(0.0);
            let (p0, p1) = if vertical {
                (
                    (f64::from(pos), f64::from(a0)),
                    (f64::from(pos), f64::from(a1)),
                )
            } else {
                (
                    (f64::from(a0), f64::from(pos)),
                    (f64::from(a1), f64::from(pos)),
                )
            };
            let pts = [p0, p1];
            if paint_styled_ln_polylines(ln, color, stroke_f, rgb, width, height, &[&pts]) {
                return;
            }
        }
        return;
    }
    let Some(stroke) = table_line_stroke(pkg, part, ln, dpi) else {
        return;
    };
    if stroke.dash.is_none() {
        let sw = stroke.width.round().clamp(1.0, 100_000.0) as i32;
        let half = sw / 2;
        let lo = a0.min(a1);
        let span = (a0 - a1).abs();
        if vertical {
            fill_rect(
                rgb,
                width,
                height,
                pos - half,
                lo - half,
                sw,
                span + sw,
                stroke.color,
            );
        } else {
            fill_rect(
                rgb,
                width,
                height,
                lo - half,
                pos - half,
                span + sw,
                sw,
                stroke.color,
            );
        }
        return;
    }
    let (p0, p1) = if vertical {
        (
            (f64::from(pos), f64::from(a0)),
            (f64::from(pos), f64::from(a1)),
        )
    } else {
        (
            (f64::from(a0), f64::from(pos)),
            (f64::from(a1), f64::from(pos)),
        )
    };
    paint_dash_segment(rgb, width, height, p0, p1, &stroke);
}

fn table_has_explicit_cell_line(tbl: &Element) -> bool {
    table_has_named_cell_line(tbl, TABLE_ORTHO_LN)
}

fn table_has_named_cell_line(tbl: &Element, names: &[&str]) -> bool {
    tbl.element_children()
        .filter(|el| el.local_name() == "tr")
        .flat_map(|tr| tr.element_children())
        .filter(|el| el.local_name() == "tc")
        .any(|tc| {
            tc.child_by_local("tcPr")
                .is_some_and(|pr| names.iter().any(|name| pr.child_by_local(name).is_some()))
        })
}

fn should_paint_default_table_grid(tbl: &Element) -> bool {
    if let Some(pr) = tbl.child_by_local("tblPr") {
        if pr.child_by_local("tableStyle").is_some() {
            return false;
        }
        if let Some(id) = pr.child_by_local("tableStyleId") {
            // 内置 No Style, Table Grid 仍走已有默认灰边；其它 tableStyleId 不加这套黑色网格。
            if !is_builtin_table_grid_style(&id.text_content()) {
                return false;
            }
        }
    }
    !table_has_explicit_cell_line(tbl)
}

/// Medium Style 1 / 2 / 4 官方网格与 Table Grid 同一套 2px、50% source-over 路径。
/// Style 1 只画外框和横向内线；Style 2 用 lt1/白且画完整横竖网格；Style 4 用主题槽且画完整网格。
fn medium_style_grid_stroke(
    pkg: &Package,
    tbl: &Element,
    style2: Option<MediumStyle2Look>,
    accent_s1: Option<[u8; 3]>,
    accent_s4: Option<[u8; 3]>,
) -> Option<([u8; 3], bool)> {
    if table_has_explicit_cell_line(tbl) {
        return None;
    }
    if let Some(color) = accent_s1 {
        return Some((color, false));
    }
    if let Some(color) = accent_s4 {
        return Some((color, true));
    }
    if style2.is_some() {
        return Some((
            theme_scheme_color(pkg, "lt1").unwrap_or([255, 255, 255]),
            true,
        ));
    }
    None
}

fn paint_default_table_grid(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) {
    if xs.len() < 2 || ys.len() < 2 {
        return;
    }
    let sw = dpi.px96_to_px_native(DEFAULT_TABLE_GRID_PX);
    if !paint_default_table_grid_gdi(
        rgb,
        width,
        height,
        xs,
        ys,
        sw,
        vertical_runs,
        horizontal_runs,
        color,
        inner_verticals,
    ) {
        paint_default_table_grid_sharp(
            rgb,
            width,
            height,
            xs,
            ys,
            sw,
            vertical_runs,
            horizontal_runs,
            color,
            inner_verticals,
        );
    }
}

fn default_grid_vertical_runs(
    grid: &TableGrid<'_>,
    ys: &[i32],
    edges: usize,
) -> Vec<Vec<(i32, i32)>> {
    if edges == 0 || ys.len() < 2 {
        return Vec::new();
    }
    (0..edges)
        .map(|edge| {
            runs_for_blocked_steps(ys, grid.cells.len(), |row| {
                merge_covers_vertical_edge(grid, row, edge)
            })
        })
        .collect()
}

fn default_grid_horizontal_runs(
    grid: &TableGrid<'_>,
    xs: &[i32],
    edges: usize,
) -> Vec<Vec<(i32, i32)>> {
    if edges == 0 || xs.len() < 2 {
        return Vec::new();
    }
    let cols = xs.len() - 1;
    (0..edges)
        .map(|edge| {
            runs_for_blocked_steps(xs, cols, |col| {
                merge_covers_horizontal_edge(grid, col, edge)
            })
        })
        .collect()
}

fn runs_for_blocked_steps(
    edges: &[i32],
    steps: usize,
    blocked: impl Fn(usize) -> bool,
) -> Vec<(i32, i32)> {
    let mut runs = Vec::new();
    let mut start: Option<i32> = None;
    for i in 0..steps {
        let p0 = *edges.get(i).unwrap_or(&edges[0]);
        if blocked(i) {
            if let Some(s) = start.take() {
                if s != p0 {
                    runs.push((s, p0));
                }
            }
        } else if start.is_none() {
            start = Some(p0);
        }
    }
    if let Some(s) = start {
        let p1 = *edges.get(steps).or_else(|| edges.last()).unwrap_or(&s);
        if s != p1 {
            runs.push((s, p1));
        }
    }
    runs
}

fn table_grid_edges(origin: i32, spans: &[i64], dpi: RenderDpi) -> Vec<i32> {
    let mut edges = Vec::with_capacity(spans.len() + 1);
    edges.push(origin);
    let mut acc = 0i64;
    for &span in spans {
        acc = acc.saturating_add(span);
        edges.push(origin.saturating_add(emu_px(acc, dpi)));
    }
    edges
}

fn paint_default_table_grid_gdi(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    sw: i32,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) -> bool {
    let x0 = xs[0];
    let x1 = xs[xs.len() - 1];
    let y0 = ys[0];
    let y1 = ys[ys.len() - 1];
    let mut ok = true;
    // 每条网格线单独描一次：交点是两次 50% 叠色，不能用闭合折线一次覆盖。
    // 横向合并内部的竖向内线按行断开，不穿过合并区。
    // Medium Style 1 官方不画竖向内线，只留下外框和横向内线。
    for (i, &x) in xs.iter().enumerate() {
        if !inner_verticals && i > 0 && i + 1 < xs.len() {
            continue;
        }
        // vertical_runs 为空切片：没有合并信息，整条竖线（无合并灰边不变）。
        // 某条边对应空段列表：该竖线在表内全部被横向合并挡住，不画。
        let full = [(y0, y1)];
        let runs: &[(i32, i32)] = if vertical_runs.is_empty() {
            &full
        } else if i < vertical_runs.len() {
            vertical_runs[i].as_slice()
        } else {
            &full
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            ok &= fill_device_line(x, a, x, b, sw, |px, py, cov| {
                blend_half_color(rgb, width, height, px, py, color, cov)
            });
        }
    }
    for (i, &y) in ys.iter().enumerate() {
        let full = [(x0, x1)];
        let runs: &[(i32, i32)] = if horizontal_runs.is_empty() {
            &full
        } else if i < horizontal_runs.len() {
            horizontal_runs[i].as_slice()
        } else {
            &full
        };
        for &(a, b) in runs {
            if a == b {
                continue;
            }
            ok &= fill_device_line(a, y, b, y, sw, |px, py, cov| {
                blend_half_color(rgb, width, height, px, py, color, cov)
            });
        }
    }
    ok
}

fn paint_default_table_grid_sharp(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    sw: i32,
    vertical_runs: &[Vec<(i32, i32)>],
    horizontal_runs: &[Vec<(i32, i32)>],
    color: [u8; 3],
    inner_verticals: bool,
) {
    let y0 = ys[0];
    let y1 = ys[ys.len() - 1];
    let x0 = xs[0];
    let x1 = xs[xs.len() - 1];
    let inset = (sw - 1).max(0);
    for (i, &x) in xs.iter().enumerate() {
        if !inner_verticals && i > 0 && i + 1 < xs.len() {
            continue;
        }
        let full = vec![(y0, y1)];
        let runs = if vertical_runs.is_empty() {
            &full
        } else if i < vertical_runs.len() {
            &vertical_runs[i]
        } else {
            &full
        };
        for &(a, b) in runs.iter() {
            if a == b {
                continue;
            }
            // 表顶仍向上加粗；合并断开处不伸进合并区。
            let top = if a == y0 { a - inset } else { a };
            for py in top..=b {
                for px in (x - inset)..=x {
                    blend_half_color(rgb, width, height, px, py, color, 255);
                }
            }
        }
    }
    for (i, &y) in ys.iter().enumerate() {
        let full = vec![(x0, x1)];
        let runs = if horizontal_runs.is_empty() {
            &full
        } else if i < horizontal_runs.len() {
            &horizontal_runs[i]
        } else {
            &full
        };
        for &(a, b) in runs.iter() {
            if a == b {
                continue;
            }
            let left = if a == x0 { a - inset } else { a };
            for px in left..=b {
                for py in (y - inset)..=y {
                    blend_half_color(rgb, width, height, px, py, color, 255);
                }
            }
        }
    }
}

fn blend_half_color(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    cov: u8,
) {
    let alpha = ((u16::from(cov) * 128 + 127) / 255) as u8;
    blend_src_over(rgb, width, height, x, y, color, alpha);
}

/// PowerPoint 中等样式 2 - 强调 1。包里通常只有这个 GUID，样式正文不在部件里。
/// MS-OE376 内置 Medium Style 2 家族：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
const MEDIUM_STYLE_2_SCHEMES: &[(&str, &str)] = &[
    ("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}", "accent1"),
    ("{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}", "accent2"),
    ("{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}", "accent3"),
    ("{00A15C55-8517-42AA-B614-E9B94910E393}", "accent4"),
    ("{7DF18680-E054-41AD-8BC1-D1AEF772440D}", "accent5"),
    ("{93296810-A885-4BE3-A3E7-6D5BEEA58F35}", "accent6"),
    ("{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}", "dk1"),
];

fn medium_style2_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Medium Style 1：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
/// 官方锁定：表头等于主题槽本色；正文带是 80% 线性 sRGB tint 与白；无表头/末行白条。
/// firstCol / lastRow / lastCol 不改填色。
/// 无单元格显式边线时，网格复用已有 2px、50% source-over 路径，颜色为主题槽。
const MEDIUM_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{B301B821-A1FF-4177-AEE7-76D212191A09}", "accent1"),
    ("{9DCAF9ED-07DC-4A11-8D7F-57B35C25682E}", "accent2"),
    ("{1FECB4D8-DB02-4DC6-A0A2-4F2EBAE1DC90}", "accent3"),
    ("{1E171933-4619-4E11-9A3F-F7608DF75F80}", "accent4"),
    ("{FABFCF23-3B69-468F-B69F-88F6DE6A72F2}", "accent5"),
    ("{10A1B5D5-9B99-4C35-A422-299274C87663}", "accent6"),
    ("{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}", "dk1"),
];

fn medium_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Medium Style 4：底样式用 dk1，Accent 1–6 把 dk1 换成对应 accent。
/// 官方锁定（firstRow+bandRow）：表头是 80% tint，正文带是 60% / 80%；无白条。
/// firstCol / lastRow / lastCol 不改填色。未导出的 firstRow=0 或 bandRow=0 不发明。
/// 无单元格显式边线时，网格同样复用已有 2px、50% source-over 路径，颜色为主题槽。
const MEDIUM_STYLE_4_SCHEMES: &[(&str, &str)] = &[
    ("{69CF1AB2-1976-4502-BF36-3FF5EA218861}", "accent1"),
    ("{8A107856-5554-42FB-B03E-39F5DBC370BA}", "accent2"),
    ("{0505E3EF-67EA-436B-97B2-0124C06EBD24}", "accent3"),
    ("{C4B1156A-380E-4F78-BDF5-A606A8083BF9}", "accent4"),
    ("{22838BEF-8BB2-4498-84A7-C5851F593DF1}", "accent5"),
    ("{16D9F66E-5EB9-4882-86FB-DCBF35E3C3E4}", "accent6"),
    ("{D7AC3CCA-C797-4891-BE02-D94E43425B78}", "dk1"),
];

fn medium_style4_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_4_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

/// MS-OE376 Dark Style 2 底样式。官方锁定：表头等于 dk1 本色，正文带是已有 60%/80% 线性 sRGB tint，无白条。
/// firstCol / lastRow / lastCol 不改填色。双槽 Accent 变体不发明。
const DARK_STYLE_2_SCHEMES: &[(&str, &str, &str)] = &[
    // MS-OE376: 底样式两槽都是 dk1；Accent 变体表头/正文用一对 accent，末行顶边仍是 dk1。
    ("{5202B0CA-FC54-4496-8BCA-5EF66A818D29}", "dk1", "dk1"),
    (
        "{0660B408-B3CF-4A94-85FC-2B1E0A45F4A2}",
        "accent2",
        "accent1",
    ),
    (
        "{91EBBBCC-DAD2-459C-BE2E-F6DE35CF9A28}",
        "accent4",
        "accent3",
    ),
    (
        "{46F890A9-2807-4EBB-B81D-B2AA78EC7F39}",
        "accent6",
        "accent5",
    ),
];

fn dark_style2_scheme(id: &str) -> Option<(&'static str, &'static str)> {
    let id = id.trim();
    DARK_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, header, body)| (*header, *body))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DarkStyle2Colors {
    header: [u8; 3],
    body: [u8; 3],
    bar: [u8; 3],
}

/// MS-OE376 Light Style 1：底样式用 tx1/dk1，Accent 1–6 把 tx1 换成对应 accent。
/// 官方锁定（firstRow+bandRow）：表头和奇数正文行不填色（露出页底）；
/// 偶数正文行把主题槽以 20%（alpha=20000）sRGB source-over 叠在已有页底上。
/// 无单元格显式边线时，复用已有 2px、50% source-over 网格，颜色为主题槽，
/// 只画上下外框横线和表头底边横线，不画竖线，也不画其它横向内线。
/// firstRow=0 / bandRow=0、firstCol / lastRow / lastCol 以及 Themed 家族不发明。
/// Dark Style 1 见各自方案，不走这条横线网格。
/// Medium Style 3 见各自方案，不走这条横线网格。
/// Light Style 2 / 3 见各自方案，不走这条横线网格。
const LIGHT_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}", "accent1"),
    ("{0E3FDE45-AF77-4B5C-9715-49D594BDF05E}", "accent2"),
    ("{C083E6E3-FA7D-4D7B-A595-EF9225AFEA82}", "accent3"),
    ("{D27102A9-8310-4765-A935-A1911B00CA55}", "accent4"),
    ("{5FD0F851-EC5A-4D38-B0AD-8093EC10F338}", "accent5"),
    ("{68D230F3-CF80-4859-8CE7-A43EE81993B5}", "accent6"),
    ("{9D7B26C5-4107-4FEC-AEDC-1716B250A1EF}", "dk1"),
];

const LIGHT_STYLE_1_BAND_ALPHA: u8 = 51; // 20% = OOXML alpha 20000

fn light_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

struct MinorFonts {
    latin: String,
    ea: String,
}

fn minor_fonts(pkg: &Package) -> MinorFonts {
    let mut fonts = MinorFonts {
        latin: "Calibri".to_string(),
        ea: "微软雅黑".to_string(),
    };
    let Ok(bytes) = pkg.get("/ppt/theme/theme1.xml") else {
        return fonts;
    };
    let Ok(doc) = crate::xml::parse(bytes) else {
        return fonts;
    };
    let Some(minor) = doc
        .root
        .child_by_local("themeElements")
        .and_then(|el| el.child_by_local("fontScheme"))
        .and_then(|el| el.child_by_local("minorFont"))
    else {
        return fonts;
    };
    if let Some(name) = named_typeface(minor, "latin") {
        fonts.latin = name;
    }
    if let Some(name) = named_typeface(minor, "ea") {
        fonts.ea = name;
    }
    fonts
}

fn named_typeface(parent: &Element, slot: &str) -> Option<String> {
    let name = parent
        .child_by_local(slot)?
        .attr("typeface")?
        .trim()
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[derive(Clone, Copy)]
struct MediumStyle2Look {
    first_row: bool,
    band_row: bool,
    first_col: bool,
    last_row: bool,
    last_col: bool,
    band_col: bool,
}

fn medium_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style2_scheme)
}

fn medium_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style1_scheme)
}

fn medium_style4_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style4_scheme)
}

fn dark_style2_known_id(id: &str) -> Option<&'static str> {
    dark_style2_scheme(id).map(|_| "dk2")
}

fn dark_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, dark_style2_known_id)
}

fn light_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style1_scheme)
}

fn light_style2_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style2_scheme)
}

fn light_style3_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, light_style3_scheme)
}

fn medium_style3_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, medium_style3_scheme)
}

fn dark_style1_look(tbl: &Element) -> Option<MediumStyle2Look> {
    table_style_look(tbl, dark_style1_scheme)
}

fn table_style_look(
    tbl: &Element,
    scheme: fn(&str) -> Option<&'static str>,
) -> Option<MediumStyle2Look> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    let _ = scheme(&id)?;
    Some(MediumStyle2Look {
        first_row: matches!(pr.attr("firstRow"), Some("1" | "true")),
        band_row: matches!(pr.attr("bandRow"), Some("1" | "true")),
        first_col: matches!(pr.attr("firstCol"), Some("1" | "true")),
        last_row: matches!(pr.attr("lastRow"), Some("1" | "true")),
        last_col: matches!(pr.attr("lastCol"), Some("1" | "true")),
        band_col: matches!(pr.attr("bandCol"), Some("1" | "true")),
    })
}

fn theme_scheme_color(pkg: &Package, name: &str) -> Option<[u8; 3]> {
    let bytes = pkg.get("/ppt/theme/theme1.xml").ok()?;
    let doc = crate::xml::parse(bytes).ok()?;
    theme_color(&doc.root, name)
}

fn theme_accent1(pkg: &Package) -> Option<[u8; 3]> {
    theme_scheme_color(pkg, "accent1")
}

fn medium_style2_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style2_scheme(&id)?)
}
fn medium_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style1_scheme(&id)?)
}

fn medium_style4_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    theme_scheme_color(pkg, medium_style4_scheme(&id)?)
}

fn dark_style2_colors(pkg: &Package, tbl: &Element) -> Option<DarkStyle2Colors> {
    let id = tbl
        .child_by_local("tblPr")?
        .child_by_local("tableStyleId")?
        .text_content();
    let (header_slot, body_slot) = dark_style2_scheme(&id)?;
    Some(DarkStyle2Colors {
        header: theme_scheme_color(pkg, header_slot)?,
        body: theme_scheme_color(pkg, body_slot)?,
        bar: theme_scheme_color(pkg, "dk1")?,
    })
}

fn light_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style1_scheme(&id)?)
}

/// Light Style 2：官方 firstRow+bandRow 表头填主题槽本色，正文即使打开 bandRow 也不填色。
/// 无单元格显式边线时，网格复用已有 2px、50% 主题槽路径，拓扑与 Medium Style 1 相同：
/// 外框和全部横线，不画竖向内线。表头在 run 没写字色时用白色。
/// firstRow=0 / bandRow=0、firstCol / lastRow / lastCol / bandCol 不发明。
const LIGHT_STYLE_2_SCHEMES: &[(&str, &str)] = &[
    ("{69012ECD-51FC-41F1-AA8D-1B2483CD663E}", "accent1"),
    ("{72833802-FEF1-4C79-8D5D-14CF1EAF98D9}", "accent2"),
    ("{F2DE63D5-997A-4646-A377-4702673A728D}", "accent3"),
    ("{17292A2E-F333-43FB-9621-5CBBE7FDCDCB}", "accent4"),
    ("{5A111915-BE36-4E01-A7E5-04B1672EAD32}", "accent5"),
    ("{912C8C85-51F0-491E-9774-3900AFEF0FD7}", "accent6"),
    ("{7E9639D4-E3E2-4D34-9284-5A2195B3D0D7}", "dk1"),
];

fn light_style2_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_2_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn light_style2_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style2_scheme(&id)?)
}

/// Light Style 3：官方 firstRow+bandRow 填色与 Light Style 1 相同（表头不填，偶数正文行 20% 叠色）。
/// 网格复用已有 2px、50% 主题槽完整横竖路径；另在表头底边以格线为中线画 2 像素主题槽本色实条，
/// 覆盖该处原 50% 网格。表头字色仍黑。firstRow=0 / bandRow=0 以及其它旗标不发明。
const LIGHT_STYLE_3_SCHEMES: &[(&str, &str)] = &[
    ("{BC89EF96-8CEA-46FF-86C4-4CE0E7609802}", "accent1"),
    ("{5DA37D80-6434-44D0-A028-1B22A696006F}", "accent2"),
    ("{8799B23B-EC83-4686-B30A-512413B5E67A}", "accent3"),
    ("{ED083AE6-46FA-4A59-8FB0-9F97EB10719F}", "accent4"),
    ("{BDBED569-4797-4DF1-A0F4-6AAB3CD982D8}", "accent5"),
    ("{E8B1032C-EA38-4F05-BA0D-38AFFFC7BED3}", "accent6"),
    ("{616DA210-FB5B-4158-B5E0-FEB733F419BA}", "dk1"),
];

fn light_style3_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    LIGHT_STYLE_3_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn light_style3_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, light_style3_scheme(&id)?)
}

fn srgb8_to_linear(c: u8) -> f64 {
    let u = f64::from(c) / 255.0;
    if u <= 0.04045 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb8(u: f64) -> u8 {
    let u = u.clamp(0.0, 1.0);
    let v = if u <= 0.0031308 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// 把颜色在线性 sRGB（IEC 61966-2-1）里向白做 tint。
/// 官方多样本把本样式 band 锁成 60% / 80%，不是通道线性 tint_rgb。
fn tint_toward_white_linear_srgb(rgb: [u8; 3], t: f64) -> [u8; 3] {
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * (1.0 - t) + t))
}

fn shade_toward_black_linear_srgb(rgb: [u8; 3], t: f64) -> [u8; 3] {
    rgb.map(|c| linear_to_srgb8(srgb8_to_linear(c) * (1.0 - t)))
}

const MEDIUM_STYLE2_BAND1_TINT: f64 = 0.60;
const MEDIUM_STYLE2_BAND2_TINT: f64 = 0.80;
const MEDIUM_STYLE2_HEADER_BAR_PX: i32 = 2;

fn style_body_band1(look: MediumStyle2Look, row_index: usize, col_index: usize) -> Option<bool> {
    // Official PowerPoint 16: band1 is the even body row and/or even column.
    // When both bandRow and bandCol are on, a cell is band1 if either strip
    // says so (OR). Official does not paint a third blended intersection color.
    let row_band1 = if look.band_row {
        let body = if look.first_row {
            row_index.checked_sub(1)?
        } else {
            row_index
        };
        Some(body % 2 == 0)
    } else {
        None
    };
    let col_band1 = if look.band_col {
        Some(col_index.is_multiple_of(2))
    } else {
        None
    };
    match (row_band1, col_band1) {
        (Some(row), Some(col)) => Some(row || col),
        (Some(row), None) => Some(row),
        (None, Some(col)) => Some(col),
        (None, None) => None,
    }
}

fn medium_style2_cell_fill(
    style: Option<MediumStyle2Look>,
    accent1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent1?;
    if look.first_row && row_index == 0 {
        return Some(accent);
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return Some(accent);
    }
    if look.first_col && col_index == 0 {
        return Some(accent);
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return Some(accent);
    }
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        let t = if even {
            MEDIUM_STYLE2_BAND1_TINT
        } else {
            MEDIUM_STYLE2_BAND2_TINT
        };
        return Some(tint_toward_white_linear_srgb(accent, t));
    }
    None
}

const MEDIUM_STYLE1_BAND_TINT: f64 = 0.80;

fn medium_style1_band_color(accent: [u8; 3], even: bool) -> [u8; 3] {
    if even {
        tint_toward_white_linear_srgb(accent, MEDIUM_STYLE1_BAND_TINT)
    } else {
        [255, 255, 255]
    }
}

fn medium_style1_cell_fill(
    style: Option<MediumStyle2Look>,
    accent: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent?;
    if look.first_row && row_index == 0 {
        return Some(accent);
    }
    // 官方 firstCol / lastRow / lastCol 不把格子改成主题色。
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        return Some(medium_style1_band_color(accent, even));
    }
    if look.first_row {
        // firstRow 开、带色关：正文为白。
        return Some([255, 255, 255]);
    }
    None
}

fn medium_style1_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && row_index == 0)
}

fn medium_style1_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    // 表头已经走浅色加粗，这里只给 firstCol / lastCol / lastRow 的非表头格子加粗、不改字色。
    if look.first_row && row_index == 0 {
        return false;
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return true;
    }
    if look.first_col && col_index == 0 {
        return true;
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return true;
    }
    false
}

fn medium_style4_cell_fill(
    style: Option<MediumStyle2Look>,
    accent: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let accent = accent?;
    // Official PowerPoint 16: wholeTbl / firstRow are the 80% linear-sRGB tint;
    // band1H / band1V are the 60% tint. firstRow covers row 0; bandRow starts
    // after the header, or at row 0 when firstRow is off. bandCol without
    // bandRow uses the same 60%/80% on even/odd columns. Both band flags on
    // use OR of the two band1 strips, not a third blended color.
    if look.first_row && row_index == 0 {
        return Some(tint_toward_white_linear_srgb(
            accent,
            MEDIUM_STYLE2_BAND2_TINT,
        ));
    }
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        let t = if even {
            MEDIUM_STYLE2_BAND1_TINT
        } else {
            MEDIUM_STYLE2_BAND2_TINT
        };
        return Some(tint_toward_white_linear_srgb(accent, t));
    }
    Some(tint_toward_white_linear_srgb(
        accent,
        MEDIUM_STYLE2_BAND2_TINT,
    ))
}

fn dark_style2_band_color(accent: [u8; 3], even: bool) -> [u8; 3] {
    let t = if even {
        MEDIUM_STYLE2_BAND1_TINT
    } else {
        MEDIUM_STYLE2_BAND2_TINT
    };
    tint_toward_white_linear_srgb(accent, t)
}

fn dark_style2_cell_fill(
    style: Option<MediumStyle2Look>,
    colors: Option<DarkStyle2Colors>,
    row_index: usize,
    col_index: usize,
    _row_count: usize,
    _col_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let colors = colors?;
    if look.first_row && row_index == 0 {
        return Some(colors.header);
    }
    // firstCol / lastRow / lastCol 不改填色。末行顶边黑条另画，且 Accent 变体仍用 dk1。
    if let Some(even) = style_body_band1(look, row_index, col_index) {
        return Some(dark_style2_band_color(colors.body, even));
    }
    if look.first_row {
        // firstRow 开、带色关：正文为 80% tint。
        return Some(tint_toward_white_linear_srgb(
            colors.body,
            MEDIUM_STYLE2_BAND2_TINT,
        ));
    }
    None
}

fn dark_style2_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && row_index == 0)
}

fn dark_style2_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    medium_style1_emphasis_bold(style, row_index, col_index, row_count, col_count)
}

fn light_style1_band_cell(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    // 只锁定 firstRow+bandRow：表头不填，正文从首行之后起算，偶数行 20% 叠色。
    // 同时打开 bandCol 时，偶数列同样叠色（与 band1 行做 OR），不发明第三种混色。
    if !(look.first_row && look.band_row) {
        return false;
    }
    style_body_band1(look, row_index, col_index).unwrap_or(false)
}

fn light_style_last_row_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    row_count: usize,
) -> bool {
    // Official lastRow letters stay black and are bold. firstCol bold-only
    // was not official-exported with letters; do not invent a side fill or
    // a firstCol text path here.
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && look.last_row
            && row_count > 0
            && row_index + 1 == row_count
    })
}

fn light_style2_header_cell(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    // 只锁定 firstRow+bandRow：表头填主题槽本色，不发明其它旗标下的填色。
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn light_style2_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    light_style2_header_cell(style, row_index)
}

/// Medium Style 3：官方 firstRow+bandRow 表头填主题槽本色；正文偶数行固定为 dk1 的
/// 80% 线性 sRGB tint，奇数行为白，不随 Accent 变体改成主题槽带。没有竖线和正文内横线。
/// 上下外框和表头底边各画 2 像素实心 dk1 条（以格线为中线）。表头用白色字。
/// 不发明条带外侧那一像素抗锯齿或 50% 边。打开 lastRow 时末行仍白并加固定 dk1 双线；
/// 打开 firstCol 或 lastCol 时正文侧列改为主题槽本色。同时打开侧列与 lastRow 时，
/// 官方末行交格仍走 lastRow 白底，不改成侧列主题槽填色。firstRow=0 / bandRow=0 不发明。
const MEDIUM_STYLE_3_SCHEMES: &[(&str, &str)] = &[
    ("{6E25E649-3F16-4E02-A733-19D2CDBF48F0}", "accent1"),
    ("{85BE263C-DBD7-4A20-BB59-AAB30ACAA65A}", "accent2"),
    ("{EB344D84-9AFB-497E-A393-DC336BA19D2E}", "accent3"),
    ("{EB9631B5-78F2-41C9-869B-9F39066F8104}", "accent4"),
    ("{74C1A8A3-306A-4EB7-A6B1-4F7E0EB9C5D6}", "accent5"),
    ("{2A488322-F2BA-4B5B-9748-0D474271808F}", "accent6"),
    ("{8EC20E35-A176-4012-BC5E-935CFFF8708E}", "dk1"),
];

fn medium_style3_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    MEDIUM_STYLE_3_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn medium_style3_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, medium_style3_scheme(&id)?)
}

fn medium_style3_cell_fill(
    style: Option<MediumStyle2Look>,
    header: Option<[u8; 3]>,
    dk1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    col_count: usize,
    row_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let header = header?;
    let dk1 = dk1?;
    if !(look.first_row && look.band_row) {
        return None;
    }
    if row_index == 0 {
        return Some(header);
    }
    // Official lastRow fill is lt1 (already the odd-body color). When firstCol
    // or lastCol is also on, official lastRow fill still wins the corner; do not
    // paint the header-slot side fill on the last row.
    let last = look.last_row && row_count > 0 && row_index + 1 == row_count;
    if !last {
        let side = (look.first_col && col_index == 0)
            || (look.last_col && col_count > 0 && col_index + 1 == col_count);
        if side {
            return Some(header);
        }
    }
    match style_body_band1(look, row_index, col_index) {
        Some(true) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND2_TINT)),
        Some(false) => Some([255, 255, 255]),
        None => None,
    }
}

fn medium_style3_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn medium_style3_side_text(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && row_index > 0
            && !(look.last_row && row_count > 0 && row_index + 1 == row_count)
            && ((look.first_col && col_index == 0)
                || (look.last_col && col_count > 0 && col_index + 1 == col_count))
    })
}

fn medium_style3_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && ((look.last_row && row_count > 0 && row_index + 1 == row_count)
                || (row_index > 0
                    && !(look.last_row && row_count > 0 && row_index + 1 == row_count)
                    && ((look.first_col && col_index == 0)
                        || (look.last_col && col_count > 0 && col_index + 1 == col_count))))
    })
}

fn paint_medium_style3_dk1_bars(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    // 官方上下外框和表头底边都以格线为中线画 2 像素实心 dk1 条。不发明外侧抗锯齿。
    if ys.len() < 2 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let last = ys.len() - 1;
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[0] - unit,
        0,
        unit * 2,
        grid,
        color,
    );
    if ys.len() >= 3 {
        paint_medium_style1_h_line(
            rgb,
            width,
            height,
            xs,
            ys[1] - unit,
            1,
            unit * 2,
            grid,
            color,
        );
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[last] - unit,
        last,
        unit * 2,
        grid,
        color,
    );
}

/// Dark Style 1：官方 firstRow+bandRow 表头始终填 dk1。底样式正文带是 dk1 的 60%/80%
/// 线性 sRGB tint；Accent 变体正文偶数行把对应 accent 向黑做 40% 线性 sRGB shade，
/// 奇数行填 accent 本色。没有竖线和正文内横线。表头底边以格线为中线画 2 像素实心白条，
/// 不是 Medium Style 2 的 4 像素白条。不发明条带外侧那一像素抗锯齿或 50% 边。
/// 表头加粗并用白色；正文未写 run 填色时也用白色，不加粗。
/// 同时打开 bandCol 时按已有带1 行或列的 OR 填色，不发明第三种混色。
/// 打开 lastRow 时末行填 dk1 的 40% 线性 sRGB tint（底样式）或 accent 的 60%
/// 线性 sRGB shade（Accent，对应 dml shade 40000），字仍白并加粗；末行顶边
/// 以格线为中线画 2 像素实心白条，不发明外侧抗锯齿。
/// firstRow=0 / bandRow=0 不发明。同时打开 firstCol/lastCol 与 lastRow 时，
/// 末行填色仍走 lastRow，内侧白条只画到末行顶边白条，不穿过末行格子。
const DARK_STYLE_1_SCHEMES: &[(&str, &str)] = &[
    ("{125E5076-3810-47DD-B79F-674D7AD40C01}", "accent1"),
    ("{37CE84F3-28C3-443E-9E96-99CF82512B78}", "accent2"),
    ("{D03447BB-5D67-496B-8E87-E561075AD55C}", "accent3"),
    ("{E929F9F4-4A8F-4326-A1B4-22849713DDAB}", "accent4"),
    ("{8FD4443E-F989-4FC4-A0C8-D5A2AF1F390B}", "accent5"),
    ("{AF606853-7671-496A-8E4F-DF71F8EC918B}", "accent6"),
    ("{E8034E78-7F5D-4C2E-B375-FC64B27BC917}", "dk1"),
];

const DARK_STYLE_1_BAND_SHADE: f64 = 0.40;
/// Official lastRow accent fill is dml shade 40000, mapped like tint:
/// physical = 1.0 - (dml / 100000) = 0.60.
const DARK_STYLE_1_LAST_ROW_SHADE: f64 = 0.60;

fn dark_style1_scheme(id: &str) -> Option<&'static str> {
    let id = id.trim();
    DARK_STYLE_1_SCHEMES
        .iter()
        .find(|(guid, _)| guid.eq_ignore_ascii_case(id))
        .map(|(_, slot)| *slot)
}

fn dark_style1_accent_color(pkg: &Package, tbl: &Element) -> Option<[u8; 3]> {
    let pr = tbl.child_by_local("tblPr")?;
    let id = pr.child_by_local("tableStyleId")?.text_content();
    theme_scheme_color(pkg, dark_style1_scheme(&id)?)
}

fn dark_style1_cell_fill(
    style: Option<MediumStyle2Look>,
    slot: Option<[u8; 3]>,
    dk1: Option<[u8; 3]>,
    row_index: usize,
    col_index: usize,
    col_count: usize,
    row_count: usize,
) -> Option<[u8; 3]> {
    let look = style?;
    let slot = slot?;
    let dk1 = dk1?;
    if !(look.first_row && look.band_row) {
        return None;
    }
    if row_index == 0 {
        return Some(dk1);
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return if slot != dk1 {
            Some(shade_toward_black_linear_srgb(
                slot,
                DARK_STYLE_1_LAST_ROW_SHADE,
            ))
        } else {
            Some(tint_toward_white_linear_srgb(dk1, DARK_STYLE_1_BAND_SHADE))
        };
    }
    let side = (look.first_col && col_index == 0)
        || (look.last_col && col_count > 0 && col_index + 1 == col_count);
    if side {
        return if slot != dk1 {
            Some(shade_toward_black_linear_srgb(
                slot,
                DARK_STYLE_1_BAND_SHADE,
            ))
        } else {
            Some(tint_toward_white_linear_srgb(dk1, DARK_STYLE_1_BAND_SHADE))
        };
    }
    match style_body_band1(look, row_index, col_index) {
        Some(true) if slot != dk1 => Some(shade_toward_black_linear_srgb(
            slot,
            DARK_STYLE_1_BAND_SHADE,
        )),
        Some(false) if slot != dk1 => Some(slot),
        Some(true) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND1_TINT)),
        Some(false) => Some(tint_toward_white_linear_srgb(dk1, MEDIUM_STYLE2_BAND2_TINT)),
        None => None,
    }
}

fn dark_style1_header_text(style: Option<MediumStyle2Look>, row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row && row_index == 0)
}

fn dark_style1_light_text(style: Option<MediumStyle2Look>, _row_index: usize) -> bool {
    style.is_some_and(|look| look.first_row && look.band_row)
}

fn dark_style1_emphasis_bold(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    row_count: usize,
) -> bool {
    style.is_some_and(|look| {
        look.first_row
            && look.band_row
            && look.last_row
            && row_count > 0
            && row_index + 1 == row_count
    })
}

fn paint_dark_style1_white_h_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    edge_index: usize,
) {
    // 官方沿表头底边或末行顶边以格线为中线画 2 像素实心白条。不发明外侧抗锯齿或 50% 边。
    if edge_index == 0 || edge_index + 1 >= ys.len() || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[edge_index] - unit,
        edge_index,
        unit * 2,
        grid,
        WHITE,
    );
}

fn paint_dark_style1_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    paint_dark_style1_white_h_bar(rgb, width, height, xs, ys, dpi, grid, 1);
}

fn paint_dark_style1_inner_col_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    edge_index: usize,
    last_row: bool,
) {
    // 官方沿首列右侧或末列左侧格线，以格线为中线画 2 像素实心白条。
    // 从表头底边白条画到表底，不穿过表头格子。打开 lastRow 时只画到末行顶边白条，
    // 不穿过末行格子。不发明外侧抗锯齿。
    if ys.len() < 3 || edge_index == 0 || edge_index + 1 >= xs.len() {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let x = xs[edge_index] - unit;
    let rows = if last_row {
        ys.len().saturating_sub(2)
    } else {
        ys.len() - 1
    };
    let mut i = 1usize;
    while i < rows {
        if merge_covers_vertical_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < rows && !merge_covers_vertical_edge(grid, i, edge_index) {
            i += 1;
        }
        let y0 = if start == 1 { ys[1] - unit } else { ys[start] };
        let y1 = ys[i];
        fill_rect(rgb, width, height, x, y0, unit * 2, y1 - y0, WHITE);
    }
}

fn paint_light_style3_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    // 官方沿表头底边以格线为中线画 2 像素主题槽本色实条，覆盖该处 50% 网格。
    // 不发明格线外侧那一像素抗锯齿。
    if ys.len() < 3 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        ys[1] - unit,
        1,
        unit * 2,
        grid,
        color,
    );
}

fn paint_light_style1_grid(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    color: [u8; 3],
    first_row: bool,
    last_row: bool,
) {
    // 官方只画上下外框横线和（firstRow 打开时）表头底边横线，竖线及其它内横线都不画。
    // 打开 lastRow 时，末行顶边也走同一条 2 像素 50% 横线（以格线为中线）。
    let vertical_runs = vec![Vec::new(); xs.len()];
    let mut horizontal_runs = default_grid_horizontal_runs(grid, xs, ys.len());
    let last = horizontal_runs.len().saturating_sub(1);
    for (i, runs) in horizontal_runs.iter_mut().enumerate() {
        let keep_outer = i == 0 || i == last;
        let keep_header_bottom = first_row && i == 1;
        let keep_last_row_top = first_row && last_row && last >= 2 && i == last - 1;
        if !keep_outer && !keep_header_bottom && !keep_last_row_top {
            *runs = Vec::new();
        }
    }
    paint_default_table_grid(
        rgb,
        width,
        height,
        xs,
        ys,
        dpi,
        &vertical_runs,
        &horizontal_runs,
        color,
        false,
    );
}

fn paint_medium_style2_header_bottom_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    if ys.len() < 2 {
        return;
    }
    paint_medium_style2_h_bar(rgb, width, height, xs, ys[1], 1, dpi, grid);
}

fn paint_medium_style2_last_row_top_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    // 至少两行才有“末行顶边”（与表头顶边不是同一条线）。
    if ys.len() < 3 {
        return;
    }
    let edge_index = ys.len() - 2;
    paint_medium_style2_h_bar(
        rgb,
        width,
        height,
        xs,
        ys[edge_index],
        edge_index,
        dpi,
        grid,
    );
}

fn paint_medium_style2_h_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    edge: i32,
    edge_index: usize,
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
) {
    if xs.len() < 2 {
        return;
    }
    let bar = dpi.px96_to_px_native(MEDIUM_STYLE2_HEADER_BAR_PX);
    let cols = xs.len() - 1;
    let mut i = 0usize;
    while i < cols {
        if merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < cols && !merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
        }
        let x0 = xs[start];
        let x1 = xs[i];
        fill_rect(rgb, width, height, x0, edge - bar, x1 - x0, bar * 2, WHITE);
    }
}

fn paint_medium_style1_last_row_top_bar(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    ys: &[i32],
    dpi: RenderDpi,
    grid: &TableGrid<'_>,
    accent: [u8; 3],
) {
    // 官方 Medium Style 1 打开 lastRow 时，末行顶边以格线为中线画两条 1 像素主题槽本色实线，
    // 中间 2 像素空隙露出已有填色。不是 Medium Style 2 白条，也不是表格显式复合线的交叉转角。
    // Dark Style 2 末行顶边复用这条路径，颜色固定为 dk1。
    if ys.len() < 3 || xs.len() < 2 {
        return;
    }
    let unit = dpi.px96_to_px_native(1);
    if unit <= 0 {
        return;
    }
    let edge_index = ys.len() - 2;
    let edge = ys[edge_index];
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        edge - unit * 2,
        edge_index,
        unit,
        grid,
        accent,
    );
    paint_medium_style1_h_line(
        rgb,
        width,
        height,
        xs,
        edge + unit,
        edge_index,
        unit,
        grid,
        accent,
    );
}

fn paint_medium_style1_h_line(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    xs: &[i32],
    y: i32,
    edge_index: usize,
    thickness: i32,
    grid: &TableGrid<'_>,
    color: [u8; 3],
) {
    if xs.len() < 2 || thickness <= 0 {
        return;
    }
    let cols = xs.len() - 1;
    let mut i = 0usize;
    while i < cols {
        if merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < cols && !merge_covers_horizontal_edge(grid, i, edge_index) {
            i += 1;
        }
        let x0 = xs[start];
        let x1 = xs[i];
        fill_rect(rgb, width, height, x0, y, x1 - x0, thickness, color);
    }
}

fn medium_style2_accent_text(
    style: Option<MediumStyle2Look>,
    row_index: usize,
    col_index: usize,
    row_count: usize,
    col_count: usize,
) -> bool {
    let Some(look) = style else {
        return false;
    };
    if look.first_row && row_index == 0 {
        return true;
    }
    if look.last_row && row_count > 0 && row_index + 1 == row_count {
        return true;
    }
    if look.first_col && col_index == 0 {
        return true;
    }
    if look.last_col && col_count > 0 && col_index + 1 == col_count {
        return true;
    }
    false
}

#[cfg(test)]
fn header_is_bold_light(tbl: &Element) -> bool {
    let Some(pr) = tbl.child_by_local("tblPr") else {
        return false;
    };
    let first = matches!(pr.attr("firstRow"), Some("1" | "true"));
    if !first {
        return false;
    }
    pr.child_by_local("tableStyleId")
        .map(|el| el.text_content())
        .is_some_and(|id| medium_style2_scheme(&id) == Some("accent1"))
}

fn paint_cell_text(
    pkg: &Package,
    part: &str,
    tc: &Element,
    fonts: &MinorFonts,
    header: bool,
    emphasis_bold: bool,
    light_text: bool,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) {
    let Some(tx) = tc.child_by_local("txBody") else {
        return;
    };
    let pr = tc.child_by_local("tcPr");
    let inset = |name: &str, default: i64| {
        pr.and_then(|el| el.attr(name))
            .and_then(|raw| raw.parse().ok())
            .map(|v| emu_px(v, dpi))
            .unwrap_or_else(|| emu_px(default, dpi))
    };
    let left = x + inset("marL", 91_440);
    let top = y + inset("marT", 45_720);
    let right = x + w - inset("marR", 91_440);
    let bottom = y + h - inset("marB", 45_720);
    let anchor = pr.and_then(|el| el.attr("anchor")).unwrap_or("t");
    let mut lines = Vec::new();
    for para in tx.element_children().filter(|el| el.local_name() == "p") {
        lines.extend(cell_lines(
            pkg,
            part,
            para,
            fonts,
            header,
            emphasis_bold,
            light_text,
            dpi,
        ));
    }
    paint_text_block(
        &lines, left, top, right, bottom, anchor, false, rgb, width, height,
    );
}

fn cell_lines(
    pkg: &Package,
    part: &str,
    para: &Element,
    fonts: &MinorFonts,
    header: bool,
    emphasis_bold: bool,
    light_text: bool,
    dpi: RenderDpi,
) -> Vec<TextLine> {
    let rpr = run_rpr(para);
    para_lines(pkg, part, para, dpi, None, None, false)
        .into_iter()
        .map(|mut line| {
            if line.latin.is_empty() {
                line.latin.clone_from(&fonts.latin);
            }
            if line.ea.is_empty() {
                line.ea.clone_from(&fonts.ea);
            }
            if (header || emphasis_bold) && rpr.and_then(|el| el.attr("b")).is_none() {
                line.bold = true;
            }
            if (header || light_text) && rpr.and_then(|el| el.child_by_local("solidFill")).is_none()
            {
                line.color = [255, 255, 255];
            }
            line
        })
        .collect()
}

#[cfg(test)]
fn cell_line(
    pkg: &Package,
    part: &str,
    para: &Element,
    fonts: &MinorFonts,
    header: bool,
    dpi: RenderDpi,
) -> Option<TextLine> {
    cell_lines(pkg, part, para, fonts, header, false, false, dpi)
        .into_iter()
        .next()
}

fn run_rpr(para: &Element) -> Option<&Element> {
    para.element_children()
        .find(|el| el.local_name() == "r" && el.child_by_local("t").is_some())?
        .child_by_local("rPr")
}

fn paint_tx(
    pkg: &Package,
    part: &str,
    sp: &Element,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) {
    let Some(tx) = sp.child_by_local("txBody") else {
        return;
    };
    let body = tx.child_by_local("bodyPr");
    let inset = |name: &str, default: i64| {
        body.and_then(|el| el.attr(name))
            .and_then(|raw| raw.parse().ok())
            .map(|v| emu_px(v, dpi))
            .unwrap_or_else(|| emu_px(default, dpi))
    };
    let left = x + inset("lIns", 91_440);
    let top = y + inset("tIns", 45_720);
    let right = x + w - inset("rIns", 91_440);
    let bottom = y + h - inset("bIns", 45_720);
    let inner_w = right - left;
    let inner_h = bottom - top;
    if inner_w <= 0 || inner_h <= 0 {
        return;
    }
    let anchor = body.and_then(|el| el.attr("anchor")).unwrap_or("t");
    let wrap_none = body.and_then(|el| el.attr("wrap")) == Some("none");
    let default_color = style_font_rgba(pkg, part, sp);
    let mut lines: Vec<TextLine> = Vec::new();
    let paras: Vec<&Element> = tx
        .element_children()
        .filter(|el| el.local_name() == "p")
        .collect();
    let allow_autonum = paras.len() == 1;
    for para in paras {
        lines.extend(para_lines(
            pkg,
            part,
            para,
            dpi,
            default_color,
            tx.child_by_local("lstStyle"),
            allow_autonum,
        ));
    }
    paint_text_block(
        &lines, left, top, right, bottom, anchor, wrap_none, rgb, width, height,
    );
}

fn paint_text_block(
    lines: &[TextLine],
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    anchor: &str,
    wrap_none: bool,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    if lines.is_empty() {
        return;
    }
    let inner_w = right - left;
    let inner_h = bottom - top;
    if inner_w <= 0 || inner_h <= 0 {
        return;
    }
    let heights: Vec<f64> = lines.iter().map(line_em).collect();
    let block: f64 = heights.iter().sum();
    let mut cursor_y = match anchor {
        "ctr" => f64::from(top) + (f64::from(inner_h) - block) / 2.0,
        "b" => f64::from(bottom) - block,
        _ => f64::from(top),
    };
    for (line, em) in lines.iter().zip(heights) {
        if em <= 0.0 && line.space_before <= 0.0 && line.space_after <= 0.0 {
            continue;
        }
        cursor_y += line.space_before;
        let line_left = f64::from(left) + line.margin_left;
        let line_w = (f64::from(right) - line_left).max(0.0);
        // Official hanging typo: the first line is clamped so it does not
        // start left of the text-box inset. With a negative indent and no
        // marL, official is typo-identical to flush.
        let first_x = (line_left + line.first_indent).max(f64::from(left));
        let left_align = line.align != "ctr" && line.align != "r";
        // Official buChar + hanging is not typo-prepend: the bullet is at
        // the hang origin and the body is at marL, typo-identical to the
        // same body with only that marL (including wrap).
        let hang_bullet = left_align && !line.hang_bullet.is_empty() && first_x + 0.5 < line_left;
        let first_w = if hang_bullet || !left_align {
            line_w
        } else {
            (f64::from(right) - first_x).max(0.0)
        };
        let wrapped = if wrap_none {
            vec![line.text.clone()]
        } else if (first_w - line_w).abs() < 0.01 {
            wrap_text(&line.text, line_w.max(1.0), |piece| {
                piece_width(line, piece)
            })
        } else {
            wrap_text_first(&line.text, first_w.max(1.0), line_w.max(1.0), |piece| {
                piece_width(line, piece)
            })
        };
        for (index, piece) in wrapped.iter().enumerate() {
            if index > 0 {
                cursor_y += em;
            }
            let tw = piece_width(line, piece);
            let indent = if index == 0 { first_x - line_left } else { 0.0 };
            let cursor_x = match line.align.as_str() {
                "ctr" => line_left + indent + (line_w - indent - tw) / 2.0,
                "r" => f64::from(right) - tw,
                _ if hang_bullet => line_left,
                _ => line_left + indent,
            };
            let mut line_ascent = typo_line_ascent(line, piece);
            if index == 0 && hang_bullet {
                line_ascent = line_ascent.max(typo_line_ascent(line, &line.hang_bullet));
                paint_line_text(
                    line,
                    &line.hang_bullet,
                    first_x,
                    cursor_y,
                    line_ascent,
                    rgb,
                    width,
                    height,
                );
            }
            paint_line_text(
                line,
                piece,
                cursor_x,
                cursor_y,
                line_ascent,
                rgb,
                width,
                height,
            );
        }
        cursor_y += em;
        cursor_y += line.space_after;
    }
}

struct TextLine {
    text: String,
    px: f32,
    bold: bool,
    italic: bool,
    color: [u8; 3],
    latin: String,
    ea: String,
    cs: String,
    sym: String,
    lang: String,
    align: String,
    space_before: f64,
    space_after: f64,
    margin_left: f64,
    first_indent: f64,
    hang_bullet: String,
    alpha: u8,
    spc_px: f64,
    small_cap_px: f32,
    small_cap: Vec<bool>,
    baseline_dy: f64,
}

fn roman_uc(n: u32) -> Option<String> {
    if !(1..=3999).contains(&n) {
        return None;
    }
    let vals = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut n = n;
    let mut out = String::new();
    for (v, s) in vals {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    Some(out)
}

fn format_bu_autonum(typ: &str, n: u32) -> Option<String> {
    // Official typo-prepend (no added space) on a short unwrapped single-para
    // text box: arabicPeriod "1.Hello", arabicPlain "1Hello", romanUcPeriod
    // "I.Hello"; startAt is that number. Other types and multi-para packing
    // were not typo-identical to those literals and are not invented.
    match typ {
        "arabicPeriod" => Some(format!("{n}.")),
        "arabicPlain" => Some(format!("{n}")),
        "romanUcPeriod" => Some(format!("{}.", roman_uc(n)?)),
        _ => None,
    }
}

fn ppr_has_bu_autonum(ppr: Option<&Element>) -> bool {
    ppr.is_some_and(|el| el.element_children().any(|c| c.local_name() == "buAutoNum"))
}

fn bu_autonum_prefix(ppr: Option<&Element>) -> Option<String> {
    let ppr = ppr?;
    let mut typ = None;
    let mut start = 1u32;
    let mut saw = false;
    for child in ppr.element_children() {
        match child.local_name() {
            "buAutoNum" => {
                if saw || child.element_children().next().is_some() {
                    return None;
                }
                saw = true;
                let mut typ_seen = false;
                let mut start_seen = false;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    match local {
                        "type" => {
                            if typ_seen || value.is_empty() {
                                return None;
                            }
                            typ_seen = true;
                            typ = Some(value.clone());
                        }
                        "startAt" => {
                            if start_seen {
                                return None;
                            }
                            start_seen = true;
                            start = value.parse().ok()?;
                            if start == 0 {
                                return None;
                            }
                        }
                        _ => return None,
                    }
                }
                typ.as_ref()?;
            }
            "buFont" => {
                if child.element_children().next().is_some() {
                    return None;
                }
                let mut typeface = None;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "typeface" || typeface.is_some() {
                        return None;
                    }
                    typeface = Some(value.as_str());
                }
                if typeface != Some("Calibri") {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if !saw {
        return None;
    }
    format_bu_autonum(typ.as_deref()?, start)
}

fn bullet_char_prefix(ppr: Option<&Element>) -> Option<String> {
    // Official buChar on a short unwrapped text-box Hello is typo-identical
    // to painting that one character immediately before the run text.
    // buFont typeface=Calibri was a no-op versus the run font.
    let ppr = ppr?;
    let mut ch = None;
    for child in ppr.element_children() {
        match child.local_name() {
            "buChar" => {
                if ch.is_some() || child.element_children().next().is_some() {
                    return None;
                }
                let Some(raw) = child.attr("char") else {
                    return None;
                };
                if raw.chars().count() != 1 {
                    return None;
                }
                for (name, _) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "char" {
                        return None;
                    }
                }
                ch = Some(raw.to_string());
            }
            "buFont" => {
                if child.element_children().next().is_some() {
                    return None;
                }
                let mut typeface = None;
                for (name, value) in child.attrs.iter() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if local != "typeface" || typeface.is_some() {
                        return None;
                    }
                    typeface = Some(value.as_str());
                }
                if typeface != Some("Calibri") {
                    return None;
                }
            }
            _ => return None,
        }
    }
    ch
}

fn typo_ppr_lvl(ppr: Option<&Element>) -> Option<u32> {
    match ppr.and_then(|el| el.attr("lvl")) {
        None => Some(0),
        Some(raw) => raw.parse().ok().filter(|&n| n <= 3),
    }
}

fn lst_lvl_ppr<'a>(lst: Option<&'a Element>, ppr: Option<&Element>) -> Option<&'a Element> {
    // Official typo: pPr lvl="n" uses lstStyle lvl{n+1}pPr. Measured n = 0..=3.
    let lvl = typo_ppr_lvl(ppr)?;
    lst.and_then(|el| el.child_by_local(&format!("lvl{}pPr", lvl + 1)))
}

fn lst_lvl_def_rpr<'a>(lst: Option<&'a Element>, ppr: Option<&Element>) -> Option<&'a Element> {
    lst_lvl_ppr(lst, ppr).and_then(|el| el.child_by_local("defRPr"))
}

fn typo_para_indent(ppr: Option<&Element>, lst: Option<&Element>, dpi: RenderDpi) -> (f64, f64) {
    let p_mar = ppr.and_then(|el| el.attr("marL"));
    let p_ind = ppr.and_then(|el| el.attr("indent"));
    let (mar, ind) = if p_mar.is_some() || p_ind.is_some() {
        // Explicit pPr attrs win, including marL="0" over the default
        // level indent.
        (
            p_mar.and_then(|raw| raw.parse().ok()).unwrap_or(0),
            p_ind.and_then(|raw| raw.parse().ok()).unwrap_or(0),
        )
    } else if let Some(lp) = lst_lvl_ppr(lst, ppr) {
        let l_mar = lp.attr("marL");
        let l_ind = lp.attr("indent");
        if l_mar.is_some() {
            // Official typo: lstStyle level marL, and indent when present
            // (half hanging), replaces the default n×0.5" indent. A level
            // pPr that only writes indent is unmeasured and is not inherited.
            (
                l_mar.and_then(|raw| raw.parse().ok()).unwrap_or(0),
                l_ind.and_then(|raw| raw.parse().ok()).unwrap_or(0),
            )
        } else {
            typo_default_lvl_indent(ppr)
        }
    } else {
        typo_default_lvl_indent(ppr)
    };
    let margin_left = emu_f(mar, dpi);
    let mut first_indent = emu_f(ind, dpi);
    // Official first line is clamped so it does not start left of the
    // text-box inset: negative indent alone is typo-identical to flush.
    if first_indent < -margin_left {
        first_indent = -margin_left;
    }
    (margin_left, first_indent)
}

fn typo_default_lvl_indent(ppr: Option<&Element>) -> (i64, i64) {
    // Official typo without an explicit marL/indent: pPr lvl="n" for
    // measured n=1,2,3 starts at n×0.5" (457200 emu), even with no lstStyle.
    match typo_ppr_lvl(ppr) {
        Some(lvl) if (1..=3).contains(&lvl) => (i64::from(lvl) * 457_200, 0),
        _ => (0, 0),
    }
}

fn para_lines(
    pkg: &Package,
    part: &str,
    para: &Element,
    dpi: RenderDpi,
    default_color: Option<([u8; 3], u8)>,
    lst: Option<&Element>,
    allow_autonum: bool,
) -> Vec<TextLine> {
    let ppr = para.child_by_local("pPr");
    let align = ppr
        .and_then(|el| el.attr("algn"))
        .unwrap_or("l")
        .to_string();
    let space_before = para_spc_px(ppr, "spcBef", dpi);
    let space_after = para_spc_px(ppr, "spcAft", dpi);
    let (margin_left, first_indent) = typo_para_indent(ppr, lst, dpi);
    let mut lines = Vec::new();
    // Official typo-prepend of buChar (no added space) on a short unwrapped
    // text-box line that is not hanging. Official buChar + hanging paints the
    // bullet at the hang origin and the body at marL, not typo-prepend.
    // Measured single-para buAutoNum is typo-prepended the same way as a
    // flush buChar; hanging autonum packing is not invented.
    let hanging = first_indent < 0.0;
    let hang_bullet = if hanging && !ppr_has_bu_autonum(ppr) {
        bullet_char_prefix(ppr).unwrap_or_default()
    } else {
        String::new()
    };
    let mut text = if !hang_bullet.is_empty() {
        String::new()
    } else if allow_autonum {
        bu_autonum_prefix(ppr)
            .or_else(|| bullet_char_prefix(ppr))
            .unwrap_or_default()
    } else if ppr_has_bu_autonum(ppr) {
        String::new()
    } else {
        bullet_char_prefix(ppr).unwrap_or_default()
    };
    let mut rpr: Option<&Element> = None;
    let mut flush = |text: &mut String, rpr: &mut Option<&Element>| {
        if text.trim().is_empty() {
            text.clear();
            *rpr = None;
            return;
        }
        lines.push(text_line(
            std::mem::take(text),
            rpr.take(),
            align.clone(),
            dpi,
            pkg,
            part,
            default_color,
            typo_def_rpr(ppr, lst),
        ));
    };
    for child in para.element_children() {
        match child.local_name() {
            "r" | "fld" => {
                if let Some(t) = child.child_by_local("t") {
                    if rpr.is_none() {
                        // Official pPr defRPr, then lstStyle lvl{n+1}pPr
                        // defRPr for measured pPr lvl="n" (n = 0..=3), is
                        // typo-identical to the same attributes on a:rPr
                        // when the run has no rPr. A partial run rPr still
                        // wins on attributes it writes, including explicit
                        // off values; missing sz, solidFill, latin, cap,
                        // baseline, spc, b, or i are filled from that same
                        // defRPr (official typo-identical to the completed
                        // rPr). Official lstStyle defPPr defRPr was a no-op
                        // and is not invented. Missing run ea is filled
                        // from that same defRPr (official typo-identical
                        // to the completed rPr). cs / sym remain unmeasured.
                        rpr = child
                            .child_by_local("rPr")
                            .or_else(|| ppr.and_then(|el| el.child_by_local("defRPr")))
                            .or_else(|| lst_lvl_def_rpr(lst, ppr));
                    }
                    text.push_str(&t.text_content());
                }
            }
            "br" => flush(&mut text, &mut rpr),
            _ => {}
        }
    }
    flush(&mut text, &mut rpr);
    if let Some(first) = lines.first_mut() {
        first.space_before = space_before;
        first.margin_left = margin_left;
        first.first_indent = first_indent;
        first.hang_bullet = hang_bullet;
    }
    if let Some(last) = lines.last_mut() {
        last.space_after = space_after;
        last.margin_left = margin_left;
    }
    for line in lines.iter_mut().skip(1) {
        line.margin_left = margin_left;
        line.first_indent = 0.0;
    }
    lines
}

#[cfg(test)]
fn para_line(pkg: &Package, part: &str, para: &Element, dpi: RenderDpi) -> Option<TextLine> {
    para_lines(pkg, part, para, dpi, None, None, false)
        .into_iter()
        .next()
}

fn typo_def_rpr<'a>(ppr: Option<&'a Element>, lst: Option<&'a Element>) -> Option<&'a Element> {
    ppr.and_then(|el| el.child_by_local("defRPr"))
        .or_else(|| lst_lvl_def_rpr(lst, ppr))
}

fn typo_rpr_attr<'a>(
    rpr: Option<&'a Element>,
    fallback: Option<&'a Element>,
    name: &str,
) -> Option<&'a str> {
    rpr.and_then(|el| el.attr(name))
        .or_else(|| fallback.and_then(|el| el.attr(name)))
}

fn typo_rpr_child<'a>(
    rpr: Option<&'a Element>,
    fallback: Option<&'a Element>,
    name: &str,
) -> Option<&'a Element> {
    rpr.and_then(|el| el.child_by_local(name))
        .or_else(|| fallback.and_then(|el| el.child_by_local(name)))
}

fn typo_typeface(rpr: Option<&Element>, fallback: Option<&Element>, slot: &str) -> String {
    let face = typeface(rpr, slot);
    if face.is_empty() {
        typeface(fallback, slot)
    } else {
        face
    }
}

fn text_line(
    text: String,
    rpr: Option<&Element>,
    align: String,
    dpi: RenderDpi,
    pkg: &Package,
    part: &str,
    default_color: Option<([u8; 3], u8)>,
    fallback: Option<&Element>,
) -> TextLine {
    // Official typo: missing run sz / solidFill / latin / cap / baseline /
    // spc / b / i / ea are filled from pPr defRPr or lstStyle lvl1pPr
    // defRPr (not defPPr). Present run attributes still win, including
    // explicit off values (b=0, i=0, cap=none, spc=0) and an explicit
    // run ea. Official typo of a short unwrapped 你好: no run rPr, or a
    // run rPr that omits ea, plus defRPr ea is typo-identical to the
    // same ea on a:rPr (微软雅黑 / 黑体). cs / sym remain unmeasured.
    let sz = typo_rpr_attr(rpr, fallback, "sz")
        .and_then(|raw| raw.parse::<f32>().ok())
        .unwrap_or(1800.0);
    let bold = typo_rpr_attr(rpr, fallback, "b").is_some_and(|v| v == "1" || v == "true");
    let italic = typo_rpr_attr(rpr, fallback, "i").is_some_and(|v| v == "1" || v == "true");
    let cap = typo_rpr_attr(rpr, fallback, "cap").unwrap_or("");
    let (color, alpha) = typo_rpr_child(rpr, fallback, "solidFill")
        .and_then(|fill| solid_fill_rgba(pkg, part, fill))
        .or(default_color)
        .unwrap_or(([0, 0, 0], 255));
    let sz_raw = typo_rpr_attr(rpr, fallback, "sz").unwrap_or("");
    // Official rPr spc (hundredths of a point) on a short unwrapped 18 pt
    // text-box Hello is typo-advance plus that spacing after each character
    // except the last. spc=0 is a no-op. Measured negative values down to
    // -300 match the same typo-advance. Official -600 already diverges, and
    // -1200 is typo-identical to -2400, so collapsing/inverted advances are
    // not invented.
    let spc_px = typo_rpr_attr(rpr, fallback, "spc")
        .and_then(|raw| raw.parse::<f64>().ok())
        .and_then(|val| {
            if val >= 0.0 {
                Some(val)
            } else if val >= -300.0
                && (sz_raw == "1800" || (sz_raw.is_empty() && (sz - 1800.0).abs() < f32::EPSILON))
            {
                Some(val)
            } else {
                None
            }
        })
        .map(|val| dpi.pt_to_px_font(val / 100.0))
        .unwrap_or(0.0);
    // Official cap=small on a short unwrapped Calibri text box at measured
    // sizes 11/14/18/24/36 pt (sz=1100/1400/1800/2400/3600): already-uppercase
    // ASCII stays the run size; lowercase ASCII becomes uppercase at 80% of
    // the run size on the run typo baseline. Wrap, non-ASCII, digits/punct,
    // other sizes, or combos are not invented.
    const MEASURED_SMALL_CAP_SZ: &[&str] = &["1100", "1400", "1800", "2400", "3600"];
    let apply_small = cap == "small"
        && MEASURED_SMALL_CAP_SZ.contains(&sz_raw)
        && !bold
        && !italic
        && spc_px == 0.0
        && text.chars().all(|ch| ch.is_ascii_alphabetic());
    let small_cap = if apply_small {
        text.chars().map(|ch| ch.is_ascii_lowercase()).collect()
    } else {
        Vec::new()
    };
    let small_cap_px = if apply_small {
        dpi.pt_to_px_font(f64::from(sz) / 100.0 * 0.8) as f32
    } else {
        0.0
    };
    let text = if cap == "all" || apply_small {
        text.to_uppercase()
    } else {
        text
    };
    // Official non-zero a:rPr/@baseline on a short unwrapped Calibri text box
    // at measured sizes 11/14/18/24/36 pt (sz=1100/1400/1800/2400/3600) and
    // |val| 1000-50000 paints at round(sz*2/3) hundredths, then shifts by
    // -round(val/100000 * pt * 96/72) pixels. For a negative val, official
    // is 1 px less down than that when the rounded offset is not 0.
    // val 0 and ±1 are official no-ops. Official vertAlign superscript and
    // subscript on the 18 pt fixture were no-ops. Wrap, other sizes, or
    // combos are not invented.
    let baseline = typo_rpr_attr(rpr, fallback, "baseline").and_then(|raw| raw.parse::<i32>().ok());
    const MEASURED_BASELINE_SZ: &[&str] = &["1100", "1400", "1800", "2400", "3600"];
    let apply_baseline = cap.is_empty()
        && !apply_small
        && MEASURED_BASELINE_SZ.contains(&sz_raw)
        && !bold
        && !italic
        && spc_px == 0.0
        && text.chars().all(|ch| ch.is_ascii_alphabetic())
        && baseline.is_some_and(|val| {
            let abs = val.unsigned_abs();
            (1000..=50000).contains(&abs)
        });
    let (px, baseline_dy) = if apply_baseline {
        let val = baseline.unwrap() as f64;
        let pt = f64::from(sz) / 100.0;
        let mut dy = -(val / 100000.0 * pt * 96.0 / 72.0).round();
        if val < 0.0 && dy > 0.0 {
            dy -= 1.0;
        }
        let two3 = (f64::from(sz) * 2.0 / 3.0).round() / 100.0;
        (dpi.pt_to_px_font(two3) as f32, dy)
    } else {
        (dpi.pt_to_px_font((sz / 100.0) as f64) as f32, 0.0)
    };
    TextLine {
        text,
        px,
        bold,
        italic,
        color,
        latin: typo_typeface(rpr, fallback, "latin"),
        ea: typo_typeface(rpr, fallback, "ea"),
        cs: typeface(rpr, "cs"),
        sym: typeface(rpr, "sym"),
        lang: rpr.and_then(|el| el.attr("lang")).unwrap_or("").to_string(),
        align,
        space_before: 0.0,
        space_after: 0.0,
        margin_left: 0.0,
        first_indent: 0.0,
        hang_bullet: String::new(),
        alpha,
        spc_px,
        small_cap_px,
        small_cap,
        baseline_dy,
    }
}

/// 斜体只走已有的单元格字体路径，普通字形仍走原来的 `open_named`，以免改掉已画出的非斜体文字。
fn open_slide_face(line: &TextLine, name: &str) -> Option<Face> {
    open_slide_face_px(line, name, line.px)
}

fn open_slide_face_px(line: &TextLine, name: &str, px: f32) -> Option<Face> {
    if line.italic {
        Face::open_cell(px, line.bold, true, name)
    } else {
        Face::open_named(px, line.bold, name)
    }
}

fn char_px(line: &TextLine, index: usize) -> f32 {
    if line.small_cap_px > 0.0 && line.small_cap.get(index).copied().unwrap_or(false) {
        line.small_cap_px
    } else {
        line.px
    }
}

fn piece_start(line: &TextLine, piece: &str) -> usize {
    if line.small_cap.is_empty() || piece.is_empty() {
        return 0;
    }
    let full: Vec<char> = line.text.chars().collect();
    let part: Vec<char> = piece.chars().collect();
    if part.len() > full.len() {
        return 0;
    }
    full.windows(part.len())
        .position(|window| window == part.as_slice())
        .unwrap_or(0)
}

fn sized_spans(line: &TextLine, text: &str) -> Vec<(String, String, f32)> {
    let start = piece_start(line, text);
    let mut out: Vec<(String, String, f32)> = Vec::new();
    for (offset, ch) in text.chars().enumerate() {
        let name = span_name(line, ch);
        let px = char_px(line, start + offset);
        if let Some((prev_name, buf, prev_px)) = out.last_mut() {
            if prev_name == &name && (*prev_px - px).abs() < f32::EPSILON {
                buf.push(ch);
                continue;
            }
        }
        out.push((name, ch.to_string(), px));
    }
    out
}

fn para_spc_px(ppr: Option<&Element>, name: &str, dpi: RenderDpi) -> f64 {
    let Some(ppr) = ppr else {
        return 0.0;
    };
    let Some(spc) = ppr.child_by_local(name) else {
        return 0.0;
    };
    let Some(pts) = spc.child_by_local("spcPts") else {
        return 0.0;
    };
    let Ok(val) = pts.attr("val").unwrap_or("").parse::<f64>() else {
        return 0.0;
    };
    // spcPts 是百分之一磅；24 磅 = 2400。
    dpi.pt_to_px_font(val / 100.0)
}

fn typeface(rpr: Option<&Element>, slot: &str) -> String {
    rpr.and_then(|el| el.child_by_local(slot))
        .and_then(|el| el.attr("typeface"))
        .unwrap_or("")
        .to_string()
}

/// ECMA-376 21.1.2.3：每个字符四选一。表里没点名的用东亚字体。
enum FontSlot {
    Latin,
    Ea,
    Cs,
    Sym,
}

fn font_slot(ch: char, lang: &str) -> FontSlot {
    let n = ch as u32;
    if (0x2018..=0x201F).contains(&n) && quote_uses_ea(lang) {
        return FontSlot::Ea;
    }
    if (0xF000..=0xF0FF).contains(&n) {
        return FontSlot::Sym;
    }
    if latin_range(n) {
        return FontSlot::Latin;
    }
    if cs_range(n) {
        return FontSlot::Cs;
    }
    FontSlot::Ea
}

fn quote_uses_ea(lang: &str) -> bool {
    matches!(
        lang,
        "ii-CN" | "ja-JP" | "ko-KR" | "zh-CN" | "zh-HK" | "zh-MO" | "zh-SG" | "zh-TW"
    )
}

fn latin_range(n: u32) -> bool {
    matches!(
        n,
        0x0000..=0x007F
            | 0x0080..=0x00A6
            | 0x00A9..=0x00AF
            | 0x00B2..=0x00B3
            | 0x00B5..=0x00D6
            | 0x00D8..=0x00F6
            | 0x00F8..=0x058F
            | 0x10A0..=0x10FF
            | 0x1200..=0x137F
            | 0x13A0..=0x177F
            | 0x1D00..=0x1D7F
            | 0x1D400..=0x1D7FF
            | 0x1E00..=0x1FFF
            | 0x2000..=0x200B
            | 0x2010..=0x2029
            | 0x2030..=0x2046
            | 0x204A..=0x245F
            | 0x27C0..=0x2BFF
            | 0xFB00..=0xFB17
            | 0xFE50..=0xFE6F
    )
}

fn cs_range(n: u32) -> bool {
    matches!(
        n,
        0x0590..=0x074F
            | 0x0780..=0x07BF
            | 0x0900..=0x109F
            | 0x1780..=0x18AF
            | 0x200C..=0x200F
            | 0x202A..=0x202F
            | 0x2670..=0x2671
            | 0xFB1D..=0xFB4F
    )
}

/// 槽上没写字体时，退回同一 run 里已经写明的拉丁或东亚字体。
fn span_name(line: &TextLine, ch: char) -> String {
    let picked = match font_slot(ch, &line.lang) {
        FontSlot::Latin => line.latin.as_str(),
        FontSlot::Ea => line.ea.as_str(),
        FontSlot::Cs => line.cs.as_str(),
        FontSlot::Sym => line.sym.as_str(),
    };
    if !picked.is_empty() {
        picked.to_string()
    } else if !line.latin.is_empty() {
        line.latin.clone()
    } else if !line.ea.is_empty() {
        line.ea.clone()
    } else {
        "微软雅黑".to_string()
    }
}

fn face_spans(line: &TextLine, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for ch in text.chars() {
        let name = span_name(line, ch);
        if let Some((prev, buf)) = out.last_mut() {
            if prev == &name {
                buf.push(ch);
                continue;
            }
        }
        out.push((name, ch.to_string()));
    }
    out
}

fn piece_width(line: &TextLine, text: &str) -> f64 {
    let typo: f64 = sized_spans(line, text)
        .into_iter()
        .map(|(name, span, px)| {
            open_slide_face_px(line, &name, px)
                .map(|face| face.width(&span))
                .unwrap_or(0.0)
        })
        .sum();
    if line.spc_px == 0.0 {
        typo
    } else {
        typo + line.spc_px * text.chars().count().saturating_sub(1) as f64
    }
}

fn line_em(line: &TextLine) -> f64 {
    // Office 16.0 未写 lnSpc 时，18/36/72 磅 Calibri 行距是 29/58/115，合 1.2 倍字号像素经游标累加后四舍五入。
    // 不用 GDI tmHeight（59/29/117），以免打乱图表共用的 Face::em_box。
    f64::from(line.px) * 1.2
}

fn wrap_text(text: &str, max_w: f64, width: impl Fn(&str) -> f64) -> Vec<String> {
    if max_w <= 0.0 || width(text) <= max_w {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let mut trial = cur.clone();
        trial.push(ch);
        if width(&trial) > max_w && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        vec![text.to_string()]
    } else {
        lines
    }
}

fn wrap_text_first(
    text: &str,
    first_w: f64,
    rest_w: f64,
    width: impl Fn(&str) -> f64,
) -> Vec<String> {
    // Official hanging wrap: the first line starts at the hang origin and
    // uses the wider first-line width; continuation is at marL. Official
    // net-zero hanging first line is typo-identical to flush.
    let mut first = String::new();
    let mut rest_at = text.len();
    for (i, ch) in text.char_indices() {
        let mut trial = first.clone();
        trial.push(ch);
        if width(&trial) > first_w && !first.is_empty() {
            rest_at = i;
            break;
        }
        first = trial;
        rest_at = i + ch.len_utf8();
    }
    if rest_at >= text.len() {
        return vec![text.to_string()];
    }
    let mut out = vec![first];
    out.extend(wrap_text(&text[rest_at..], rest_w, width));
    out
}

fn typo_line_ascent(line: &TextLine, text: &str) -> f64 {
    let spans = sized_spans(line, text);
    let mut line_ascent = spans
        .iter()
        .filter_map(|(name, _, px)| {
            open_slide_face_px(line, name, *px).map(|face| face.line_height())
        })
        .fold(0.0f64, f64::max);
    // Official cap=small keeps the original 18 pt typo baseline even
    // when every letter is painted at 14.4 pt.
    if line.small_cap_px > 0.0 {
        if let Some((name, _, _)) = spans.first() {
            if let Some(face) = open_slide_face(line, name) {
                line_ascent = line_ascent.max(face.line_height());
            }
        }
    }
    line_ascent
}

fn paint_line_text(
    line: &TextLine,
    text: &str,
    mut cursor_x: f64,
    cursor_y: f64,
    line_ascent: f64,
    rgb: &mut [u8],
    width: u32,
    height: u32,
) {
    let spans = sized_spans(line, text);
    if line.spc_px == 0.0 {
        for (name, span, px) in spans {
            let Some(face) = open_slide_face_px(line, &name, px) else {
                continue;
            };
            let draw_top = cursor_y + (line_ascent - face.line_height()) + line.baseline_dy;
            // 幻灯片独立路径：Windows 单元格基线，不改图表共用的 typographic draw。
            face.draw_slide(&span, cursor_x, draw_top, line.color, |cx, cy, ink, cov| {
                let cov = if line.alpha == 255 {
                    cov
                } else {
                    ((u16::from(cov) * u16::from(line.alpha) + 127) / 255) as u8
                };
                blend(rgb, width, height, cx, cy, ink, cov);
            });
            cursor_x += face.width(&span);
        }
    } else {
        let mut chars = Vec::new();
        for (name, span, px) in &spans {
            for ch in span.chars() {
                chars.push((name.as_str(), ch, *px));
            }
        }
        let last = chars.len().saturating_sub(1);
        for (index, (name, ch, px)) in chars.iter().enumerate() {
            let Some(face) = open_slide_face_px(line, name, *px) else {
                continue;
            };
            let glyph = ch.to_string();
            let draw_top = cursor_y + (line_ascent - face.line_height()) + line.baseline_dy;
            face.draw_slide(
                &glyph,
                cursor_x,
                draw_top,
                line.color,
                |cx, cy, ink, cov| {
                    let cov = if line.alpha == 255 {
                        cov
                    } else {
                        ((u16::from(cov) * u16::from(line.alpha) + 127) / 255) as u8
                    };
                    blend(rgb, width, height, cx, cy, ink, cov);
                },
            );
            cursor_x += face.width(&glyph);
            if index != last {
                cursor_x += line.spc_px;
            }
        }
    }
}

/// Office 16.0 两档渐变里，第二档在线性光下的份额。
/// 黑到白、高 720 的导出在四分之一、一半、四分之三处是 105、186、238。
/// 份额由这些字节按伽马 2.2 反推，并收成 `w(1 - t) = 1 - w(t)`。
const GRAD_WEIGHT: [f64; 17] = [
    0.0, 0.0180, 0.0444, 0.0856, 0.1414, 0.2132, 0.2982, 0.3969, 0.5, 0.6031, 0.7018, 0.7868,
    0.8586, 0.9144, 0.9556, 0.9820, 1.0,
];

fn fill_gradient(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    grad: LinearGrad,
) {
    for row in 0..h {
        let py = y + row;
        if py < 0 || py >= height as i32 {
            continue;
        }
        for col in 0..w {
            let px = x + col;
            if px < 0 || px >= width as i32 {
                continue;
            }
            if grad_is_translucent(&grad) {
                let (color, alpha) = grad_at_f(&grad, col, row, w, h);
                blend_f(rgb, width, height, px, py, color, alpha);
            } else {
                let (color, alpha) = grad_at(&grad, col, row, w, h);
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn grad_along_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> f64 {
    if w <= 0 || h <= 0 {
        return 0.0;
    }
    if let Some(path) = grad.path {
        return path_grad_along_ex(path, col, row, w, h, outline);
    }
    let turn = grad.ang.rem_euclid(FULL_TURN);
    if turn % RIGHT_ANGLE == 0 {
        let quarter = turn / RIGHT_ANGLE;
        return match quarter {
            1 => (f64::from(row) + 0.5) / f64::from(h),
            2 => (f64::from(w - 1 - col) + 0.5) / f64::from(w),
            3 => (f64::from(h - 1 - row) + 0.5) / f64::from(h),
            _ => (f64::from(col) + 0.5) / f64::from(w),
        };
    }
    let theta = (turn as f64) * std::f64::consts::PI / (FULL_TURN as f64 / 2.0);
    let (cos, sin) = (theta.cos(), theta.sin());
    let x = f64::from(col) + 0.5;
    let y = f64::from(row) + 0.5;
    let wf = f64::from(w);
    let hf = f64::from(h);
    let proj = x * cos + y * sin;
    let min = wf * cos.min(0.0) + hf * sin.min(0.0);
    let max = wf * cos.max(0.0) + hf * sin.max(0.0);
    let span = max - min;
    if span.abs() < f64::EPSILON {
        0.0
    } else {
        ((proj - min) / span).clamp(0.0, 1.0)
    }
}

fn path_grad_along_ex(
    path: PathGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> f64 {
    let x = f64::from(col) + 0.5;
    let y = f64::from(row) + 0.5;
    let wf = f64::from(w);
    let hf = f64::from(h);
    let l0 = wf * path.l as f64 / 100_000.0;
    let t0 = hf * path.t as f64 / 100_000.0;
    let r0 = wf * (1.0 - path.r as f64 / 100_000.0);
    let b0 = hf * (1.0 - path.b as f64 / 100_000.0);
    let (fl, fr) = if l0 <= r0 { (l0, r0) } else { (r0, l0) };
    let (ft, fb) = if t0 <= b0 { (t0, b0) } else { (b0, t0) };
    match path.kind {
        PathKind::Circle => circle_path_t(x, y, wf, hf, fl, ft, fr, fb),
        PathKind::Rect => rect_path_t(x, y, wf, hf, fl, ft, fr, fb),
        PathKind::Shape => {
            if let Some(rings) = outline {
                if !rings.is_empty() {
                    return shape_path_t(x, y, fl, ft, fr, fb, rings);
                }
            }
            rect_path_t(x, y, wf, hf, fl, ft, fr, fb)
        }
    }
}

/// `path=circle`：从焦点（`fillToRect` 上最近的点）沿射线量到形状框外接圆。
/// 对中心焦点等于到最远角的距离归一化，与 PowerPoint 16 的 From Center 一致。
fn circle_path_t(x: f64, y: f64, w: f64, h: f64, fl: f64, ft: f64, fr: f64, fb: f64) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let fx = x.clamp(fl, fr);
    let fy = y.clamp(ft, fb);
    let dx = x - fx;
    let dy = y - fy;
    let dist = dx.hypot(dy);
    if dist < 1e-12 {
        return 0.0;
    }
    let cx = w / 2.0;
    let cy = h / 2.0;
    let radius = (w / 2.0).hypot(h / 2.0);
    if radius < 1e-12 {
        return 0.0;
    }
    let vx = dx / dist;
    let vy = dy / dist;
    let ox = fx - cx;
    let oy = fy - cy;
    let b = 2.0 * (ox * vx + oy * vy);
    let c = ox * ox + oy * oy - radius * radius;
    let disc = b * b - 4.0 * c;
    if disc < 0.0 {
        return 1.0;
    }
    let root = disc.sqrt();
    let s1 = (-b - root) / 2.0;
    let s2 = (-b + root) / 2.0;
    let s = if s2 > 1e-12 {
        s2
    } else if s1 > 1e-12 {
        s1
    } else {
        return 1.0;
    };
    (dist / s).clamp(0.0, 1.0)
}

/// `path=rect`：焦点矩形线性扩展到形状框，取四个方向里最大的 t。
fn rect_path_t(x: f64, y: f64, w: f64, h: f64, fl: f64, ft: f64, fr: f64, fb: f64) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let t = edge_path_t(x, fl, 0.0)
        .max(edge_path_t(x, fr, w))
        .max(edge_path_t(y, ft, 0.0))
        .max(edge_path_t(y, fb, h));
    t.clamp(0.0, 1.0)
}

fn edge_path_t(point: f64, focus: f64, outer: f64) -> f64 {
    let denom = outer - focus;
    if denom.abs() < 1e-12 {
        0.0
    } else {
        ((point - focus) / denom).max(0.0)
    }
}

fn path_is_shape(grad: Option<&LinearGrad>) -> bool {
    matches!(
        grad.and_then(|grad| grad.path).map(|path| path.kind),
        Some(PathKind::Shape)
    )
}

fn shape_path_local_rings(
    grad: &LinearGrad,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(world_rings_to_local(
        rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v,
    ))
}

fn world_rings_to_local(
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> Vec<Vec<(f64, f64)>> {
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|&(wx, wy)| {
                    let (lx, ly) = world_to_local(wx, wy, cx, cy, ang, flip_h, flip_v);
                    (lx - box_x, ly - box_y)
                })
                .collect()
        })
        .collect()
}

fn rect_local_ring(w: f64, h: f64) -> Vec<(f64, f64)> {
    vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
}

fn ellipse_local_ring(w: f64, h: f64) -> Vec<(f64, f64)> {
    const N: usize = 96;
    let rx = w / 2.0;
    let ry = h / 2.0;
    (0..N)
        .map(|i| {
            let ang = std::f64::consts::TAU * i as f64 / N as f64;
            (rx + rx * ang.cos(), ry + ry * ang.sin())
        })
        .collect()
}

fn round_local_ring(w: f64, h: f64, radius: f64) -> Vec<(f64, f64)> {
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    if r <= 0.0 {
        return rect_local_ring(w, h);
    }
    const Q: usize = 8;
    let mut pts = Vec::with_capacity(Q * 4);
    let corners = [
        (w - r, r, -std::f64::consts::FRAC_PI_2, 0.0),
        (w - r, h - r, 0.0, std::f64::consts::FRAC_PI_2),
        (r, h - r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI),
        (r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI),
    ];
    for (cx, cy, start, end) in corners {
        for i in 0..=Q {
            let t = start + (end - start) * i as f64 / Q as f64;
            pts.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    pts
}

fn shape_ellipse_outline(grad: &LinearGrad, w: i32, h: i32) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(vec![ellipse_local_ring(f64::from(w), f64::from(h))])
}

fn shape_round_outline(
    grad: &LinearGrad,
    w: i32,
    h: i32,
    radius: f64,
) -> Option<Vec<Vec<(f64, f64)>>> {
    if !matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
        return None;
    }
    Some(vec![round_local_ring(f64::from(w), f64::from(h), radius)])
}

/// `path=shape`：从焦点（`fillToRect` 上最近的点）沿射线量到形状轮廓。
/// 焦点矩形内部为 0；沿该射线取不小于样本点的最近交点做归一化。
fn shape_path_t(
    x: f64,
    y: f64,
    fl: f64,
    ft: f64,
    fr: f64,
    fb: f64,
    rings: &[Vec<(f64, f64)>],
) -> f64 {
    if x >= fl && x <= fr && y >= ft && y <= fb {
        return 0.0;
    }
    let fx = x.clamp(fl, fr);
    let fy = y.clamp(ft, fb);
    let dx = x - fx;
    let dy = y - fy;
    if dx.hypot(dy) < 1e-12 {
        return 0.0;
    }
    let mut hit: Option<f64> = None;
    for ring in rings {
        let n = ring.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let (ax, ay) = ring[i];
            let (bx, by) = ring[(i + 1) % n];
            if let Some(s) = ray_segment_s(fx, fy, dx, dy, ax, ay, bx, by) {
                if s >= 1.0 - 1e-6 {
                    hit = Some(hit.map_or(s, |cur| cur.min(s)));
                }
            }
        }
    }
    match hit {
        Some(s) if s > 1e-12 => (1.0 / s).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

fn ray_segment_s(
    fx: f64,
    fy: f64,
    dx: f64,
    dy: f64,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
) -> Option<f64> {
    let ex = bx - ax;
    let ey = by - ay;
    let det = dx * ey - dy * ex;
    if det.abs() < 1e-12 {
        return None;
    }
    let sx = ax - fx;
    let sy = ay - fy;
    let s = (sx * ey - sy * ex) / det;
    let u = (sx * dy - sy * dx) / det;
    if s > 1e-12 && (0.0..=1.0).contains(&u) {
        Some(s)
    } else {
        None
    }
}

fn grad_is_translucent(grad: &LinearGrad) -> bool {
    if grad.stops.len() >= 2 {
        return grad.stops.iter().any(|(_, stop)| stop.alpha < 255);
    }
    grad.start.alpha < 255 || grad.end.alpha < 255
}

fn stop_along(grad: &LinearGrad, along: f64) -> (GradStop, GradStop, f64) {
    if grad.stops.len() < 2 {
        return (grad.start, grad.end, along.clamp(0.0, 1.0));
    }
    let pos = along * 100_000.0;
    let n = grad.stops.len();
    if pos <= grad.stops[0].0 as f64 {
        return (grad.stops[0].1, grad.stops[0].1, 0.0);
    }
    if pos >= grad.stops[n - 1].0 as f64 {
        return (grad.stops[n - 1].1, grad.stops[n - 1].1, 0.0);
    }
    for i in 0..n - 1 {
        let a = grad.stops[i].0 as f64;
        let b = grad.stops[i + 1].0 as f64;
        if pos <= b {
            let span = b - a;
            let t = if span <= 0.0 {
                0.0
            } else {
                ((pos - a) / span).clamp(0.0, 1.0)
            };
            return (grad.stops[i].1, grad.stops[i + 1].1, t);
        }
    }
    (grad.stops[n - 1].1, grad.stops[n - 1].1, 0.0)
}

fn grad_at(grad: &LinearGrad, col: i32, row: i32, w: i32, h: i32) -> ([u8; 3], u8) {
    grad_at_ex(grad, col, row, w, h, None)
}

fn grad_at_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([u8; 3], u8) {
    if w <= 0 || h <= 0 {
        return (grad.start.color, grad.start.alpha);
    }
    let along = grad_along_ex(grad, col, row, w, h, outline);
    let (a, b, t) = stop_along(grad, along);
    if grad_is_translucent(grad) {
        let color = [
            srgb_mix(a.color[0], b.color[0], t),
            srgb_mix(a.color[1], b.color[1], t),
            srgb_mix(a.color[2], b.color[2], t),
        ];
        let alpha = mix_alpha(a.alpha, b.alpha, t);
        return (color, alpha);
    }
    let share = grad_weight(t);
    let color = [
        gamma_mix(a.color[0], b.color[0], share),
        gamma_mix(a.color[1], b.color[1], share),
        gamma_mix(a.color[2], b.color[2], share),
    ];
    let alpha = mix_alpha(a.alpha, b.alpha, share);
    (color, alpha)
}

/// 半透明两色渐变在 sRGB 里按像素中心线性插值，alpha 也按同一 t，不走不透明的伽马权重。
fn grad_at_f(grad: &LinearGrad, col: i32, row: i32, w: i32, h: i32) -> ([f64; 3], f64) {
    grad_at_f_ex(grad, col, row, w, h, None)
}

fn grad_at_f_ex(
    grad: &LinearGrad,
    col: i32,
    row: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([f64; 3], f64) {
    if w <= 0 || h <= 0 {
        return (
            [
                f64::from(grad.start.color[0]),
                f64::from(grad.start.color[1]),
                f64::from(grad.start.color[2]),
            ],
            f64::from(grad.start.alpha) / 255.0,
        );
    }
    let along = grad_along_ex(grad, col, row, w, h, outline);
    let (a, b, t) = stop_along(grad, along);
    let color = [
        srgb_mix_f(a.color[0], b.color[0], t),
        srgb_mix_f(a.color[1], b.color[1], t),
        srgb_mix_f(a.color[2], b.color[2], t),
    ];
    let alpha = (f64::from(a.alpha) + (f64::from(b.alpha) - f64::from(a.alpha)) * t) / 255.0;
    (color, alpha)
}

fn grad_at_px(
    grad: &LinearGrad,
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> ([u8; 3], u8) {
    grad_at_px_ex(grad, px, py, x, y, w, h, None)
}

fn grad_at_px_ex(
    grad: &LinearGrad,
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    outline: Option<&[Vec<(f64, f64)>]>,
) -> ([u8; 3], u8) {
    grad_at_ex(grad, px - x, py - y, w, h, outline)
}

fn mix_alpha(start: u8, end: u8, share: f64) -> u8 {
    let value = f64::from(start) + (f64::from(end) - f64::from(start)) * share;
    value.round().clamp(0.0, 255.0) as u8
}

fn paint_color(oval: &Oval, px: i32, py: i32) -> ([u8; 3], u8) {
    if let Some(grad) = oval.grad.as_ref() {
        let (x, y, w, h) = (
            oval.x.round() as i32,
            oval.y.round() as i32,
            oval.w.round() as i32,
            oval.h.round() as i32,
        );
        grad_at_px(grad, px, py, x, y, w, h)
    } else {
        (oval.fill.color, oval.fill.alpha)
    }
}

fn grad_weight(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0) * 16.0;
    let i = (x.floor() as usize).min(GRAD_WEIGHT.len() - 2);
    let f = x - i as f64;
    GRAD_WEIGHT[i] * (1.0 - f) + GRAD_WEIGHT[i + 1] * f
}

fn gamma_mix(start: u8, end: u8, share: f64) -> u8 {
    let from = (f64::from(start) / 255.0).powf(2.2);
    let to = (f64::from(end) / 255.0).powf(2.2);
    let mixed = (from + (to - from) * share).clamp(0.0, 1.0);
    (mixed.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8
}

fn srgb_mix_f(start: u8, end: u8, share: f64) -> f64 {
    f64::from(start) + (f64::from(end) - f64::from(start)) * share
}

fn srgb_mix(start: u8, end: u8, share: f64) -> u8 {
    srgb_mix_f(start, end, share).round().clamp(0.0, 255.0) as u8
}

/// 画椭圆。有描边时外接矩形右和下各加 1 像素，和 PowerPoint 16.0 序号圆一致。
/// 边缘交给 GDI+ 的抗锯齿。GDI+ 不可用时退回半像素覆盖。
fn fill_ellipse(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    if oval.ang != 0.0 || ((oval.flip_h || oval.flip_v) && oval.grad.is_some()) {
        fill_ellipse_turned(rgb, width, height, oval);
        return;
    }
    if oval.grad.is_some()
        && !path_is_shape(oval.grad.as_ref())
        && oval.stroke.is_none()
        && fill_ellipse_device_grad(rgb, width, height, oval)
    {
        return;
    }
    if oval.grad.is_none() && fill_ellipse_device(rgb, width, height, oval) {
        return;
    }
    fill_ellipse_ramp(rgb, width, height, oval);
}

fn oval_is_turned(oval: &Oval) -> bool {
    oval.ang != 0.0 || oval.flip_h || oval.flip_v
}

fn oval_paint_color(oval: &Oval, lx: f64, ly: f64) -> ([u8; 3], u8) {
    if let Some(grad) = oval.grad.as_ref() {
        let w = oval.w.round().clamp(1.0, 100_000.0) as i32;
        let h = oval.h.round().clamp(1.0, 100_000.0) as i32;
        let outline = shape_ellipse_outline(grad, w, h);
        grad_at_ex(
            grad,
            (lx - oval.x).floor() as i32,
            (ly - oval.y).floor() as i32,
            w,
            h,
            outline.as_deref(),
        )
    } else {
        (oval.fill.color, oval.fill.alpha)
    }
}

/// 绕框中心旋转或翻转后的椭圆：在局部框里取覆盖率和渐变。接近 Office，残差不自动标通过。
fn fill_ellipse_turned(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let path_rx = oval.w / 2.0;
    let path_ry = oval.h / 2.0;
    if path_rx <= 0.0 || path_ry <= 0.0 {
        return;
    }
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && color == oval.fill.color);
    let (outer_rx, outer_ry, fill_rx, fill_ry) = if oval.stroke.is_none() {
        (path_rx, path_ry, path_rx, path_ry)
    } else if oval.align_in {
        // Outer edge on the path; fill pulled in by the full stroke width.
        (
            path_rx,
            path_ry,
            (path_rx - oval.stroke_f).max(0.0),
            (path_ry - oval.stroke_f).max(0.0),
        )
    } else {
        let half = oval.stroke_f / 2.0;
        let fill_rx = (path_rx - half).max(0.0);
        let fill_ry = (path_ry - half).max(0.0);
        if same {
            (fill_rx, fill_ry, fill_rx, fill_ry)
        } else {
            (path_rx + half, path_ry + half, fill_rx, fill_ry)
        }
    };
    let cx = oval.x + path_rx;
    let cy = oval.y + path_ry;
    let pad = outer_rx.max(outer_ry) - path_rx.min(path_ry) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(oval.x, oval.y, oval.w, oval.h, oval.ang, pad.max(2.0));
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                oval.ang,
                oval.flip_h,
                oval.flip_v,
            );
            let fill_cov = if oval.fill.on && fill_rx > 0.0 && fill_ry > 0.0 {
                ellipse_cover_at(lx, ly, cx, cy, fill_rx, fill_ry)
            } else {
                0.0
            };
            if let Some(color) = oval.stroke {
                if !same && outer_rx > 0.0 && outer_ry > 0.0 {
                    let outer = ellipse_cover_at(lx, ly, cx, cy, outer_rx, outer_ry);
                    let stroke_cov = (outer - fill_cov).clamp(0.0, 1.0);
                    if oval.fill.on && fill_cov > 0.0 {
                        let (fill_color, alpha) = oval_paint_color(oval, lx, ly);
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            fill_color,
                            cover_byte(fill_cov, alpha),
                        );
                    }
                    if stroke_cov > 0.0 {
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(stroke_cov, 255),
                        );
                    }
                    continue;
                }
            }
            if fill_cov > 0.0 {
                let (color, alpha) = oval_paint_color(oval, lx, ly);
                blend(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    color,
                    cover_byte(fill_cov, alpha),
                );
            }
        }
    }
}

fn round_is_turned(round: &Round) -> bool {
    round.ang != 0.0 || round.flip_h || round.flip_v
}

fn round_paint_color(round: &Round, lx: f64, ly: f64) -> ([u8; 3], u8) {
    if let Some(grad) = round.grad.as_ref() {
        let w = round.wf.round().clamp(1.0, 100_000.0) as i32;
        let h = round.hf.round().clamp(1.0, 100_000.0) as i32;
        let outline = shape_round_outline(grad, w, h, round.radius_f);
        grad_at_ex(
            grad,
            (lx - round.xf).floor() as i32,
            (ly - round.yf).floor() as i32,
            w,
            h,
            outline.as_deref(),
        )
    } else {
        (round.fill.color, round.fill.alpha)
    }
}

/// 绕框中心旋转或翻转后的圆角矩形。拐角按局部框判断。接近 Office，残差不自动标通过。
fn fill_round_turned(rgb: &mut [u8], width: u32, height: u32, round: &Round) {
    let pad = round.stroke_f.max(0.0) + 2.0;
    let (x0, y0, x1, y1) = turned_aabb(round.xf, round.yf, round.wf, round.hf, round.ang, pad);
    let cx = round.xf + round.wf / 2.0;
    let cy = round.yf + round.hf / 2.0;
    let inset = if round.stroke.is_some() {
        (round.stroke_f / 2.0)
            .min(round.wf / 2.0)
            .min(round.hf / 2.0)
    } else {
        0.0
    };
    let fill_x = round.xf + inset;
    let fill_y = round.yf + inset;
    let fill_w = (round.wf - 2.0 * inset).max(0.0);
    let fill_h = (round.hf - 2.0 * inset).max(0.0);
    let fill_r = (round.radius_f - inset).max(0.0);
    let outer_x = round.xf - inset;
    let outer_y = round.yf - inset;
    let outer_w = round.wf + 2.0 * inset;
    let outer_h = round.hf + 2.0 * inset;
    let outer_r = round.radius_f + inset;
    let same = round
        .stroke
        .is_some_and(|color| round.fill.on && color == round.fill.color);
    for py in y0..y1 {
        for px in x0..x1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                round.ang,
                round.flip_h,
                round.flip_v,
            );
            let in_fill = round.fill.on
                && fill_w > 0.0
                && fill_h > 0.0
                && inside_round_at(lx, ly, fill_x, fill_y, fill_w, fill_h, fill_r);
            if let Some(color) = round.stroke {
                if !same && inset > 0.0 {
                    let in_outer =
                        inside_round_at(lx, ly, outer_x, outer_y, outer_w, outer_h, outer_r);
                    if in_fill {
                        let (fill_color, alpha) = round_paint_color(round, lx, ly);
                        blend(rgb, width, height, px, py, fill_color, alpha);
                    }
                    if in_outer && !in_fill {
                        blend(rgb, width, height, px, py, color, 255);
                    }
                    continue;
                }
            }
            if in_fill {
                let (color, alpha) = round_paint_color(round, lx, ly);
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn sample_rgba(image: &Rgba, u: f64, v: f64, crop: Option<CropBox>) -> Option<([u8; 3], u8)> {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    let win = crop_window(crop, image);
    if let Some((sx, sy, sw, sh)) = win.whole() {
        if sw == 0 || sh == 0 {
            return None;
        }
        let x = sx.saturating_add(((u * f64::from(sw)).floor() as u32).min(sw.saturating_sub(1)));
        let y = sy.saturating_add(((v * f64::from(sh)).floor() as u32).min(sh.saturating_sub(1)));
        if x >= image.w || y >= image.h {
            return None;
        }
        let i = ((y * image.w + x) * 4) as usize;
        if i + 3 >= image.px.len() {
            return None;
        }
        return Some((
            [image.px[i], image.px[i + 1], image.px[i + 2]],
            image.px[i + 3],
        ));
    }
    if win.w <= 0.0 || win.h <= 0.0 {
        return None;
    }
    let sx = win.x + u * win.w - 0.5;
    let sy = win.y + v * win.h - 0.5;
    let pix = sample_rgba_at(&image.px, image.w, image.h, sx, sy);
    Some(([pix[0], pix[1], pix[2]], pix[3]))
}

/// 渐变椭圆用 GDI+ 覆盖率，再按像素取渐变色。软件斜坡对不上 Office 16.0 的抗锯齿边。
fn fill_ellipse_device_grad(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) -> bool {
    if !oval.fill.on {
        return true;
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, false) else {
        return true;
    };
    let Some(map) = ellipse_coverage(x, y, w, h) else {
        return false;
    };
    for ly in 0..map.h {
        for lx in 0..map.w {
            let cov = map.cov[ly as usize * map.w as usize + lx as usize];
            if cov == 0 {
                continue;
            }
            let px = map.x + lx;
            let py = map.y + ly;
            paint_grad_cover(
                rgb,
                width,
                height,
                px,
                py,
                oval.grad.as_ref(),
                oval.fill,
                x,
                y,
                w,
                h,
                cov,
            );
        }
    }
    true
}

/// 左上角和右下角四舍五入。有描边时宽高再加 1 像素。
fn ellipse_device_box(oval: &Oval, grow: bool) -> Option<(i32, i32, i32, i32)> {
    // Official a:ln algn=ctr centers the stroke on the path (±half width).
    // algn=in keeps the outer edge on the path (grow 0) and shrinks fill by the
    // full stroke width so the ring stays inside. Measured vs Slide.Export.
    let half = if oval.stroke.is_none() {
        0
    } else if oval.align_in {
        if grow {
            0
        } else {
            oval.stroke_f.round().max(0.0) as i32
        }
    } else {
        (oval.stroke_f * 0.5).round().max(0.0) as i32
    };
    let left = oval.x.round() as i32;
    let top = oval.y.round() as i32;
    let right = (oval.x + oval.w).round() as i32;
    let bottom = (oval.y + oval.h).round() as i32;
    let (left, top, right, bottom) = if half <= 0 {
        (left, top, right, bottom)
    } else if grow {
        (left - half, top - half, right + half, bottom + half)
    } else {
        (left + half, top + half, right - half, bottom - half)
    };
    let w = right - left;
    let h = bottom - top;
    (w > 0 && h > 0).then_some((left, top, w, h))
}

fn paint_device_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: [u8; 3],
    alpha: u8,
) -> bool {
    fill_device_ellipse(x, y, w, h, |px, py, cov| {
        let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
        blend(rgb, width, height, px, py, color, cov);
    })
}

fn fill_ellipse_device(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) -> bool {
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && oval.fill.alpha == 255 && color == oval.fill.color);
    if same || oval.stroke.is_none() {
        if !oval.fill.on {
            return true;
        }
        let Some((x, y, w, h)) = ellipse_device_box(oval, oval.stroke.is_some()) else {
            return true;
        };
        return paint_device_ellipse(
            rgb,
            width,
            height,
            x,
            y,
            w,
            h,
            oval.fill.color,
            oval.fill.alpha,
        );
    }
    let Some(stroke) = oval.stroke else {
        return true;
    };
    // 半透明填充若先铺整圆描边，圆心会变成叠在描边色上的平色。
    if oval.fill.on && oval.fill.alpha < 255 {
        return paint_translucent_stroked_ellipse(rgb, width, height, oval, stroke);
    }
    // Hollow (noFill) ellipses must paint the stroke ring only. Painting the
    // grown disk and returning left a solid blue oval vs official rings.
    if !oval.fill.on {
        return paint_translucent_stroked_ellipse(rgb, width, height, oval, stroke);
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, true) else {
        return true;
    };
    if !paint_device_ellipse(rgb, width, height, x, y, w, h, stroke, 255) {
        return false;
    }
    let Some((x, y, w, h)) = ellipse_device_box(oval, false) else {
        return true;
    };
    paint_device_ellipse(
        rgb,
        width,
        height,
        x,
        y,
        w,
        h,
        oval.fill.color,
        oval.fill.alpha,
    )
}

/// 半透明填充叠在已画像素上，描边只取外接矩形外侧那一圈的覆盖差。
fn paint_translucent_stroked_ellipse(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    oval: &Oval,
    stroke: [u8; 3],
) -> bool {
    let Some((ox, oy, ow, oh)) = ellipse_device_box(oval, true) else {
        return true;
    };
    let Some((ix, iy, iw, ih)) = ellipse_device_box(oval, false) else {
        return true;
    };
    let Some(outer) = ellipse_coverage(ox, oy, ow, oh) else {
        return false;
    };
    let Some(inner) = ellipse_coverage(ix, iy, iw, ih) else {
        return false;
    };
    for ly in 0..outer.h {
        for lx in 0..outer.w {
            let px = outer.x + lx;
            let py = outer.y + ly;
            let grown = outer.cov[ly as usize * outer.w as usize + lx as usize];
            let fill_cov = cover_at(&inner, px, py);
            if fill_cov > 0 {
                let cov = ((u16::from(fill_cov) * u16::from(oval.fill.alpha) + 127) / 255) as u8;
                blend(rgb, width, height, px, py, oval.fill.color, cov);
            }
            let stroke_cov = grown.saturating_sub(fill_cov);
            if stroke_cov > 0 {
                blend(rgb, width, height, px, py, stroke, stroke_cov);
            }
        }
    }
    true
}

struct EllipseCover {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cov: Vec<u8>,
}

/// 记下 GDI+ 椭圆的页面覆盖。外扩 2 像素，把抗锯齿边收进来。
fn ellipse_coverage(x: i32, y: i32, w: i32, h: i32) -> Option<EllipseCover> {
    const PAD: i32 = 2;
    let origin_x = x - PAD;
    let origin_y = y - PAD;
    let bw = w + PAD * 2;
    let bh = h + PAD * 2;
    if bw <= 0 || bh <= 0 {
        return None;
    }
    let mut cov = vec![0u8; bw as usize * bh as usize];
    let ok = fill_device_ellipse(x, y, w, h, |px, py, sample| {
        let lx = px - origin_x;
        let ly = py - origin_y;
        if lx < 0 || ly < 0 || lx >= bw || ly >= bh {
            return;
        }
        let i = ly as usize * bw as usize + lx as usize;
        if sample > cov[i] {
            cov[i] = sample;
        }
    });
    ok.then_some(EllipseCover {
        x: origin_x,
        y: origin_y,
        w: bw,
        h: bh,
        cov,
    })
}

fn cover_at(map: &EllipseCover, px: i32, py: i32) -> u8 {
    let lx = px - map.x;
    let ly = py - map.y;
    if lx < 0 || ly < 0 || lx >= map.w || ly >= map.h {
        return 0;
    }
    map.cov[ly as usize * map.w as usize + lx as usize]
}

fn fill_ellipse_ramp(rgb: &mut [u8], width: u32, height: u32, oval: &Oval) {
    let path_rx = oval.w / 2.0;
    let path_ry = oval.h / 2.0;
    if path_rx <= 0.0 || path_ry <= 0.0 {
        return;
    }
    let same = oval
        .stroke
        .is_some_and(|color| oval.fill.on && color == oval.fill.color);
    let (outer_rx, outer_ry, fill_rx, fill_ry) = if oval.stroke.is_none() {
        (path_rx, path_ry, path_rx, path_ry)
    } else if oval.align_in {
        // Outer edge on the path; fill pulled in by the full stroke width.
        (
            path_rx,
            path_ry,
            (path_rx - oval.stroke_f).max(0.0),
            (path_ry - oval.stroke_f).max(0.0),
        )
    } else {
        let half = oval.stroke_f / 2.0;
        let fill_rx = (path_rx - half).max(0.0);
        let fill_ry = (path_ry - half).max(0.0);
        if same {
            (fill_rx, fill_ry, fill_rx, fill_ry)
        } else {
            (path_rx + half, path_ry + half, fill_rx, fill_ry)
        }
    };
    let cx = oval.x + path_rx;
    let cy = oval.y + path_ry;
    let x0 = (cx - outer_rx - 1.0).floor() as i32;
    let x1 = (cx + outer_rx + 1.0).ceil() as i32;
    let y0 = (cy - outer_ry - 1.0).floor() as i32;
    let y1 = (cy + outer_ry + 1.0).ceil() as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            let fill_cov = if oval.fill.on && fill_rx > 0.0 && fill_ry > 0.0 {
                ellipse_cover(px, py, cx, cy, fill_rx, fill_ry)
            } else {
                0.0
            };
            if let Some(color) = oval.stroke {
                if !same && outer_rx > 0.0 && outer_ry > 0.0 {
                    let outer = ellipse_cover(px, py, cx, cy, outer_rx, outer_ry);
                    let stroke_cov = (outer - fill_cov).clamp(0.0, 1.0);
                    if oval.fill.on && fill_cov > 0.0 {
                        let (color, alpha) = paint_color(oval, px, py);
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(fill_cov, alpha),
                        );
                    }
                    if stroke_cov > 0.0 {
                        blend(
                            rgb,
                            width,
                            height,
                            px,
                            py,
                            color,
                            cover_byte(stroke_cov, 255),
                        );
                    }
                    continue;
                }
            }
            if fill_cov > 0.0 {
                let (color, alpha) = paint_color(oval, px, py);
                blend(
                    rgb,
                    width,
                    height,
                    px,
                    py,
                    color,
                    cover_byte(fill_cov, alpha),
                );
            }
        }
    }
}

/// 像素中心到椭圆边界的距离，向外为正。正圆时就是半径差。
fn ellipse_signed(px: i32, py: i32, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    let nx = (f64::from(px) + 0.5 - cx) / rx;
    let ny = (f64::from(py) + 0.5 - cy) / ry;
    let unit = (nx * nx + ny * ny).sqrt();
    (unit - 1.0) * rx.min(ry)
}

fn ellipse_cover(px: i32, py: i32, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    (0.5 - ellipse_signed(px, py, cx, cy, rx, ry)).clamp(0.0, 1.0)
}

fn cover_byte(cover: f64, alpha: u8) -> u8 {
    (cover * f64::from(alpha)).round().clamp(0.0, 255.0) as u8
}

fn paint_grad_cover(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    px: i32,
    py: i32,
    grad: Option<&LinearGrad>,
    fill: RgbaFill,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cov: u8,
) {
    if cov == 0 {
        return;
    }
    if let Some(grad) = grad {
        if grad_is_translucent(grad) {
            let (color, alpha) = grad_at_f(grad, px - x, py - y, w, h);
            blend_f(
                rgb,
                width,
                height,
                px,
                py,
                color,
                alpha * f64::from(cov) / 255.0,
            );
        } else {
            let (color, alpha) = grad_at_px(grad, px, py, x, y, w, h);
            let cov = ((u16::from(cov) * u16::from(alpha) + 127) / 255) as u8;
            blend(rgb, width, height, px, py, color, cov);
        }
        return;
    }
    let cov = ((u16::from(cov) * u16::from(fill.alpha) + 127) / 255) as u8;
    blend(rgb, width, height, px, py, fill.color, cov);
}

fn fill_round_device(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius_f: f64,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
) -> bool {
    if !fill.on {
        return true;
    }
    if path_is_shape(grad) {
        return false;
    }
    if grad.is_none() && fill.alpha == 255 {
        return fill_device_opaque_round_rect(rgb, width, height, x, y, w, h, radius_f, fill.color);
    }
    fill_device_round_rect(x, y, w, h, radius_f, |px, py, cov| {
        paint_grad_cover(rgb, width, height, px, py, grad, fill, x, y, w, h, cov);
    })
}

fn fill_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    edge_r: i32,
    edge_b: i32,
    radius: i32,
    inset: i32,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
) {
    if !fill.on {
        return;
    }
    for row in 0..h {
        let py = y + row;
        for col in 0..w {
            let px = x + col;
            if inset > 0 && in_corner_window(px, py, x, y, edge_r, edge_b, inset) {
                continue;
            }
            if inside_round(px, py, x, y, w, h, radius) {
                let (color, alpha) = match grad {
                    Some(grad) => {
                        let outline = shape_round_outline(grad, w, h, f64::from(radius));
                        grad_at_px_ex(grad, px, py, x, y, w, h, outline.as_deref())
                    }
                    None => (fill.color, fill.alpha),
                };
                blend(rgb, width, height, px, py, color, alpha);
            }
        }
    }
}

fn in_corner_window(
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    edge_r: i32,
    edge_b: i32,
    inset: i32,
) -> bool {
    let on_x = (px >= x - 2 && px < x + inset) || (px >= edge_r - inset && px < edge_r + 3);
    let on_y = (py >= y - 2 && py < y + inset) || (py >= edge_b - inset && py < edge_b + 3);
    on_x && on_y
}

/// 四个拐角的圆弧。圆心落在直边描边像素的中心上，半径是 EMU 圆角。
/// 覆盖见 `corner_cover`。直边实色不在这里画。
fn paint_round_corners(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    edge_r: i32,
    edge_b: i32,
    inset: i32,
    radius_f: f64,
    stroke_f: f64,
    fill: RgbaFill,
    grad: Option<&LinearGrad>,
    stroke: [u8; 3],
) {
    if radius_f <= 0.0 || stroke_f <= 0.0 || inset <= 0 {
        return;
    }
    let centers = [
        (f64::from(x) + 0.5 + radius_f, f64::from(y) + 0.5 + radius_f),
        (
            f64::from(edge_r) + 0.5 - radius_f,
            f64::from(y) + 0.5 + radius_f,
        ),
        (
            f64::from(x) + 0.5 + radius_f,
            f64::from(edge_b) + 0.5 - radius_f,
        ),
        (
            f64::from(edge_r) + 0.5 - radius_f,
            f64::from(edge_b) + 0.5 - radius_f,
        ),
    ];
    let windows = [
        (x - 2, y - 2, x + inset, y + inset),
        (edge_r - inset, y - 2, edge_r + 3, y + inset),
        (x - 2, edge_b - inset, x + inset, edge_b + 3),
        (edge_r - inset, edge_b - inset, edge_r + 3, edge_b + 3),
    ];
    for (center, window) in centers.into_iter().zip(windows) {
        for py in window.1..window.3 {
            for px in window.0..window.2 {
                let (fill_cov, stroke_cov) = corner_cover(px, py, center.0, center.1, radius_f);
                if fill_cov <= 0.0 && stroke_cov <= 0.0 {
                    continue;
                }
                let (color, alpha) = match grad {
                    Some(grad) if fill.on => {
                        let outline = shape_round_outline(grad, w, h, radius_f);
                        grad_at_px_ex(grad, px, py, x, y, w, h, outline.as_deref())
                    }
                    _ => (fill.color, fill.alpha),
                };
                let fill_cov = if fill.on {
                    fill_cov * f64::from(alpha) / 255.0
                } else {
                    0.0
                };
                cover_pixel(
                    rgb, width, height, px, py, color, fill_cov, stroke, stroke_cov,
                );
            }
        }
    }
}

/// 拐角描边的覆盖。峰在半径内侧 0.15 像素，向内 0.9 像素、向外 0.65 像素收到 0。
/// 这是 PowerPoint 16.0 在目录页和经营分析页卡片上的读数，不是实心环。
/// 填充只占描边没盖住的内侧，避免把页底混进卡片里面。
fn corner_cover(px: i32, py: i32, cx: f64, cy: f64, radius: f64) -> (f64, f64) {
    let dx = f64::from(px) + 0.5 - cx;
    let dy = f64::from(py) + 0.5 - cy;
    let signed = (dx * dx + dy * dy).sqrt() - radius;
    let off = signed - CORNER_SHIFT;
    let half = if off < 0.0 {
        CORNER_HALF_IN
    } else {
        CORNER_HALF_OUT
    };
    let stroke = (1.0 - off.abs() / half).clamp(0.0, 1.0);
    let shape = ((CORNER_FILL_EDGE - signed) / CORNER_FILL_WIDTH).clamp(0.0, 1.0);
    ((1.0 - stroke) * shape, stroke)
}

/// 覆盖峰相对圆弧半径的偏移。负值表示峰在半径内侧。
const CORNER_SHIFT: f64 = -0.15;
const CORNER_HALF_IN: f64 = 0.90;
const CORNER_HALF_OUT: f64 = 0.65;
/// 填充从这里往里铺满。再往外只剩描边和页底。
const CORNER_FILL_EDGE: f64 = -0.05;
const CORNER_FILL_WIDTH: f64 = 0.8;

fn cover_pixel(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    fill: [u8; 3],
    fill_cov: f64,
    stroke: [u8; 3],
    stroke_cov: f64,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let stroke_cov = stroke_cov.clamp(0.0, 1.0);
    let fill_cov = fill_cov.clamp(0.0, 1.0 - stroke_cov);
    let rest = 1.0 - fill_cov - stroke_cov;
    if fill_cov + stroke_cov <= 0.0 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    for k in 0..3 {
        let v = f64::from(stroke[k]) * stroke_cov
            + f64::from(fill[k]) * fill_cov
            + f64::from(rgb[i + k]) * rest;
        rgb[i + k] = v.round().clamp(0.0, 255.0) as u8;
    }
}

fn stroke_round(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    inset: i32,
    stroke_px: i32,
    edge_r: i32,
    edge_b: i32,
    color: [u8; 3],
) {
    if stroke_px <= 0 || w <= 0 || h <= 0 {
        return;
    }
    let sw = stroke_px;
    let x1 = (x + w).max(edge_r + sw);
    let y1 = (y + h).max(edge_b + sw);
    for py in y..y1 {
        for px in x..x1 {
            if straight_edge(px, py, x, y, w, h, inset, sw, edge_r, edge_b) {
                blend(rgb, width, height, px, py, color, 255);
            }
        }
    }
}

/// 直边落在 EMU 边线四舍五入的那一像素。右和下用起点加长度之后再取整，
/// 不能把已经取整的宽高再加回去。`inset` 以内是拐角圆弧，这里不画。
fn straight_edge(
    px: i32,
    py: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    inset: i32,
    sw: i32,
    edge_r: i32,
    edge_b: i32,
) -> bool {
    let on_side = py >= y + inset
        && py < y + h - inset
        && ((px >= x && px < x + sw) || (px >= edge_r && px < edge_r + sw));
    let on_bar = px >= x + inset
        && px < x + w - inset
        && ((py >= y && py < y + sw) || (py >= edge_b && py < edge_b + sw));
    on_side || on_bar
}

fn inside_round(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, radius: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h {
        return false;
    }
    let r = radius.max(0).min(w / 2).min(h / 2);
    if r == 0 {
        return true;
    }
    let (cx, cy) = if px < x + r && py < y + r {
        (x + r, y + r)
    } else if px >= x + w - r && py < y + r {
        (x + w - r, y + r)
    } else if px < x + r && py >= y + h - r {
        (x + r, y + h - r)
    } else if px >= x + w - r && py >= y + h - r {
        (x + w - r, y + h - r)
    } else {
        return true;
    };
    let dx = f64::from(px) + 0.5 - f64::from(cx);
    let dy = f64::from(py) + 0.5 - f64::from(cy);
    dx * dx + dy * dy <= f64::from(r) * f64::from(r)
}

fn blend(rgb: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [u8; 3], cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    if cov == 255 {
        rgb[i..i + 3].copy_from_slice(&color);
        return;
    }
    let c = u16::from(cov);
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + dst * (255 - c) + 127) / 255) as u8;
    }
}

/// Office 16.0 / GDI+ 默认 SourceOver：源和目标各自按覆盖率四舍五入后再相加。
/// 一次除法的 `blend` 在 50% 实心矩形上会差 1（`EE4455` 叠 `AABBCC` 得到 `CC7F90` 而不是 `CC7F91`），不能用在这里。
fn blend_src_over(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [u8; 3],
    cov: u8,
) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    if cov == 255 {
        rgb[i..i + 3].copy_from_slice(&color);
        return;
    }
    let c = u16::from(cov);
    let inv = 255 - c;
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
    }
}

/// 半透明渐变用浮点 sRGB 源色和 0..1 的 alpha 叠在已有像素上。
/// Office 16.0 对 96 宽、alpha 50000 的红到蓝，端点和中点与四舍五入后的结果一致。
fn blend_f(rgb: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [f64; 3], alpha: f64) {
    if alpha <= 0.0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    let a = alpha.clamp(0.0, 1.0);
    for (k, src) in color.into_iter().enumerate() {
        if a >= 1.0 {
            rgb[i + k] = src.round().clamp(0.0, 255.0) as u8;
        } else {
            let dst = f64::from(rgb[i + k]);
            rgb[i + k] = (src * a + dst * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// 不透明实线直角矩形描边。线宽恰好是 1 或 2 像素（9525 / 19050 EMU）时，外角与 PowerPoint 16.0 对齐。
/// 可带不透明实心填充或 `noFill`。缺省接缝用圆角，平头。带旋转、虚线、箭头或显式接缝的仍不画。
struct StrokedRect {
    fill: Option<[u8; 3]>,
    stroke: [u8; 3],
    sw: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn stroked_rect(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Result<Option<StrokedRect>, Error> {
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return Ok(None);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(None);
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    if prst != "rect" {
        return Ok(None);
    }
    if xfrm.attr("rot").is_some_and(|raw| {
        raw.parse::<i64>()
            .ok()
            .is_some_and(|n| n.rem_euclid(FULL_TURN) != 0)
    }) {
        return Ok(None);
    }
    if line_is_clear(sp_pr) {
        return Ok(None);
    }
    if reject_fancy_line(sp_pr).is_err() {
        return Ok(None);
    }
    if let Some(ln) = sp_pr.child_by_local("ln") {
        if ln.attr("algn").is_some_and(|algn| algn != "ctr") {
            return Ok(None);
        }
        if ln.child_by_local("miter").is_some()
            || ln.child_by_local("bevel").is_some()
            || ln.child_by_local("round").is_some()
        {
            return Ok(None);
        }
    }
    let Some(stroke) = stroke_color(sp_pr)? else {
        return Ok(None);
    };
    let stroke_f = stroke_width_f(sp_pr, dpi);
    if stroke_f != 1.0 && stroke_f != 2.0 {
        return Ok(None);
    }
    let sw = stroke_f as i32;
    let fill = if sp_pr.child_by_local("noFill").is_some() {
        None
    } else if let Some(solid) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(solid) {
            Some(color)
        } else if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            Some(color)
        } else {
            return Ok(None);
        }
    } else {
        return Ok(None);
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    let (x, y, w, h) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    Ok(Some(StrokedRect {
        fill,
        stroke,
        sw,
        x,
        y,
        w,
        h,
    }))
}

fn paint_stroked_rect(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Option<[u8; 3]>,
    stroke: [u8; 3],
    sw: i32,
) -> bool {
    fill_device_stroked_rect(x, y, w, h, fill, stroke, sw, rgb, width, height)
}

fn plain_rect(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<([u8; 3], i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    let color = opaque_rgb(sp_pr.child_by_local("solidFill")?)?;
    let (x, y, w, h) = plain_box(sp, chain, dpi)?;
    Some((color, x, y, w, h))
}

/// 有 `a:alpha` 且不是不透明的 `srgbClr` 纯色矩形。几何与 `plain_rect` 相同。
fn translucent_rect(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<([u8; 3], u8, i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    let (color, alpha) = rgba_of(sp_pr.child_by_local("solidFill")?)?;
    if alpha == 255 {
        return None;
    }
    let (x, y, w, h) = plain_box(sp, chain, dpi)?;
    Some((color, alpha, x, y, w, h))
}

/// 没有效果、没有描边的矩形像素框。填充另判。
fn plain_box(
    sp: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
) -> Option<(i32, i32, i32, i32)> {
    let sp_pr = sp.child_by_local("spPr")?;
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return None;
    }
    let xfrm = sp_pr.child_by_local("xfrm")?;
    let prst = sp_pr.child_by_local("prstGeom")?.attr("prst")?;
    if prst != "rect" {
        return None;
    }
    if !line_is_clear(sp_pr) {
        return None;
    }
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = turned_box(x, y, cx, cy, xfrm.attr("rot"))?;
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    let w = emu_px(cx, dpi);
    let h = emu_px(cy, dpi);
    if w <= 0 || h <= 0 {
        return None;
    }
    Some((emu_px(x, dpi), emu_px(y, dpi), w, h))
}

/// 实心矩形上的 `schemeClr`（可带 lumMod / tint / shade 等常见变换）。不是这种填充时返回 `None`，解析不了则整页失败。
fn scheme_rect_color(pkg: &Package, part: &str, sp_pr: &Element) -> Result<Option<[u8; 3]>, Error> {
    let Some(fill) = sp_pr.child_by_local("solidFill") else {
        return Ok(None);
    };
    let Some(clr) = only_child(fill) else {
        return Ok(None);
    };
    if clr.local_name() != "schemeClr" {
        return Ok(None);
    }
    scheme_rgb(pkg, part, clr).ok_or_else(unsupported).map(Some)
}

/// 按这块所在部件的配色表和母版主题取色。规则与页底的 `plain_color` 相同。
fn scheme_rgb(pkg: &Package, part: &str, clr: &Element) -> Option<[u8; 3]> {
    let (rgb, alpha) = color_rgba(pkg, part, clr)?;
    (alpha == 255).then_some(rgb)
}

fn scheme_rgb_val(pkg: &Package, part: &str, name: &str) -> Option<[u8; 3]> {
    if part.contains("/slideMasters/") {
        let master = super::list_pin::parse_part(pkg, part).ok()?;
        let theme = theme_doc(pkg, part)?;
        return theme_color(
            &theme.root,
            &mapped_name(master.root.child_by_local("clrMap"), name),
        );
    }
    if part.contains("/slideLayouts/") {
        let layout = super::list_pin::parse_part(pkg, part).ok()?;
        let master_part = linked_part(pkg, part, "/slideMaster").ok().flatten()?;
        let master = super::list_pin::parse_part(pkg, &master_part).ok()?;
        let theme = theme_doc(pkg, &master_part)?;
        let map = override_map(&layout.root).or_else(|| master.root.child_by_local("clrMap"));
        return theme_color(&theme.root, &mapped_name(map, name));
    }
    let slide = super::list_pin::parse_part(pkg, part).ok()?;
    let layout_part = linked_part(pkg, part, "/slideLayout").ok().flatten();
    let layout = match &layout_part {
        Some(path) => super::list_pin::parse_part(pkg, path).ok(),
        None => None,
    };
    let master_part = match &layout_part {
        Some(path) => linked_part(pkg, path, "/slideMaster").ok().flatten(),
        None => None,
    };
    let master = match &master_part {
        Some(path) => super::list_pin::parse_part(pkg, path).ok(),
        None => None,
    };
    let theme = match &master_part {
        Some(path) => theme_doc(pkg, path),
        None => None,
    };
    let map = color_map(
        &slide.root,
        layout.as_ref().map(|doc| &doc.root),
        master.as_ref().map(|doc| &doc.root),
    );
    theme_color(
        theme.as_ref().map(|doc| &doc.root)?,
        &mapped_name(map, name),
    )
}

fn parse_shape_effects(
    pkg: &Package,
    part: &str,
    props: &Element,
) -> Result<super::outer_shadow::ShapeEffects, Error> {
    super::outer_shadow::parse_shape_effects(
        props,
        |clr| resolve_shadow_color(pkg, part, clr),
        |clr| resolve_effect_color(pkg, part, clr),
    )
}

fn resolve_effect_color(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    color_rgba(pkg, part, clr)
}

fn resolve_shadow_color(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    color_rgba(pkg, part, clr)
}

fn paint_parsed_outer_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    shadow: &super::outer_shadow::OuterShadow,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    super::outer_shadow::paint_outer_shadow(
        rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, cover,
    );
}

fn rasterize_covered_fill(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> Rgba {
    let w = (x1 - x0).max(0) as u32;
    let h = (y1 - y0).max(0) as u32;
    let mut px = vec![0_u8; (w as usize) * (h as usize) * 4];
    if w == 0 || h == 0 {
        return Rgba { w, h, px };
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let (rgb, a) = color_at(x, y);
            let a = ((u16::from(a) * u16::from(cov) + 127) / 255) as u8;
            if a == 0 {
                continue;
            }
            let i = (((y - y0) as u32 * w + (x - x0) as u32) * 4) as usize;
            px[i] = rgb[0];
            px[i + 1] = rgb[1];
            px[i + 2] = rgb[2];
            px[i + 3] = a;
        }
    }
    Rgba { w, h, px }
}

fn paint_fill_effects_if_any(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> Result<bool, Error> {
    if !effects.has_raster_fx() {
        return Ok(paint_soft_fill_if_any(
            rgb, width, height, dpi, effects, x0, y0, x1, y1, cover, color_at,
        ));
    }
    if x1 <= x0 || y1 <= y0 {
        return Ok(false);
    }
    let mut image = rasterize_covered_fill(x0, y0, x1, y1, cover, color_at);
    let mut pad_x = 0_i32;
    let mut pad_y = 0_i32;
    if let Some(overlay) = super::outer_shadow::shape_effect_child(sp_pr, "fillOverlay") {
        apply_fill_overlay(pkg, part, &mut image, overlay, dpi)?;
    }
    if let Some(blur) = super::outer_shadow::shape_effect_child(sp_pr, "blur") {
        let before_w = image.w;
        let before_h = image.h;
        apply_blip_blur(&mut image, blur, dpi)?;
        pad_x = (image.w as i32 - before_w as i32) / 2;
        pad_y = (image.h as i32 - before_h as i32) / 2;
    }
    blit_image_window(
        rgb,
        width,
        height,
        x0 - pad_x,
        y0 - pad_y,
        image.w,
        image.h,
        &image,
        0,
        0,
        |_, _| 255,
    );
    Ok(true)
}

fn paint_soft_fill_if_any(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> bool {
    let Some(soft) = effects.soft_edge.as_ref() else {
        return false;
    };
    if soft.rad_emu <= 0.0 {
        return false;
    }
    super::outer_shadow::paint_soft_edge(
        rgb, width, height, dpi, soft, x0, y0, x1, y1, cover, color_at,
    );
    true
}

fn paint_inner_shadow_if_any(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    let Some(inner) = effects.inner_shadow.as_ref() else {
        return;
    };
    super::outer_shadow::paint_inner_shadow(
        rgb, width, height, dpi, inner, shape_rot, x0, y0, x1, y1, cover,
    );
}

fn paint_rect_inner_shadow(
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
) {
    if effects.inner_shadow.is_none() {
        return;
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return;
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return;
    }
    let Ok(ang) = rot_radians(xfrm.attr("rot")) else {
        return;
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    if ang == 0.0 && !flip_h && !flip_v {
        let (x, y, w, h) = (
            emu_px(x, dpi),
            emu_px(y, dpi),
            emu_px(cx, dpi),
            emu_px(cy, dpi),
        );
        paint_inner_shadow_if_any(
            rgb,
            width,
            height,
            dpi,
            effects,
            ang,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
        );
        return;
    }
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let ring = [
        rotate_about(xf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
        rotate_about(xf, yf + hf, cxp, cyp, ang),
    ];
    let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&[ring.as_slice()]) else {
        return;
    };
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        effects,
        ang,
        x0,
        y0,
        x1,
        y1,
        |px, py| poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &[&ring]),
    );
}

fn paint_rect_inner_and_tx(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    if w > 0 && h > 0 {
        if let Some(three) = super::shape3d::Shape3D::parse(sp_pr, dpi) {
            if three.projects_mesh() {
                paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, effects);
                if w > 0 && h > 0 {
                    paint_tx(pkg, part, sp, x, y, w, h, rgb, width, height, dpi);
                }
                return;
            }
            let cover = |px, py| super::shape3d::rect_cover(px, py, x, y, w, h);
            super::shape3d::paint_material_face(
                rgb,
                width,
                height,
                &three,
                x,
                y,
                x + w,
                y + h,
                cover,
            );
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, &three, x, y, x + w, y + h, cover);
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(
                    rgb,
                    width,
                    height,
                    &three,
                    x,
                    y,
                    x + w,
                    y + h,
                    cover,
                );
            }
            if three.has_contour() {
                let face = sp_pr.child_by_local("solidFill").and_then(opaque_rgb);
                super::shape3d::paint_contour(
                    rgb,
                    width,
                    height,
                    &three,
                    x,
                    y,
                    x + w,
                    y + h,
                    cover,
                    face,
                );
            }
        }
    }
    paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, effects);
    if w > 0 && h > 0 {
        paint_tx(pkg, part, sp, x, y, w, h, rgb, width, height, dpi);
    }
}

fn paint_shape_effects(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) {
    if effects.is_empty() {
        return;
    }
    if let Some(reflection) = effects.reflection.as_ref() {
        super::outer_shadow::paint_reflection(
            rgb, width, height, dpi, reflection, shape_rot, box_x, box_y, box_w, box_h, flip_h,
            flip_v, x0, y0, x1, y1, &cover, &color_at,
        );
    }
    if let Some(shadow) = effects.shadow2.as_ref() {
        paint_parsed_outer_shadow(
            rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, &cover,
        );
    }
    if let Some(shadow) = effects.shadow.as_ref() {
        paint_parsed_outer_shadow(
            rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, &cover,
        );
    }
    if let Some(glow) = effects.glow.as_ref() {
        super::outer_shadow::paint_glow(rgb, width, height, dpi, glow, x0, y0, x1, y1, &cover);
    }
}

fn paint_rings_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
) {
    if effects.is_empty() {
        return;
    }
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&parts) else {
        return;
    };
    let sampler = shape_fill_sampler(
        pkg, part, sp_pr, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v, dpi,
    )
    .with_world_outline(rings, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v);
    paint_shape_effects(
        rgb,
        width,
        height,
        dpi,
        effects,
        shape_rot,
        box_x,
        box_y,
        box_w,
        box_h,
        flip_h,
        flip_v,
        x0,
        y0,
        x1,
        y1,
        |px, py| poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, &parts),
        |px, py| sampler.color_at(px, py),
    );
}

fn paint_geom_layers(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    layers: &[super::geom_path::GeomLayer],
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
) -> Result<(), Error> {
    let fill_parts: Vec<Vec<&[(f64, f64)]>> = layers
        .iter()
        .filter(|layer| layer.fill != super::geom_path::FillShade::None)
        .map(|layer| {
            layer
                .rings
                .iter()
                .map(|ring| ring.as_slice())
                .filter(|ring| ring.len() >= 3)
                .collect()
        })
        .filter(|parts: &Vec<&[(f64, f64)]>| !parts.is_empty())
        .collect();
    let mut fill_bounds: Option<(i32, i32, i32, i32)> = None;
    for parts in &fill_parts {
        if let Some(b) = rings_pixel_bounds(parts) {
            fill_bounds = Some(match fill_bounds {
                None => b,
                Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
            });
        }
    }
    let three = super::shape3d::Shape3D::parse(sp_pr, dpi);
    let mut projected_mesh = false;
    if let (Some(three), Some((x0, y0, x1, y1))) = (three.as_ref(), fill_bounds) {
        if three.projects_mesh() {
            let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
            super::shape3d::paint_projected_mesh(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
                face,
            );
            projected_mesh = true;
        } else if three.has_visible_extrusion() {
            let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
            super::shape3d::paint_extrusion(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
                face,
            );
        }
    }
    if !projected_mesh {
        if !effects.is_empty() && !fill_parts.is_empty() {
            let mut bounds: Option<(i32, i32, i32, i32)> = None;
            for parts in &fill_parts {
                if let Some(b) = rings_pixel_bounds(parts) {
                    bounds = Some(match bounds {
                        None => b,
                        Some((x0, y0, x1, y1)) => {
                            (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3))
                        }
                    });
                }
            }
            if let Some((x0, y0, x1, y1)) = bounds {
                let owned_rings: Vec<Vec<(f64, f64)>> = fill_parts
                    .iter()
                    .flat_map(|parts| parts.iter().map(|ring| ring.to_vec()))
                    .collect();
                let sampler = shape_fill_sampler(
                    pkg, part, sp_pr, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v, dpi,
                )
                .with_world_outline(
                    &owned_rings,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    shape_rot,
                    flip_h,
                    flip_v,
                );
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    flip_h,
                    flip_v,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                    |px, py| sampler.color_at(px, py),
                );
                if paint_fill_effects_if_any(
                    pkg,
                    part,
                    sp_pr,
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                    |px, py| sampler.color_at(px, py),
                )? {
                    paint_inner_shadow_if_any(
                        rgb,
                        width,
                        height,
                        dpi,
                        effects,
                        shape_rot,
                        x0,
                        y0,
                        x1,
                        y1,
                        |px, py| layers_cover(px, py, &fill_parts),
                    );
                    return Ok(());
                }
            }
        }
        if let Some(fill) = sp_pr.child_by_local("pattFill") {
            let patt = parse_patt_fill(pkg, part, fill)?;
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                fill_rings_pattern(rgb, width, height, &layer.rings, patt, dpi, box_x, box_y);
            }
        } else if sp_pr.child_by_local("gradFill").is_some() {
            if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
                for layer in layers {
                    if layer.fill == super::geom_path::FillShade::None {
                        continue;
                    }
                    fill_rings_gradient(
                        rgb,
                        width,
                        height,
                        &layer.rings,
                        &grad,
                        box_x,
                        box_y,
                        box_w,
                        box_h,
                        shape_rot,
                        flip_h,
                        flip_v,
                    );
                }
            }
        } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                paint_rings_blip(
                    pkg,
                    part,
                    fill,
                    rgb,
                    width,
                    height,
                    dpi,
                    &layer.rings,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    shape_rot,
                    flip_h,
                    flip_v,
                )?;
            }
        } else if uses_bg_fill(sp) {
            if let Some((x0, y0, x1, y1)) = fill_bounds {
                paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, |px, py| {
                    layers_cover(px, py, &fill_parts)
                });
            }
        } else if let Some(color) = preset_fill_color(pkg, part, sp, sp_pr)? {
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                fill_rings(
                    rgb,
                    width,
                    height,
                    &layer.rings,
                    super::geom_path::shade_rgb(color, layer.fill),
                );
            }
        }
        if let (Some(three), Some((x0, y0, x1, y1))) = (three.as_ref(), fill_bounds) {
            super::shape3d::paint_material_face(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
            );
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, three, x0, y0, x1, y1, |px, py| {
                    layers_cover(px, py, &fill_parts)
                });
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                );
            }
            if three.has_contour() {
                let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
                super::shape3d::paint_contour(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                    face,
                );
            }
        }
    }
    let mut stroke_owned: Vec<Vec<(f64, f64)>> = Vec::new();
    for layer in layers {
        if !layer.strokes.is_empty() {
            continue;
        }
        for ring in &layer.rings {
            if ring.len() < 2 {
                continue;
            }
            let mut pts = ring.clone();
            if pts.first() != pts.last() {
                pts.push(ring[0]);
            }
            stroke_owned.push(pts);
        }
    }
    let stroke_lines: Vec<&[(f64, f64)]> = layers
        .iter()
        .flat_map(|layer| layer.strokes.iter().map(|line| line.as_slice()))
        .filter(|line| line.len() >= 2)
        .chain(stroke_owned.iter().map(|line| line.as_slice()))
        .collect();
    if !stroke_lines.is_empty() {
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &stroke_lines) {
        } else if let Some((color, stroke_f)) = simple_preset_stroke(pkg, part, sp, sp_pr, dpi) {
            let inset = ln_align_inset_px(sp_pr.child_by_local("ln"), stroke_f);
            let inset_owned: Vec<Vec<(f64, f64)>> = if inset > 0.0 {
                stroke_lines
                    .iter()
                    .map(|line| {
                        if line.len() >= 4 && line.first() == line.last() {
                            inset_closed_polyline(line, inset)
                        } else {
                            line.to_vec()
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let lines_to_paint: Vec<&[(f64, f64)]> = if inset > 0.0 {
                inset_owned.iter().map(|v| v.as_slice()).collect()
            } else {
                stroke_lines.clone()
            };
            for line in lines_to_paint {
                stroke_open_polyline(
                    rgb,
                    width,
                    height,
                    line,
                    stroke_f,
                    LineCapKind::Round,
                    color,
                );
            }
        } else {
            overlay_geom_lines(
                pkg,
                part,
                sp_pr,
                rgb,
                width,
                height,
                dpi,
                &stroke_lines,
                box_x,
                box_y,
                box_w,
                box_h,
            )?;
        }
    }
    if !fill_parts.is_empty() {
        let mut bounds: Option<(i32, i32, i32, i32)> = None;
        for parts in &fill_parts {
            if let Some(b) = rings_pixel_bounds(parts) {
                bounds = Some(match bounds {
                    None => b,
                    Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
                });
            }
        }
        if let Some((x0, y0, x1, y1)) = bounds {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                effects,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
            );
        }
    }
    Ok(())
}

fn layers_cover(px: i32, py: i32, fill_parts: &[Vec<&[(f64, f64)]>]) -> u8 {
    let mut cov = 0u8;
    let x = f64::from(px) + 0.5;
    let y = f64::from(py) + 0.5;
    for parts in fill_parts {
        cov = cov.max(poly_cover_rings(x, y, parts));
        if cov == 255 {
            break;
        }
    }
    cov
}

fn paint_rect_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<bool, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(false);
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    if ang == 0.0 && !flip_h && !flip_v {
        let (x, y, w, h) = (
            emu_px(x, dpi),
            emu_px(y, dpi),
            emu_px(cx, dpi),
            emu_px(cy, dpi),
        );
        let sampler =
            shape_fill_sampler(pkg, part, sp_pr, xf, yf, wf, hf, ang, flip_h, flip_v, dpi)
                .with_local_outline(vec![rect_local_ring(wf, hf)]);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            ang,
            xf,
            yf,
            wf,
            hf,
            flip_h,
            flip_v,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        );
        let painted = paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        )?;
        return Ok(painted);
    }
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let ring = vec![
        rotate_about(xf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
        rotate_about(xf, yf + hf, cxp, cyp, ang),
    ];
    paint_rings_effects(
        pkg,
        part,
        sp_pr,
        rgb,
        width,
        height,
        dpi,
        effects,
        ang,
        std::slice::from_ref(&ring),
        xf,
        yf,
        wf,
        hf,
        flip_h,
        flip_v,
    );
    let bounds = rings_pixel_bounds(&[ring.as_slice()]);
    let painted = if let Some((x0, y0, x1, y1)) = bounds {
        let sampler =
            shape_fill_sampler(pkg, part, sp_pr, xf, yf, wf, hf, ang, flip_h, flip_v, dpi)
                .with_local_outline(vec![rect_local_ring(wf, hf)]);
        paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            |px, py| poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &[&ring]),
            |px, py| sampler.color_at(px, py),
        )?
    } else {
        false
    };
    Ok(painted)
}

fn paint_pic_inner_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) {
    if effects.inner_shadow.is_none() {
        return;
    }
    let xf = f64::from(dest_x);
    let yf = f64::from(dest_y);
    let wf = f64::from(dest_w);
    let hf = f64::from(dest_h);
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let cover = |px: i32, py: i32| -> u8 {
        if !rot_is_on(rot) && !flip_h && !flip_v {
            if px >= dest_x
                && px < dest_x + dest_w as i32
                && py >= dest_y
                && py < dest_y + dest_h as i32
            {
                return 255;
            }
            return 0;
        }
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        if lx >= xf && lx < xf + wf && ly >= yf && ly < yf + hf {
            255
        } else {
            0
        }
    };
    let (x0, y0, x1, y1) = if rot_is_on(rot) {
        turned_aabb(xf, yf, wf, hf, rot, 1.0)
    } else {
        (
            dest_x,
            dest_y,
            dest_x + dest_w as i32,
            dest_y + dest_h as i32,
        )
    };
    paint_inner_shadow_if_any(rgb, width, height, dpi, effects, rot, x0, y0, x1, y1, cover);
}

fn paint_pic_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    image: &Rgba,
    crop: Option<CropBox>,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) -> Result<bool, Error> {
    let xf = f64::from(dest_x);
    let yf = f64::from(dest_y);
    let wf = f64::from(dest_w);
    let hf = f64::from(dest_h);
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let cover = |px: i32, py: i32| -> u8 {
        if !rot_is_on(rot) && !flip_h && !flip_v {
            if px >= dest_x
                && px < dest_x + dest_w as i32
                && py >= dest_y
                && py < dest_y + dest_h as i32
            {
                return 255;
            }
            return 0;
        }
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        if lx >= xf && lx < xf + wf && ly >= yf && ly < yf + hf {
            255
        } else {
            0
        }
    };
    let color_at = |px: i32, py: i32| -> ([u8; 3], u8) {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        let u = ((lx - xf) / wf).clamp(0.0, 0.999_999);
        let v = ((ly - yf) / hf).clamp(0.0, 0.999_999);
        sample_rgba(image, u, v, crop).unwrap_or(([0, 0, 0], 0))
    };
    let (x0, y0, x1, y1) = if rot_is_on(rot) {
        turned_aabb(xf, yf, wf, hf, rot, 1.0)
    } else {
        (
            dest_x,
            dest_y,
            dest_x + dest_w as i32,
            dest_y + dest_h as i32,
        )
    };
    paint_shape_effects(
        rgb, width, height, dpi, effects, rot, xf, yf, wf, hf, flip_h, flip_v, x0, y0, x1, y1,
        cover, color_at,
    );
    paint_fill_effects_if_any(
        pkg, part, sp_pr, rgb, width, height, dpi, effects, x0, y0, x1, y1, cover, color_at,
    )
}

enum FillSampler {
    None,
    Solid {
        color: [u8; 3],
        alpha: u8,
    },
    Grad {
        grad: LinearGrad,
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        outline: Vec<Vec<(f64, f64)>>,
    },
    Patt {
        patt: super::pattern_fill::PatternFill,
        box_x: f64,
        box_y: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        cx: f64,
        cy: f64,
        dpi: f64,
    },
    Blip {
        image: Rgba,
        crop: Option<CropBox>,
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
        inset: bool,
        tile: Option<PreparedTile>,
    },
}

impl FillSampler {
    fn color_at(&self, px: i32, py: i32) -> ([u8; 3], u8) {
        match self {
            FillSampler::None => ([0, 0, 0], 0),
            FillSampler::Solid { color, alpha } => (*color, *alpha),
            FillSampler::Grad {
                grad,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                outline,
            } => {
                let cx = box_x + box_w / 2.0;
                let cy = box_y + box_h / 2.0;
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                let col = (lx - box_x).floor() as i32;
                let row = (ly - box_y).floor() as i32;
                let gw = box_w.round().clamp(1.0, 100_000.0) as i32;
                let gh = box_h.round().clamp(1.0, 100_000.0) as i32;
                let rings = if outline.is_empty() {
                    None
                } else {
                    Some(outline.as_slice())
                };
                grad_at_ex(grad, col, row, gw, gh, rings)
            }
            FillSampler::Patt {
                patt,
                box_x,
                box_y,
                ang,
                flip_h,
                flip_v,
                cx,
                cy,
                dpi,
            } => {
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    *cx,
                    *cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                patt.color_alpha_at(
                    (lx - box_x).floor() as i32,
                    (ly - box_y).floor() as i32,
                    *dpi,
                )
            }
            FillSampler::Blip {
                image,
                crop,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                dest_x,
                dest_y,
                dest_w,
                dest_h,
                inset,
                tile,
            } => {
                if *box_w <= 0.0 || *box_h <= 0.0 {
                    return ([0, 0, 0], 0);
                }
                let cx = box_x + box_w / 2.0;
                let cy = box_y + box_h / 2.0;
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                if tile.is_some() || *inset {
                    let prepared = PreparedBlipRef {
                        image,
                        crop: *crop,
                        box_x: *box_x,
                        box_y: *box_y,
                        box_w: *box_w,
                        box_h: *box_h,
                        dest_x: *dest_x,
                        dest_y: *dest_y,
                        dest_w: *dest_w,
                        dest_h: *dest_h,
                        inset: *inset,
                        tile: tile.as_ref(),
                    };
                    return sample_prepared_blip_ref(&prepared, lx, ly).unwrap_or(([0, 0, 0], 0));
                }
                let u = ((lx - box_x) / box_w).clamp(0.0, 0.999_999);
                let v = ((ly - box_y) / box_h).clamp(0.0, 0.999_999);
                sample_rgba(image, u, v, *crop).unwrap_or(([0, 0, 0], 0))
            }
        }
    }
}

impl FillSampler {
    fn with_local_outline(mut self, rings: Vec<Vec<(f64, f64)>>) -> Self {
        if let FillSampler::Grad { outline, grad, .. } = &mut self {
            if matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
                *outline = rings;
            }
        }
        self
    }

    fn with_world_outline(
        self,
        rings: &[Vec<(f64, f64)>],
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
    ) -> Self {
        self.with_local_outline(world_rings_to_local(
            rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v,
        ))
    }

    fn with_ellipse_outline(self, w: f64, h: f64) -> Self {
        self.with_local_outline(vec![ellipse_local_ring(w, h)])
    }

    fn with_round_outline(self, w: f64, h: f64, radius: f64) -> Self {
        self.with_local_outline(vec![round_local_ring(w, h, radius)])
    }
}

fn shape_fill_sampler(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    dpi: RenderDpi,
) -> FillSampler {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(clr) = only_child(fill) {
            if let Some((color, alpha)) = color_rgba(pkg, part, clr) {
                return FillSampler::Solid { color, alpha };
            }
        }
        return FillSampler::None;
    }
    if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
        return FillSampler::Grad {
            grad,
            box_x,
            box_y,
            box_w,
            box_h,
            ang,
            flip_h,
            flip_v,
            outline: Vec::new(),
        };
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        if let Ok(patt) = parse_patt_fill(pkg, part, fill) {
            return FillSampler::Patt {
                patt,
                box_x,
                box_y,
                ang,
                flip_h,
                flip_v,
                cx: box_x + box_w / 2.0,
                cy: box_y + box_h / 2.0,
                dpi: dpi.get(),
            };
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        if let Ok(Some(prepared)) =
            prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)
        {
            return FillSampler::Blip {
                image: prepared.image,
                crop: prepared.crop,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                dest_x: prepared.dest_x,
                dest_y: prepared.dest_y,
                dest_w: prepared.dest_w,
                dest_h: prepared.dest_h,
                inset: prepared.inset,
                tile: prepared.tile,
            };
        }
    }
    FillSampler::None
}

fn theme_doc(pkg: &Package, master_part: &str) -> Option<crate::xml::Document> {
    let part = linked_part(pkg, master_part, "/theme").ok().flatten()?;
    super::list_pin::parse_part(pkg, &part).ok()
}

fn line_is_clear(sp_pr: &Element) -> bool {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return true;
    };
    ln.child_by_local("noFill").is_some()
        && ln.element_children().all(|child| {
            !matches!(
                child.local_name(),
                "solidFill" | "gradFill" | "pattFill" | "blipFill"
            )
        })
}

fn solid_fill_rgba(pkg: &Package, part: &str, fill: &Element) -> Option<([u8; 3], u8)> {
    if let Some(color) = opaque_rgb(fill) {
        return Some((color, 255));
    }
    color_rgba(pkg, part, only_child(fill)?)
}

fn solid_fill_rgb(pkg: &Package, part: &str, fill: &Element) -> Option<[u8; 3]> {
    let (color, alpha) = solid_fill_rgba(pkg, part, fill)?;
    (alpha == 255).then_some(color)
}

fn opaque_rgb(fill: &Element) -> Option<[u8; 3]> {
    let clr = fill.child_by_local("srgbClr")?;
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        if child.attr("val").unwrap_or("") != "100000" {
            return None;
        }
    }
    parse_rgb(clr.attr("val")?)
}

fn xfrm_box(xfrm: &Element) -> (i64, i64, i64, i64) {
    let off = xfrm.child_by_local("off");
    let ext = xfrm.child_by_local("ext");
    let num = |el: Option<&Element>, name: &str| {
        el.and_then(|node| node.attr(name))
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(0)
    };
    (num(off, "x"), num(off, "y"), num(ext, "cx"), num(ext, "cy"))
}

const RIGHT_ANGLE: i64 = 5_400_000;
const FULL_TURN: i64 = 21_600_000;

/// 绕矩形中心转 90 度的倍数。90 和 270 换成宽高对调后的外接矩形。
/// 转完落不到整数 EMU，或角度不是直角，就跳过。
fn non_right_angle(sp_pr: &Element) -> bool {
    let Some(raw) = sp_pr
        .child_by_local("xfrm")
        .and_then(|xfrm| xfrm.attr("rot"))
    else {
        return false;
    };
    raw.parse::<i64>()
        .ok()
        .is_some_and(|n| n.rem_euclid(FULL_TURN) % RIGHT_ANGLE != 0)
}

fn shape_has_text(sp: &Element) -> bool {
    fn walk(el: &Element) -> bool {
        if el.local_name() == "t" && !el.text_content().trim().is_empty() {
            return true;
        }
        el.element_children().any(walk)
    }
    walk(sp)
}

/// 没有描边的不透明纯色矩形，绕中心做非直角旋转。Windows 上走公开 GDI+ 变换填充。
fn paint_turned_rect_grad_or_blip(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<bool, Error> {
    if !rotated(sp_pr) {
        return Ok(false);
    }
    let has_grad = sp_pr.child_by_local("gradFill").is_some();
    let has_blip = sp_pr.child_by_local("blipFill").is_some();
    if !has_grad && !has_blip {
        return Ok(false);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(true);
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map = |px: f64, py: f64| {
        let mut qx = px;
        let mut qy = py;
        if flip_h {
            qx = 2.0 * cxp - qx;
        }
        if flip_v {
            qy = 2.0 * cyp - qy;
        }
        rotate_about(qx, qy, cxp, cyp, ang)
    };
    let ring = vec![
        map(xf, yf),
        map(xf + wf, yf),
        map(xf + wf, yf + hf),
        map(xf, yf + hf),
    ];
    let rings = [ring.clone()];
    if has_grad {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_rings_gradient(
                rgb, width, height, &rings, &grad, xf, yf, wf, hf, ang, flip_h, flip_v,
            );
        }
    } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_rings_blip(
            pkg, part, fill, rgb, width, height, dpi, &rings, xf, yf, wf, hf, ang, flip_h, flip_v,
        )?;
    }
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    overlay_turned_rect_line(
        pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
    )?;
    paint_rect_inner_and_tx(
        pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, effects, tx, ty, tw, th,
    );
    Ok(true)
}

fn paint_rotated_opaque_rect(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<bool, Error> {
    if !non_right_angle(sp_pr) {
        return Ok(false);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    if prst != "rect" {
        return Ok(false);
    }
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return Ok(false);
    }
    if !line_is_clear(sp_pr) {
        return Ok(false);
    }
    if crate::xml::attr_is_true(xfrm, "flipH") || crate::xml::attr_is_true(xfrm, "flipV") {
        return Ok(false);
    }
    if shape_has_text(sp) {
        return Ok(false);
    }
    let color = if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(fill) {
            color
        } else if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            color
        } else {
            return Ok(false);
        }
    } else {
        return Ok(false);
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx <= 0 || cy <= 0 {
        return Ok(false);
    }
    let raw = xfrm.attr("rot").and_then(|s| s.parse::<i64>().ok());
    let Some(n) = raw else {
        return Ok(false);
    };
    let deg = (n.rem_euclid(FULL_TURN) as f32) / 60_000.0;
    let painted = fill_device_rotated_rect(
        rgb,
        width,
        height,
        emu_f(x, dpi) as f32,
        emu_f(y, dpi) as f32,
        emu_f(cx, dpi) as f32,
        emu_f(cy, dpi) as f32,
        deg,
        color,
    );
    if painted {
        return Ok(true);
    }
    if cfg!(windows) {
        return Err(unsupported());
    }
    Ok(false)
}

fn turned_box(x: i64, y: i64, cx: i64, cy: i64, rot: Option<&str>) -> Option<(i64, i64, i64, i64)> {
    let Some(raw) = rot else {
        return Some((x, y, cx, cy));
    };
    let n: i64 = raw.parse().ok()?;
    let wrapped = n.rem_euclid(FULL_TURN);
    if wrapped % RIGHT_ANGLE != 0 {
        return None;
    }
    if (wrapped / RIGHT_ANGLE) % 2 == 0 {
        return Some((x, y, cx, cy));
    }
    let dx = cx - cy;
    let dy = cy - cx;
    if dx % 2 != 0 || dy % 2 != 0 {
        return None;
    }
    Some((x + dx / 2, y + dy / 2, cy, cx))
}

fn paint_blip_fill(
    pkg: &Package,
    slide_part: &str,
    fill: &Element,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    cover: impl Fn(i32, i32) -> u8,
) -> Result<(), Error> {
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    let Some(image) = load_blip_png(pkg, slide_part, fill, dpi)? else {
        return Ok(());
    };
    let crop = source_window(fill, image.w, image.h)?;
    let clip_x = dest_x;
    let clip_y = dest_y;
    let clip_x1 = dest_x.saturating_add_unsigned(dest_w);
    let clip_y1 = dest_y.saturating_add_unsigned(dest_h);
    let (dest_x, dest_y, dest_w, dest_h) = fill_rect_dest(fill, dest_x, dest_y, dest_w, dest_h)?;
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    let cover = |px: i32, py: i32| -> u8 {
        if px < clip_x || py < clip_y || px >= clip_x1 || py >= clip_y1 {
            0
        } else {
            cover(px, py)
        }
    };
    if let Some(tile) = parse_tile(fill, dpi)? {
        paint_tiled_image(
            rgb, width, height, dest_x, dest_y, dest_w, dest_h, &image, crop, tile, cover,
        )?;
        return Ok(());
    }
    paint_image_covered(
        rgb, width, height, dest_x, dest_y, dest_w, dest_h, &image, crop, cover,
    )?;
    Ok(())
}

fn load_blip_png(
    pkg: &Package,
    slide_part: &str,
    fill: &Element,
    dpi: RenderDpi,
) -> Result<Option<Rgba>, Error> {
    let Some(blip) = fill.child_by_local("blip") else {
        return Err(unsupported());
    };
    let Some(rid) = blip.attr_local("embed").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let part = opc::resolve_id(pkg, slide_part, rid)?;
    let bytes = pkg.get(&part)?;
    // 无法解码的媒体跳过该图，不因此整页失败。未知 blip 色变换仍由 apply_blip_effects 整页失败。
    let mut image = match decode_raster(bytes) {
        Ok(image) => image,
        Err(_) => return Ok(None),
    };
    apply_blip_effects(pkg, slide_part, &mut image, blip, dpi)?;
    Ok(Some(image))
}

fn blit_pic(
    pkg: &Package,
    slide_part: &str,
    pic: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let Some(fill) = pic.child_by_local("blipFill") else {
        return Err(unsupported());
    };
    let Some(image) = load_blip_png(pkg, slide_part, fill, dpi)? else {
        return Ok(());
    };
    let (x, y, cx, cy) = pic_box(pic, chain);
    let dest_w = emu_px(cx, dpi);
    let dest_h = emu_px(cy, dpi);
    if dest_w <= 0 || dest_h <= 0 {
        return Err(unsupported());
    }
    let dest_x = emu_px(x, dpi);
    let dest_y = emu_px(y, dpi);
    let dest_w = dest_w as u32;
    let dest_h = dest_h as u32;
    let crop = source_window(fill, image.w, image.h)?;
    let (flip_h, flip_v, rot) = pic_xfrm(pic)?;
    let tiled = parse_tile(fill, dpi)?;
    let moved = fill_rect_moves(fill);
    if (tiled.is_some() || moved) && (flip_h || flip_v || rot_is_on(rot)) {
        return paint_pic_tile_or_inset_turned(
            pkg, slide_part, pic, fill, rgb, width, height, dpi, dest_x, dest_y, dest_w, dest_h,
            flip_h, flip_v, rot,
        );
    }
    let (dest_x, dest_y, dest_w, dest_h) = fill_rect_dest(fill, dest_x, dest_y, dest_w, dest_h)?;
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    if let Some(sp_pr) = pic.child_by_local("spPr") {
        let effects = parse_shape_effects(pkg, slide_part, sp_pr)?;
        if !effects.is_empty()
            && paint_pic_effects(
                pkg, slide_part, sp_pr, rgb, width, height, dpi, &effects, &image, crop, dest_x,
                dest_y, dest_w, dest_h, flip_h, flip_v, rot,
            )?
        {
            paint_pic_inner_shadow(
                rgb, width, height, dpi, &effects, dest_x, dest_y, dest_w, dest_h, flip_h, flip_v,
                rot,
            );
            return Ok(());
        }
    }
    if let Some(tile) = tiled {
        paint_tiled_image(
            rgb,
            width,
            height,
            dest_x,
            dest_y,
            dest_w,
            dest_h,
            &image,
            crop,
            tile,
            |_, _| 255,
        )?;
        if let Some(sp_pr) = pic.child_by_local("spPr") {
            if let Ok(effects) = parse_shape_effects(pkg, slide_part, sp_pr) {
                paint_pic_inner_shadow(
                    rgb, width, height, dpi, &effects, dest_x, dest_y, dest_w, dest_h, flip_h,
                    flip_v, rot,
                );
            }
        }
        return Ok(());
    }
    if !flip_h && !flip_v && !rot_is_on(rot) {
        paint_image(
            rgb, width, height, dest_x, dest_y, dest_w, dest_h, &image, crop,
        )?;
        if let Some(sp_pr) = pic.child_by_local("spPr") {
            if let Ok(effects) = parse_shape_effects(pkg, slide_part, sp_pr) {
                paint_pic_inner_shadow(
                    rgb, width, height, dpi, &effects, dest_x, dest_y, dest_w, dest_h, flip_h,
                    flip_v, rot,
                );
            }
        }
        return Ok(());
    }
    let mut frame = raster_image(&image, crop, dest_x, dest_y, dest_w, dest_h)?;
    if flip_h || flip_v {
        flip_rgba(&mut frame, flip_h, flip_v);
    }
    let (out_x, out_y, out_w, out_h) = if rot_is_on(rot) {
        let (rw, rh, px) = rotate_rgba(&frame.px, frame.w, frame.h, rot)?;
        frame = Rgba { w: rw, h: rh, px };
        let cx = dest_x as f64 + f64::from(dest_w) / 2.0;
        let cy = dest_y as f64 + f64::from(dest_h) / 2.0;
        let ox = (cx - f64::from(rw) / 2.0).round() as i32;
        let oy = (cy - f64::from(rh) / 2.0).round() as i32;
        (ox, oy, rw, rh)
    } else {
        (dest_x, dest_y, dest_w, dest_h)
    };
    blit_image_window(
        rgb,
        width,
        height,
        out_x,
        out_y,
        out_w,
        out_h,
        &frame,
        0,
        0,
        |_, _| 255,
    );
    if let Some(sp_pr) = pic.child_by_local("spPr") {
        if let Ok(effects) = parse_shape_effects(pkg, slide_part, sp_pr) {
            paint_pic_inner_shadow(
                rgb, width, height, dpi, &effects, dest_x, dest_y, dest_w, dest_h, flip_h, flip_v,
                rot,
            );
        }
    }
    Ok(())
}

fn paint_pic_tile_or_inset_turned(
    pkg: &Package,
    slide_part: &str,
    pic: &Element,
    fill: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) -> Result<(), Error> {
    let box_x = f64::from(dest_x);
    let box_y = f64::from(dest_y);
    let box_w = f64::from(dest_w);
    let box_h = f64::from(dest_h);
    if box_w <= 0.0 || box_h <= 0.0 {
        return Ok(());
    }
    let ang = rot.to_radians();
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    let map = |px: f64, py: f64| {
        let mut qx = px;
        let mut qy = py;
        if flip_h {
            qx = 2.0 * cx - qx;
        }
        if flip_v {
            qy = 2.0 * cy - qy;
        }
        rotate_about(qx, qy, cx, cy, ang)
    };
    let ring = vec![
        map(box_x, box_y),
        map(box_x + box_w, box_y),
        map(box_x + box_w, box_y + box_h),
        map(box_x, box_y + box_h),
    ];
    if let Some(sp_pr) = pic.child_by_local("spPr") {
        let effects = parse_shape_effects(pkg, slide_part, sp_pr)?;
        if !effects.is_empty() {
            paint_rings_effects(
                pkg,
                slide_part,
                sp_pr,
                rgb,
                width,
                height,
                dpi,
                &effects,
                ang,
                std::slice::from_ref(&ring),
                box_x,
                box_y,
                box_w,
                box_h,
                flip_h,
                flip_v,
            );
        }
    }
    paint_rings_blip(
        pkg,
        slide_part,
        fill,
        rgb,
        width,
        height,
        dpi,
        std::slice::from_ref(&ring),
        box_x,
        box_y,
        box_w,
        box_h,
        ang,
        flip_h,
        flip_v,
    )?;
    if let Some(sp_pr) = pic.child_by_local("spPr") {
        if let Ok(effects) = parse_shape_effects(pkg, slide_part, sp_pr) {
            paint_pic_inner_shadow(
                rgb, width, height, dpi, &effects, dest_x, dest_y, dest_w, dest_h, flip_h, flip_v,
                rot,
            );
        }
    }
    Ok(())
}

/// 裁剪四边落到整像素时，返回原图上的这块。没有裁剪时返回 `None`。
/// 半像素百分比或空窗口让整页失败。目标尺寸是否等于裁完尺寸由绘制路径决定。
fn pic_xfrm(pic: &Element) -> Result<(bool, bool, f64), Error> {
    let Some(xfrm) = pic
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("xfrm"))
    else {
        return Ok((false, false, 0.0));
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let rot = match xfrm.attr("rot") {
        None => 0.0,
        Some(raw) => {
            let n: i64 = raw.parse().map_err(|_| unsupported())?;
            n as f64 / 60_000.0
        }
    };
    Ok((flip_h, flip_v, rot))
}

fn rot_is_on(deg: f64) -> bool {
    let mut deg = deg % 360.0;
    if deg < 0.0 {
        deg += 360.0;
    }
    deg >= 1e-9 && (deg - 360.0).abs() >= 1e-9
}

fn raster_image(
    image: &Rgba,
    crop: Option<CropBox>,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Rgba, Error> {
    let win = crop_window(crop, image);
    let Some((sx0, sy0, src_w, src_h)) = win.whole() else {
        return raster_frac_window(image, win, dest_x, dest_y, dest_w, dest_h);
    };
    if src_w == dest_w && src_h == dest_h {
        return extract_rgba(image, sx0, sy0, src_w, src_h);
    }
    if dest_w > MAX_PX || dest_h > MAX_PX {
        return Err(unsupported());
    }
    #[cfg(windows)]
    {
        let scaled = if sx0 == 0 && sy0 == 0 && src_w == image.w && src_h == image.h {
            scale_device_rgba(&image.px, image.w, image.h, dest_w, dest_h)
        } else {
            scale_device_rgba_window(
                &image.px, image.w, image.h, sx0, sy0, src_w, src_h, dest_x, dest_y, dest_w, dest_h,
            )
        };
        let Some(px) = scaled else {
            // 1x1 海报等源在部分 GDI+ 缩放路径上会失败，退回最近邻放大。
            let source = extract_rgba(image, sx0, sy0, src_w, src_h)?;
            return Ok(raster_nearest(&source, dest_w, dest_h));
        };
        Ok(Rgba {
            w: dest_w,
            h: dest_h,
            px,
        })
    }
    #[cfg(not(windows))]
    {
        let source = extract_rgba(image, sx0, sy0, src_w, src_h)?;
        if !image_is_opaque(&source) {
            return Err(unsupported());
        }
        Ok(raster_nearest(&source, dest_w, dest_h))
    }
}

fn extract_rgba(image: &Rgba, sx: u32, sy: u32, sw: u32, sh: u32) -> Result<Rgba, Error> {
    if sx.checked_add(sw).is_none_or(|end| end > image.w)
        || sy.checked_add(sh).is_none_or(|end| end > image.h)
    {
        return Err(unsupported());
    }
    if sx == 0 && sy == 0 && sw == image.w && sh == image.h {
        return Ok(Rgba {
            w: image.w,
            h: image.h,
            px: image.px.clone(),
        });
    }
    let mut px = Vec::with_capacity((sw as usize) * (sh as usize) * 4);
    for row in 0..sh {
        let i = (((sy + row) as usize) * (image.w as usize) + sx as usize) * 4;
        px.extend_from_slice(&image.px[i..i + (sw as usize) * 4]);
    }
    Ok(Rgba { w: sw, h: sh, px })
}

fn raster_nearest(image: &Rgba, dest_w: u32, dest_h: u32) -> Rgba {
    let mut px = vec![0u8; dest_w as usize * dest_h as usize * 4];
    for row in 0..dest_h {
        let sy = ((row as u64 * image.h as u64) / dest_h as u64).min(image.h as u64 - 1) as u32;
        for col in 0..dest_w {
            let sx = ((col as u64 * image.w as u64) / dest_w as u64).min(image.w as u64 - 1) as u32;
            let si = ((sy as usize) * (image.w as usize) + sx as usize) * 4;
            let di = ((row as usize) * (dest_w as usize) + col as usize) * 4;
            px[di..di + 4].copy_from_slice(&image.px[si..si + 4]);
        }
    }
    Rgba {
        w: dest_w,
        h: dest_h,
        px,
    }
}

fn flipped_rgba(image: &Rgba, flip_h: bool, flip_v: bool) -> Rgba {
    let mut out = Rgba {
        w: image.w,
        h: image.h,
        px: image.px.clone(),
    };
    flip_rgba(&mut out, flip_h, flip_v);
    out
}

fn flip_rgba(image: &mut Rgba, flip_h: bool, flip_v: bool) {
    if !flip_h && !flip_v {
        return;
    }
    let w = image.w as usize;
    let h = image.h as usize;
    let mut out = vec![0u8; image.px.len()];
    for y in 0..h {
        for x in 0..w {
            let sx = if flip_h { w - 1 - x } else { x };
            let sy = if flip_v { h - 1 - y } else { y };
            let si = (sy * w + sx) * 4;
            let di = (y * w + x) * 4;
            out[di..di + 4].copy_from_slice(&image.px[si..si + 4]);
        }
    }
    image.px = out;
}

/// 把 RGBA 绕中心顺时针旋转。DrawingML 的 rot 是顺时针，屏幕 y 向下。
fn rotate_rgba(
    src: &[u8],
    width: u32,
    height: u32,
    deg: f64,
) -> Result<(u32, u32, Vec<u8>), Error> {
    let expect = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    let mut deg = deg % 360.0;
    if deg < 0.0 {
        deg += 360.0;
    }
    if deg < 1e-9 || (deg - 360.0).abs() < 1e-9 {
        return Ok((width, height, src.to_vec()));
    }
    let rad = deg.to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let cx = f64::from(width) / 2.0;
    let cy = f64::from(height) / 2.0;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in [
        (0.0, 0.0),
        (f64::from(width), 0.0),
        (0.0, f64::from(height)),
        (f64::from(width), f64::from(height)),
    ] {
        let dx = x - cx;
        let dy = y - cy;
        let rx = cx + dx * cos - dy * sin;
        let ry = cy + dx * sin + dy * cos;
        min_x = min_x.min(rx);
        min_y = min_y.min(ry);
        max_x = max_x.max(rx);
        max_y = max_y.max(ry);
    }
    let out_w = (max_x.ceil() - min_x.floor()).max(1.0) as u32;
    let out_h = (max_y.ceil() - min_y.floor()).max(1.0) as u32;
    if u64::from(out_w).saturating_mul(u64::from(out_h))
        > u64::from(MAX_PX).saturating_mul(u64::from(MAX_PX))
    {
        return Err(unsupported());
    }
    let mut out = vec![0u8; out_w as usize * out_h as usize * 4];
    let (icos, isin) = (cos, -sin);
    let ocx = f64::from(out_w) / 2.0;
    let ocy = f64::from(out_h) / 2.0;
    for y in 0..out_h {
        for x in 0..out_w {
            let dx = f64::from(x) + 0.5 - ocx;
            let dy = f64::from(y) + 0.5 - ocy;
            let sx = cx + dx * icos - dy * isin - 0.5;
            let sy = cy + dx * isin + dy * icos - 0.5;
            let pix = sample_rgba_at(src, width, height, sx, sy);
            if pix[3] == 0 {
                continue;
            }
            let i = (y as usize * out_w as usize + x as usize) * 4;
            out[i..i + 4].copy_from_slice(&pix);
        }
    }
    Ok((out_w, out_h, out))
}

fn sample_rgba_at(src: &[u8], width: u32, height: u32, x: f64, y: f64) -> [u8; 4] {
    if width == 0 || height == 0 {
        return [0, 0, 0, 0];
    }
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let p00 = sample_rgba_clamp(src, width, height, x0, y0);
    let p10 = sample_rgba_clamp(src, width, height, x1, y0);
    let p01 = sample_rgba_clamp(src, width, height, x0, y1);
    let p11 = sample_rgba_clamp(src, width, height, x1, y1);
    let mut out = [0u8; 4];
    for k in 0..4 {
        let v = (1.0 - fx) * (1.0 - fy) * f64::from(p00[k])
            + fx * (1.0 - fy) * f64::from(p10[k])
            + (1.0 - fx) * fy * f64::from(p01[k])
            + fx * fy * f64::from(p11[k]);
        out[k] = v.round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn sample_rgba_clamp(src: &[u8], width: u32, height: u32, x: i64, y: i64) -> [u8; 4] {
    if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
        return [0, 0, 0, 0];
    }
    let i = (y as usize * width as usize + x as usize) * 4;
    [src[i], src[i + 1], src[i + 2], src[i + 3]]
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CropBox {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl CropBox {
    fn from_whole(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self {
            x: f64::from(x),
            y: f64::from(y),
            w: f64::from(w),
            h: f64::from(h),
        }
    }

    fn whole(self) -> Option<(u32, u32, u32, u32)> {
        let u = |v: f64| -> Option<u32> {
            if v.is_finite() && v >= 0.0 && v <= f64::from(u32::MAX) && v.fract() == 0.0 {
                Some(v as u32)
            } else {
                None
            }
        };
        Some((u(self.x)?, u(self.y)?, u(self.w)?, u(self.h)?))
    }
}

fn crop_window(crop: Option<CropBox>, image: &Rgba) -> CropBox {
    crop.unwrap_or(CropBox::from_whole(0, 0, image.w, image.h))
}

fn percent_f(pct: i64, extent: u32) -> f64 {
    (pct as f64) * f64::from(extent) / 100_000.0
}

fn scale_bilinear_window(image: &Rgba, win: CropBox, dest_w: u32, dest_h: u32) -> Rgba {
    let mut px = vec![0u8; dest_w as usize * dest_h as usize * 4];
    if dest_w == 0 || dest_h == 0 || win.w <= 0.0 || win.h <= 0.0 {
        return Rgba {
            w: dest_w,
            h: dest_h,
            px,
        };
    }
    for row in 0..dest_h {
        let sy = win.y + (f64::from(row) + 0.5) * win.h / f64::from(dest_h) - 0.5;
        for col in 0..dest_w {
            let sx = win.x + (f64::from(col) + 0.5) * win.w / f64::from(dest_w) - 0.5;
            let pix = sample_rgba_at(&image.px, image.w, image.h, sx, sy);
            let di = (row as usize * dest_w as usize + col as usize) * 4;
            px[di..di + 4].copy_from_slice(&pix);
        }
    }
    Rgba {
        w: dest_w,
        h: dest_h,
        px,
    }
}

// dest_x / dest_y 只参与 Windows 的 GDI+ 相位。其它平台走双线性缩放，不读这两个参数。
#[cfg_attr(not(windows), allow(unused_variables))]
fn raster_frac_window(
    image: &Rgba,
    win: CropBox,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Rgba, Error> {
    if dest_w == 0 || dest_h == 0 {
        return Ok(Rgba {
            w: dest_w,
            h: dest_h,
            px: Vec::new(),
        });
    }
    if dest_w > MAX_PX || dest_h > MAX_PX || win.w <= 0.0 || win.h <= 0.0 {
        return Err(unsupported());
    }
    #[cfg(windows)]
    if let Some(px) = scale_device_rgba_window_f(
        &image.px, image.w, image.h, win.x, win.y, win.w, win.h, dest_x, dest_y, dest_w, dest_h,
    ) {
        return Ok(Rgba {
            w: dest_w,
            h: dest_h,
            px,
        });
    }
    Ok(scale_bilinear_window(image, win, dest_w, dest_h))
}

fn source_window(el: &Element, image_w: u32, image_h: u32) -> Result<Option<CropBox>, Error> {
    let fill = if el.local_name() == "blipFill" {
        el
    } else if let Some(fill) = el.child_by_local("blipFill") {
        fill
    } else {
        return Ok(None);
    };
    let Some(rect) = fill.child_by_local("srcRect") else {
        return Ok(None);
    };
    let (l, t, r, b) = (
        percent_attr(rect, "l")?,
        percent_attr(rect, "t")?,
        percent_attr(rect, "r")?,
        percent_attr(rect, "b")?,
    );
    if l == 0 && t == 0 && r == 0 && b == 0 {
        return Ok(None);
    }
    if let (Some(left), Some(top), Some(right), Some(bottom)) = (
        percent_px(l, image_w),
        percent_px(t, image_h),
        percent_px(r, image_w),
        percent_px(b, image_h),
    ) {
        if let (Some(src_w), Some(src_h)) = (
            image_w.checked_sub(left).and_then(|w| w.checked_sub(right)),
            image_h.checked_sub(top).and_then(|h| h.checked_sub(bottom)),
        ) {
            if src_w > 0 && src_h > 0 {
                return Ok(Some(CropBox::from_whole(left, top, src_w, src_h)));
            }
        }
    }
    // 对不齐或向外的 srcRect 仍画，用浮点源窗口交给 GDI+ / 双线性，不再整页失败。
    let left = percent_f(l, image_w);
    let top = percent_f(t, image_h);
    let right = percent_f(r, image_w);
    let bottom = percent_f(b, image_h);
    let src_w = f64::from(image_w) - left - right;
    let src_h = f64::from(image_h) - top - bottom;
    if !src_w.is_finite() || !src_h.is_finite() || src_w <= 0.0 || src_h <= 0.0 {
        return Err(unsupported());
    }
    Ok(Some(CropBox {
        x: left,
        y: top,
        w: src_w,
        h: src_h,
    }))
}

fn percent_attr(el: &Element, name: &str) -> Result<i64, Error> {
    match el.attr(name) {
        None => Ok(0),
        Some(raw) => raw.parse().map_err(|_| unsupported()),
    }
}

/// 百分比换成像素。离整像素超过半个百分比量化步长时不认。
fn percent_px(pct: i64, extent: u32) -> Option<u32> {
    if pct < 0 {
        return None;
    }
    let prod = i128::from(pct) * i128::from(extent);
    let n = (prod + 50_000) / 100_000;
    let err = (prod - n * 100_000).abs();
    if err * 2 > i128::from(extent) || n > i128::from(extent) {
        return None;
    }
    Some(n as u32)
}

fn fill_rect_moves(fill: &Element) -> bool {
    let Some(rect) = fill
        .child_by_local("stretch")
        .and_then(|stretch| stretch.child_by_local("fillRect"))
    else {
        return false;
    };
    ["l", "t", "r", "b"].iter().any(|name| {
        rect.attr(name)
            .is_some_and(|raw| raw.parse::<i64>().ok() != Some(0))
    })
}

fn parse_i64_attr(el: &Element, name: &str) -> Result<Option<i64>, Error> {
    match el.attr(name) {
        None => Ok(None),
        Some(raw) => raw.trim().parse().map(Some).map_err(|_| unsupported()),
    }
}

fn percent_round(pct: i64, extent: u32) -> i32 {
    let prod = i128::from(pct) * i128::from(extent);
    let n = if prod >= 0 {
        (prod + 50_000) / 100_000
    } else {
        (prod - 50_000) / 100_000
    };
    n.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

/// `fillRect` 把图画进偏移后的目标框。负偏移会把目标框扩出形状，由调用方裁到形状内。
fn fill_rect_dest(
    fill: &Element,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
) -> Result<(i32, i32, u32, u32), Error> {
    let Some(rect) = fill
        .child_by_local("stretch")
        .and_then(|stretch| stretch.child_by_local("fillRect"))
    else {
        return Ok((dest_x, dest_y, dest_w, dest_h));
    };
    let l = parse_i64_attr(rect, "l")?.unwrap_or(0);
    let t = parse_i64_attr(rect, "t")?.unwrap_or(0);
    let r = parse_i64_attr(rect, "r")?.unwrap_or(0);
    let b = parse_i64_attr(rect, "b")?.unwrap_or(0);
    let left = percent_round(l, dest_w);
    let top = percent_round(t, dest_h);
    let right = percent_round(r, dest_w);
    let bottom = percent_round(b, dest_h);
    let out_w = i64::from(dest_w) - i64::from(left) - i64::from(right);
    let out_h = i64::from(dest_h) - i64::from(top) - i64::from(bottom);
    if out_w <= 0 || out_h <= 0 {
        return Ok((dest_x, dest_y, 0, 0));
    }
    if out_w > i64::from(u32::MAX) || out_h > i64::from(u32::MAX) {
        return Err(unsupported());
    }
    Ok((
        dest_x.saturating_add(left),
        dest_y.saturating_add(top),
        out_w as u32,
        out_h as u32,
    ))
}

#[derive(Clone, Copy)]
enum TileAlign {
    Tl,
    T,
    Tr,
    L,
    Ctr,
    R,
    Bl,
    B,
    Br,
}

struct TileSpec {
    tx: i32,
    ty: i32,
    sx: i64,
    sy: i64,
    algn: TileAlign,
    flip_x: bool,
    flip_y: bool,
}

fn parse_tile(fill: &Element, dpi: RenderDpi) -> Result<Option<TileSpec>, Error> {
    let Some(tile) = fill.child_by_local("tile") else {
        return Ok(None);
    };
    let (flip_x, flip_y) = match tile.attr("flip").map(str::trim) {
        None | Some("") | Some("none") => (false, false),
        Some("x") => (true, false),
        Some("y") => (false, true),
        Some("xy") => (true, true),
        Some(_) => return Err(unsupported()),
    };
    let sx = parse_i64_attr(tile, "sx")?.unwrap_or(100_000);
    let sy = parse_i64_attr(tile, "sy")?.unwrap_or(100_000);
    if !(1..=10_000_000).contains(&sx) || !(1..=10_000_000).contains(&sy) {
        return Err(unsupported());
    }
    let tx = emu_px(parse_i64_attr(tile, "tx")?.unwrap_or(0), dpi);
    let ty = emu_px(parse_i64_attr(tile, "ty")?.unwrap_or(0), dpi);
    let algn = match tile.attr("algn").map(str::trim) {
        None | Some("") | Some("tl") => TileAlign::Tl,
        Some("t") => TileAlign::T,
        Some("tr") => TileAlign::Tr,
        Some("l") => TileAlign::L,
        Some("ctr") => TileAlign::Ctr,
        Some("r") => TileAlign::R,
        Some("bl") => TileAlign::Bl,
        Some("b") => TileAlign::B,
        Some("br") => TileAlign::Br,
        Some(_) => return Err(unsupported()),
    };
    Ok(Some(TileSpec {
        tx,
        ty,
        sx,
        sy,
        algn,
        flip_x,
        flip_y,
    }))
}

fn div_floor(a: i32, b: i32) -> i32 {
    if b <= 0 {
        return 0;
    }
    if a >= 0 {
        a / b
    } else if a % b == 0 {
        a / b
    } else {
        a / b - 1
    }
}

fn tile_origin(
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    tile_w: u32,
    tile_h: u32,
    tile: &TileSpec,
) -> (i32, i32) {
    let dw = dest_w as i32;
    let dh = dest_h as i32;
    let tw = tile_w as i32;
    let th = tile_h as i32;
    let (ox, oy) = match tile.algn {
        TileAlign::Tl => (dest_x, dest_y),
        TileAlign::T => (dest_x + (dw - tw) / 2, dest_y),
        TileAlign::Tr => (dest_x + dw - tw, dest_y),
        TileAlign::L => (dest_x, dest_y + (dh - th) / 2),
        TileAlign::Ctr => (dest_x + (dw - tw) / 2, dest_y + (dh - th) / 2),
        TileAlign::R => (dest_x + dw - tw, dest_y + (dh - th) / 2),
        TileAlign::Bl => (dest_x, dest_y + dh - th),
        TileAlign::B => (dest_x + (dw - tw) / 2, dest_y + dh - th),
        TileAlign::Br => (dest_x + dw - tw, dest_y + dh - th),
    };
    (ox + tile.tx, oy + tile.ty)
}

#[derive(Clone)]
struct PreparedTile {
    img: Rgba,
    ox: i32,
    oy: i32,
    tw: i32,
    th: i32,
    flip_x: bool,
    flip_y: bool,
}

struct PreparedBlip {
    image: Rgba,
    crop: Option<CropBox>,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    inset: bool,
    tile: Option<PreparedTile>,
}

struct PreparedBlipRef<'a> {
    image: &'a Rgba,
    crop: Option<CropBox>,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    inset: bool,
    tile: Option<&'a PreparedTile>,
}

fn box_dest(box_x: f64, box_y: f64, box_w: f64, box_h: f64) -> (i32, i32, u32, u32) {
    let dest_x = box_x.round() as i32;
    let dest_y = box_y.round() as i32;
    let dest_w = box_w.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    let dest_h = box_h.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    (dest_x, dest_y, dest_w, dest_h)
}

fn prepare_blip_fill(
    pkg: &Package,
    part: &str,
    fill: &Element,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    dpi: RenderDpi,
) -> Result<Option<PreparedBlip>, Error> {
    let Some(image) = load_blip_png(pkg, part, fill, dpi)? else {
        return Ok(None);
    };
    let crop = source_window(fill, image.w, image.h)?;
    let (dest_x, dest_y, dest_w, dest_h) = box_dest(box_x, box_y, box_w, box_h);
    let (dest_x, dest_y, dest_w, dest_h) = fill_rect_dest(fill, dest_x, dest_y, dest_w, dest_h)?;
    let tile = match parse_tile(fill, dpi)? {
        Some(spec) => Some(prepare_tile(
            &image, crop, dest_x, dest_y, dest_w, dest_h, spec,
        )?),
        None => None,
    };
    Ok(Some(PreparedBlip {
        image,
        crop,
        box_x,
        box_y,
        box_w,
        box_h,
        dest_x,
        dest_y,
        dest_w,
        dest_h,
        inset: fill_rect_moves(fill),
        tile,
    }))
}

fn prepare_tile(
    image: &Rgba,
    crop: Option<CropBox>,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    tile: TileSpec,
) -> Result<PreparedTile, Error> {
    let win = crop_window(crop, image);
    let (tile_w, tile_h, tile_img) = if let Some((sx0, sy0, src_w, src_h)) = win.whole() {
        let tile_w = ((i128::from(src_w) * i128::from(tile.sx) + 50_000) / 100_000) as i64;
        let tile_h = ((i128::from(src_h) * i128::from(tile.sy) + 50_000) / 100_000) as i64;
        if tile_w < 1 || tile_h < 1 || tile_w as u32 > MAX_PX || tile_h as u32 > MAX_PX {
            return Err(unsupported());
        }
        let tile_w = tile_w as u32;
        let tile_h = tile_h as u32;
        let tile_img = if tile_w == src_w && tile_h == src_h {
            extract_rgba(image, sx0, sy0, src_w, src_h)?
        } else {
            raster_image(image, crop, dest_x, dest_y, tile_w, tile_h)?
        };
        (tile_w, tile_h, tile_img)
    } else {
        let tile_w = ((win.w * (tile.sx as f64) + 50_000.0) / 100_000.0).round() as i64;
        let tile_h = ((win.h * (tile.sy as f64) + 50_000.0) / 100_000.0).round() as i64;
        if tile_w < 1 || tile_h < 1 || tile_w as u32 > MAX_PX || tile_h as u32 > MAX_PX {
            return Err(unsupported());
        }
        let tile_w = tile_w as u32;
        let tile_h = tile_h as u32;
        (
            tile_w,
            tile_h,
            raster_frac_window(image, win, dest_x, dest_y, tile_w, tile_h)?,
        )
    };
    let (ox, oy) = tile_origin(dest_x, dest_y, dest_w, dest_h, tile_w, tile_h, &tile);
    Ok(PreparedTile {
        img: tile_img,
        ox,
        oy,
        tw: tile_w as i32,
        th: tile_h as i32,
        flip_x: tile.flip_x,
        flip_y: tile.flip_y,
    })
}

fn sample_prepared_blip(prepared: &PreparedBlip, lx: f64, ly: f64) -> Option<([u8; 3], u8)> {
    sample_prepared_blip_ref(
        &PreparedBlipRef {
            image: &prepared.image,
            crop: prepared.crop,
            box_x: prepared.box_x,
            box_y: prepared.box_y,
            box_w: prepared.box_w,
            box_h: prepared.box_h,
            dest_x: prepared.dest_x,
            dest_y: prepared.dest_y,
            dest_w: prepared.dest_w,
            dest_h: prepared.dest_h,
            inset: prepared.inset,
            tile: prepared.tile.as_ref(),
        },
        lx,
        ly,
    )
}

fn sample_prepared_blip_ref(
    prepared: &PreparedBlipRef<'_>,
    lx: f64,
    ly: f64,
) -> Option<([u8; 3], u8)> {
    if let Some(tile) = prepared.tile {
        if prepared.dest_w == 0 || prepared.dest_h == 0 || tile.tw <= 0 || tile.th <= 0 {
            return None;
        }
        let lx_i = lx.floor() as i32;
        let ly_i = ly.floor() as i32;
        if lx_i < prepared.dest_x || ly_i < prepared.dest_y {
            return None;
        }
        if lx_i >= prepared.dest_x.saturating_add_unsigned(prepared.dest_w) {
            return None;
        }
        if ly_i >= prepared.dest_y.saturating_add_unsigned(prepared.dest_h) {
            return None;
        }
        let sx0 = (lx_i - tile.ox).rem_euclid(tile.tw);
        let sy0 = (ly_i - tile.oy).rem_euclid(tile.th);
        let col = div_floor(lx_i - tile.ox, tile.tw);
        let row = div_floor(ly_i - tile.oy, tile.th);
        let mut sx = sx0 as u32;
        let mut sy = sy0 as u32;
        if tile.flip_x && col.rem_euclid(2) != 0 {
            sx = (tile.tw as u32).saturating_sub(1).saturating_sub(sx);
        }
        if tile.flip_y && row.rem_euclid(2) != 0 {
            sy = (tile.th as u32).saturating_sub(1).saturating_sub(sy);
        }
        return rgba_pixel(&tile.img, sx, sy);
    }
    if prepared.inset {
        if prepared.dest_w == 0 || prepared.dest_h == 0 {
            return None;
        }
        let u = (lx - f64::from(prepared.dest_x)) / f64::from(prepared.dest_w);
        let v = (ly - f64::from(prepared.dest_y)) / f64::from(prepared.dest_h);
        return sample_rgba(prepared.image, u, v, prepared.crop);
    }
    if prepared.box_w <= 0.0 || prepared.box_h <= 0.0 {
        return None;
    }
    let u = (lx - prepared.box_x) / prepared.box_w;
    let v = (ly - prepared.box_y) / prepared.box_h;
    sample_rgba(prepared.image, u, v, prepared.crop)
}

fn rgba_pixel(image: &Rgba, x: u32, y: u32) -> Option<([u8; 3], u8)> {
    if x >= image.w || y >= image.h {
        return None;
    }
    let i = ((y * image.w + x) * 4) as usize;
    if i + 3 >= image.px.len() {
        return None;
    }
    Some((
        [image.px[i], image.px[i + 1], image.px[i + 2]],
        image.px[i + 3],
    ))
}

fn paint_tiled_image(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    image: &Rgba,
    crop: Option<CropBox>,
    tile: TileSpec,
    cover: impl Fn(i32, i32) -> u8,
) -> Result<(), Error> {
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    let prepared = prepare_tile(image, crop, dest_x, dest_y, dest_w, dest_h, tile)?;
    let tw = prepared.tw;
    let th = prepared.th;
    let ox = prepared.ox;
    let oy = prepared.oy;
    let tile_w = tw as u32;
    let tile_h = th as u32;
    let tile_img = &prepared.img;
    let tile_x = flipped_rgba(tile_img, true, false);
    let tile_y = flipped_rgba(tile_img, false, true);
    let tile_xy = flipped_rgba(tile_img, true, true);
    let col0 = div_floor(dest_x - ox, tw);
    let row0 = div_floor(dest_y - oy, th);
    let col1 = div_floor(
        dest_x.saturating_add_unsigned(dest_w).saturating_sub(1) - ox,
        tw,
    );
    let row1 = div_floor(
        dest_y.saturating_add_unsigned(dest_h).saturating_sub(1) - oy,
        th,
    );
    for row in row0..=row1 {
        for col in col0..=col1 {
            let Some(tx) = ox.checked_add(col.checked_mul(tw).ok_or_else(unsupported)?) else {
                continue;
            };
            let Some(ty) = oy.checked_add(row.checked_mul(th).ok_or_else(unsupported)?) else {
                continue;
            };
            let fx = prepared.flip_x && col.rem_euclid(2) != 0;
            let fy = prepared.flip_y && row.rem_euclid(2) != 0;
            let src = match (fx, fy) {
                (false, false) => tile_img,
                (true, false) => &tile_x,
                (false, true) => &tile_y,
                (true, true) => &tile_xy,
            };
            blit_tile_clipped(
                rgb, width, height, dest_x, dest_y, dest_w, dest_h, tx, ty, tile_w, tile_h, src,
                &cover,
            );
        }
    }
    Ok(())
}

fn blit_tile_clipped(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    clip_x: i32,
    clip_y: i32,
    clip_w: u32,
    clip_h: u32,
    tile_x: i32,
    tile_y: i32,
    tile_w: u32,
    tile_h: u32,
    image: &Rgba,
    cover: &impl Fn(i32, i32) -> u8,
) {
    let clip_x1 = clip_x.saturating_add_unsigned(clip_w);
    let clip_y1 = clip_y.saturating_add_unsigned(clip_h);
    let tile_x1 = tile_x.saturating_add_unsigned(tile_w);
    let tile_y1 = tile_y.saturating_add_unsigned(tile_h);
    let x0 = tile_x.max(clip_x);
    let y0 = tile_y.max(clip_y);
    let x1 = tile_x1.min(clip_x1);
    let y1 = tile_y1.min(clip_y1);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let sx0 = (x0 - tile_x) as u32;
    let sy0 = (y0 - tile_y) as u32;
    blit_image_window(
        rgb,
        width,
        height,
        x0,
        y0,
        (x1 - x0) as u32,
        (y1 - y0) as u32,
        image,
        sx0,
        sy0,
        cover,
    );
}

fn apply_blip_effects(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    blip: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let fill = image.clone();
    let ctx = EffectRefCtx::from_root(blip, &fill);
    for child in blip.element_children() {
        if is_named_definition(child, &ctx) {
            continue;
        }
        match child.local_name() {
            "extLst" => {}
            "grayscl" => grayscale_image(image),
            "lumMod" => {
                let amt = parse_i64_attr(child, "val")?.unwrap_or(100_000);
                apply_lum(image, amt, 0);
            }
            "lumOff" => {
                let amt = parse_i64_attr(child, "val")?.unwrap_or(0);
                apply_lum(image, 100_000, amt);
            }
            "alphaModFix" => {
                let amt = parse_i64_attr(child, "amt")?.unwrap_or(100_000);
                apply_alpha_mod(image, amt);
            }
            "duotone" => apply_duotone(pkg, part, image, child)?,
            "biLevel" => {
                let thresh = parse_i64_attr(child, "thresh")?.unwrap_or(50_000);
                apply_bilevel(image, thresh);
            }
            "clrRepl" => apply_clr_repl(pkg, part, image, child)?,
            "blur" => apply_blip_blur(image, child, dpi)?,
            "clrChange" => apply_clr_change(pkg, part, image, child)?,
            "fillOverlay" => apply_fill_overlay(pkg, part, image, child, dpi)?,
            "alphaBiLevel" => {
                let thresh = parse_i64_attr(child, "thresh")?.unwrap_or(50_000);
                apply_alpha_bilevel(image, thresh);
            }
            "alphaMod" => apply_alpha_modulate(pkg, part, image, child, dpi, &ctx)?,
            "alphaOutset" => apply_alpha_outset(image, child, dpi)?,
            "lum" => apply_blip_lum(image, child),
            "tint" => apply_blip_tint(image, child)?,
            "hsl" => apply_blip_hsl(image, child)?,
            "alphaCeiling" => apply_alpha_ceiling(image),
            "alphaFloor" => apply_alpha_floor(image),
            "alphaInv" => apply_alpha_inv(image),
            "alphaRepl" => apply_alpha_repl(image, child)?,
            "effect" | "cont" | "effectDag" | "softEdge" | "glow" | "outerShdw" | "innerShdw"
            | "prstShdw" | "reflection" | "relOff" | "xfrm" | "blend" => {
                apply_alpha_mod_step(pkg, part, image, child, dpi, &ctx)?;
            }
            // 未知 blip 色变换或效果：跳过该子项，继续画这张图和其余页面。
            _ => {}
        }
    }
    Ok(())
}

fn apply_duotone(pkg: &Package, part: &str, image: &mut Rgba, duo: &Element) -> Result<(), Error> {
    let colors: Vec<&Element> = duo.element_children().collect();
    if colors.len() != 2 {
        return Err(unsupported());
    }
    let c0 = duotone_color(pkg, part, colors[0])?;
    let c1 = duotone_color(pkg, part, colors[1])?;
    for px in image.px.as_chunks_mut::<4>().0 {
        let y =
            (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29 + 128) / 256;
        let y = y.min(255);
        px[0] = mix_channel(c0[0], c1[0], y);
        px[1] = mix_channel(c0[1], c1[1], y);
        px[2] = mix_channel(c0[2], c1[2], y);
    }
    Ok(())
}

fn mix_channel(a: u8, b: u8, t: u32) -> u8 {
    ((u32::from(a) * (255 - t) + u32::from(b) * t + 127) / 255) as u8
}

fn duotone_color(pkg: &Package, part: &str, clr: &Element) -> Result<[u8; 3], Error> {
    color_rgba(pkg, part, clr)
        .map(|(rgb, _)| rgb)
        .ok_or_else(unsupported)
}

fn apply_bilevel(image: &mut Rgba, thresh: i64) {
    let cut = ((thresh.clamp(0, 100_000) * 255 + 50_000) / 100_000) as u32;
    for px in image.px.as_chunks_mut::<4>().0 {
        let y =
            (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29 + 128) / 256;
        let v = if y >= cut { 255 } else { 0 };
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
}

fn apply_clr_repl(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    repl: &Element,
) -> Result<(), Error> {
    let mut color = None;
    for child in repl.element_children() {
        if let Some((rgb, _)) = color_rgba(pkg, part, child) {
            color = Some(rgb);
            break;
        }
    }
    let color = color.ok_or_else(unsupported)?;
    for px in image.px.as_chunks_mut::<4>().0 {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
    }
    Ok(())
}

fn first_rgba(pkg: &Package, part: &str, el: &Element) -> Option<([u8; 3], u8)> {
    if let Some(rgba) = color_rgba(pkg, part, el) {
        return Some(rgba);
    }
    for child in el.element_children() {
        if let Some(rgba) = color_rgba(pkg, part, child) {
            return Some(rgba);
        }
    }
    None
}

fn attr_on(el: &Element, name: &str, default: bool) -> bool {
    match el.attr(name) {
        None => default,
        Some(val) => crate::xml::attr_is_true(el, name) || val == "1",
    }
}

fn apply_blip_blur(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let rad_emu = parse_i64_attr(node, "rad")?.unwrap_or(0).max(0);
    let grow = attr_on(node, "grow", false);
    let rad = dpi.emu_to_px_f(rad_emu as f64).round() as i32;
    let rad = rad.clamp(0, 128);
    if grow && rad > 0 {
        pad_rgba(image, rad as u32);
    }
    if rad > 0 {
        box_blur_rgba(image, rad);
    }
    Ok(())
}

fn pad_rgba(image: &mut Rgba, pad: u32) {
    let (w, h) = (image.w, image.h);
    let nw = w + pad * 2;
    let nh = h + pad * 2;
    let mut out = vec![0u8; (nw as usize) * (nh as usize) * 4];
    for y in 0..h {
        let src = (y as usize) * (w as usize) * 4;
        let dst = ((y + pad) as usize * nw as usize + pad as usize) * 4;
        out[dst..dst + (w as usize) * 4].copy_from_slice(&image.px[src..src + (w as usize) * 4]);
    }
    image.w = nw;
    image.h = nh;
    image.px = out;
}

fn box_blur_rgba(image: &mut Rgba, radius: i32) {
    let w = image.w;
    let h = image.h;
    if w == 0 || h == 0 || radius <= 0 {
        return;
    }
    let src = image.px.clone();
    let pass = box_blur_rgba_pass(w, h, &src, radius);
    image.px = box_blur_rgba_pass(w, h, &pass, radius);
}

fn box_blur_rgba_pass(w: u32, h: u32, src: &[u8], radius: i32) -> Vec<u8> {
    let (wi, hi) = (w as i32, h as i32);
    let denom = 2 * radius + 1;
    let sample = |buf: &[u8], x: i32, y: i32, c: usize| -> i32 {
        if x < 0 || y < 0 || x >= wi || y >= hi {
            return 0;
        }
        buf[((y as u32 * w + x as u32) as usize) * 4 + c] as i32
    };
    let mut tmp = vec![0u8; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut acc = [0i32; 4];
            for k in -radius..=radius {
                for c in 0..4 {
                    acc[c] += sample(src, x + k, y, c);
                }
            }
            let o = ((y as u32 * w + x as u32) as usize) * 4;
            for c in 0..4 {
                tmp[o + c] = (acc[c] / denom).clamp(0, 255) as u8;
            }
        }
    }
    let mut out = vec![0u8; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut acc = [0i32; 4];
            for k in -radius..=radius {
                for c in 0..4 {
                    acc[c] += sample(&tmp, x, y + k, c);
                }
            }
            let o = ((y as u32 * w + x as u32) as usize) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / denom).clamp(0, 255) as u8;
            }
        }
    }
    out
}

fn apply_clr_change(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
) -> Result<(), Error> {
    let use_a = attr_on(node, "useA", true);
    let from_el = node.child_by_local("clrFrom").ok_or_else(unsupported)?;
    let to_el = node.child_by_local("clrTo").ok_or_else(unsupported)?;
    let (from_rgb, from_a) = first_rgba(pkg, part, from_el).ok_or_else(unsupported)?;
    let (to_rgb, to_a) = first_rgba(pkg, part, to_el).ok_or_else(unsupported)?;
    for px in image.px.as_chunks_mut::<4>().0 {
        let rgb_hit = px[0] == from_rgb[0] && px[1] == from_rgb[1] && px[2] == from_rgb[2];
        let hit = if use_a {
            rgb_hit && px[3] == from_a
        } else {
            rgb_hit
        };
        if hit {
            px[0] = to_rgb[0];
            px[1] = to_rgb[1];
            px[2] = to_rgb[2];
            if use_a {
                px[3] = to_a;
            }
        }
    }
    Ok(())
}

fn apply_fill_overlay(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if node.child_by_local("noFill").is_some() {
        return Ok(());
    }
    let blend = node.attr("blend").unwrap_or("over");
    if !matches!(blend, "over" | "mult" | "screen" | "darken" | "lighten") {
        return Err(unsupported());
    }
    if node.child_by_local("grpFill").is_some() {
        // 官方对本批未分组和带纯色 grpSpPr 的组合包导出结果相同，都不叠组色。先按无填充处理，避免整页失败。
        return Ok(());
    }
    let overlay = overlay_fill(pkg, part, node, dpi)?;
    let (w, h) = (image.w as i32, image.h as i32);
    for y in 0..h {
        for x in 0..w {
            let (src, src_a) = overlay_color_at(&overlay, x, y, w, h, dpi);
            let i = ((y as u32 * image.w + x as u32) * 4) as usize;
            let d = [image.px[i], image.px[i + 1], image.px[i + 2]];
            let mixed = match blend {
                "over" => blend_over(d, src, src_a),
                "mult" => blend_mult(d, src, src_a),
                "screen" => blend_screen(d, src, src_a),
                "darken" => blend_darken(d, src, src_a),
                "lighten" => blend_lighten(d, src, src_a),
                _ => unreachable!(),
            };
            image.px[i] = mixed[0];
            image.px[i + 1] = mixed[1];
            image.px[i + 2] = mixed[2];
        }
    }
    Ok(())
}

#[derive(Clone)]
enum OverlayFill {
    Solid(([u8; 3], u8)),
    Grad(LinearGrad),
    Patt(super::pattern_fill::PatternFill),
    Blip { image: Rgba, crop: Option<CropBox> },
    TiledBlip(PreparedTile),
}

fn overlay_fill(
    pkg: &Package,
    part: &str,
    node: &Element,
    dpi: RenderDpi,
) -> Result<OverlayFill, Error> {
    if let Some(fill) = node.child_by_local("solidFill") {
        let clr = only_child(fill).ok_or_else(unsupported)?;
        let rgba = color_rgba(pkg, part, clr).ok_or_else(unsupported)?;
        return Ok(OverlayFill::Solid(rgba));
    }
    if let Some(fill) = node.child_by_local("gradFill") {
        if let Some(grad) = shape_gradient_el(pkg, part, fill) {
            return Ok(OverlayFill::Grad(grad));
        }
        return Ok(OverlayFill::Solid(([0, 0, 0], 0)));
    }
    if let Some(patt) = node.child_by_local("pattFill") {
        return Ok(OverlayFill::Patt(parse_patt_fill(pkg, part, patt)?));
    }
    if let Some(fill) = node.child_by_local("blipFill") {
        let Some(image) = load_blip_png(pkg, part, fill, dpi)? else {
            return Ok(OverlayFill::Solid(([0, 0, 0], 0)));
        };
        let crop = source_window(fill, image.w, image.h)?;
        if let Some(spec) = parse_tile(fill, dpi)? {
            let dest_w = image.w;
            let dest_h = image.h;
            let prepared = prepare_tile(&image, crop, 0, 0, dest_w, dest_h, spec)?;
            return Ok(OverlayFill::TiledBlip(prepared));
        }
        return Ok(OverlayFill::Blip { image, crop });
    }
    Err(unsupported())
}

fn overlay_color_at(
    overlay: &OverlayFill,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: RenderDpi,
) -> ([u8; 3], u8) {
    match overlay {
        OverlayFill::Solid(rgba) => *rgba,
        OverlayFill::Grad(grad) => grad_at(grad, x, y, w, h),
        OverlayFill::Patt(patt) => patt.color_alpha_at(x, y, dpi.get()),
        OverlayFill::Blip { image, crop } => sample_stretched_blip(image, *crop, x, y, w, h),
        OverlayFill::TiledBlip(tile) => sample_tiled_blip(tile, x, y),
    }
}

fn sample_stretched_blip(
    image: &Rgba,
    crop: Option<CropBox>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> ([u8; 3], u8) {
    if w <= 0 || h <= 0 {
        return ([0, 0, 0], 0);
    }
    let u = (f64::from(x) + 0.5) / f64::from(w);
    let v = (f64::from(y) + 0.5) / f64::from(h);
    sample_rgba(image, u, v, crop).unwrap_or(([0, 0, 0], 0))
}

fn sample_tiled_blip(tile: &PreparedTile, x: i32, y: i32) -> ([u8; 3], u8) {
    if tile.tw <= 0 || tile.th <= 0 || tile.img.w == 0 || tile.img.h == 0 {
        return ([0, 0, 0], 0);
    }
    let col = div_floor(x - tile.ox, tile.tw);
    let row = div_floor(y - tile.oy, tile.th);
    let mut lx = x - tile.ox - col * tile.tw;
    let mut ly = y - tile.oy - row * tile.th;
    if tile.flip_x && col.rem_euclid(2) != 0 {
        lx = tile.tw - 1 - lx;
    }
    if tile.flip_y && row.rem_euclid(2) != 0 {
        ly = tile.th - 1 - ly;
    }
    if lx < 0 || ly < 0 || (lx as u32) >= tile.img.w || (ly as u32) >= tile.img.h {
        return ([0, 0, 0], 0);
    }
    let i = ((ly as u32 * tile.img.w + lx as u32) * 4) as usize;
    (
        [tile.img.px[i], tile.img.px[i + 1], tile.img.px[i + 2]],
        tile.img.px[i + 3],
    )
}

fn apply_alpha_bilevel(image: &mut Rgba, thresh: i64) {
    let cut = ((thresh.clamp(0, 100_000) * 255 + 50_000) / 100_000) as u8;
    for px in image.px.as_chunks_mut::<4>().0 {
        px[3] = if px[3] >= cut { 255 } else { 0 };
    }
}

// helpers inserted before apply_alpha_modulate

struct EffectRefCtx<'a> {
    fill: &'a Rgba,
    names: HashMap<String, &'a Element>,
    referenced: HashSet<String>,
    resolving: RefCell<Vec<String>>,
}

impl<'a> EffectRefCtx<'a> {
    fn from_root(root: &'a Element, fill: &'a Rgba) -> Self {
        let mut names = HashMap::new();
        let mut referenced = HashSet::new();
        collect_effect_refs(root, &mut names, &mut referenced);
        Self {
            fill,
            names,
            referenced,
            resolving: RefCell::new(Vec::new()),
        }
    }
}

fn collect_effect_refs<'a>(
    node: &'a Element,
    names: &mut HashMap<String, &'a Element>,
    referenced: &mut HashSet<String>,
) {
    let local = node.local_name();
    if local == "cont" || local == "effectDag" {
        if let Some(name) = node.attr("name").map(str::trim).filter(|s| !s.is_empty()) {
            names.entry(name.to_string()).or_insert(node);
        }
    }
    if local == "effect" {
        if let Some(r) = node.attr("ref").map(str::trim).filter(|s| !s.is_empty()) {
            if !matches!(r, "fill" | "line" | "fillLine" | "children") {
                referenced.insert(r.to_string());
            }
        }
    }
    for child in node.element_children() {
        collect_effect_refs(child, names, referenced);
    }
}

fn is_named_definition(node: &Element, ctx: &EffectRefCtx<'_>) -> bool {
    if !matches!(node.local_name(), "cont" | "effectDag") {
        return false;
    }
    match node.attr("name").map(str::trim).filter(|s| !s.is_empty()) {
        Some(name) => ctx.referenced.contains(name),
        None => false,
    }
}

fn empty_rgba_like(image: &Rgba) -> Rgba {
    Rgba {
        w: image.w,
        h: image.h,
        px: vec![0u8; (image.w as usize) * (image.h as usize) * 4],
    }
}

fn clone_fill_to(fill: &Rgba, w: u32, h: u32) -> Rgba {
    if fill.w == w && fill.h == h {
        return fill.clone();
    }
    let mut out = Rgba {
        w,
        h,
        px: vec![0u8; (w as usize) * (h as usize) * 4],
    };
    let cw = fill.w.min(w) as usize;
    let ch = fill.h.min(h) as usize;
    for y in 0..ch {
        let src = y * (fill.w as usize) * 4;
        let dst = y * (w as usize) * 4;
        let n = cw * 4;
        out.px[dst..dst + n].copy_from_slice(&fill.px[src..src + n]);
    }
    out
}

fn apply_effect_reference(
    pkg: &Package,
    part: &str,
    work: &mut Rgba,
    effect: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    let ref_name = effect
        .attr("ref")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(unsupported)?;
    match ref_name {
        "fill" => {
            *work = clone_fill_to(ctx.fill, work.w, work.h);
            Ok(())
        }
        "line" | "children" => {
            // 本批 blip 路径没有描边或子形状栅格，按空图层处理，避免整页失败。
            *work = empty_rgba_like(work);
            Ok(())
        }
        "fillLine" => {
            // 没有线条时 fillLine 与 fill 相同。
            *work = clone_fill_to(ctx.fill, work.w, work.h);
            Ok(())
        }
        name => apply_named_effect_container(pkg, part, work, name, dpi, ctx),
    }
}

fn apply_named_effect_container(
    pkg: &Package,
    part: &str,
    work: &mut Rgba,
    name: &str,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    let Some(cont) = ctx.names.get(name).copied() else {
        // 找不到的名字不整页失败，保持当前图。
        return Ok(());
    };
    {
        let mut stack = ctx.resolving.borrow_mut();
        if stack.iter().any(|s| s == name) {
            return Ok(());
        }
        stack.push(name.to_string());
    }
    let mut layer = clone_fill_to(ctx.fill, work.w, work.h);
    let result = apply_effect_container(pkg, part, &mut layer, cont, dpi, ctx);
    ctx.resolving.borrow_mut().pop();
    result?;
    *work = layer;
    Ok(())
}

fn apply_alpha_modulate(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    let cont = node.child_by_local("cont").ok_or_else(unsupported)?;
    apply_effect_container(pkg, part, image, cont, dpi, ctx)
}

fn alpha_mod_container(
    pkg: &Package,
    part: &str,
    image: &Rgba,
    cont: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<Vec<u8>, Error> {
    let kind = cont.attr("type").map(str::trim).unwrap_or("sib");
    let kids: Vec<&Element> = cont
        .element_children()
        .filter(|kid| !is_named_definition(kid, ctx))
        .collect();
    let n = (image.w as usize) * (image.h as usize);
    if kids.is_empty() {
        return Ok(vec![255; n]);
    }
    if kind == "tree" {
        let mut work = image.clone();
        for kid in kids {
            apply_alpha_mod_step(pkg, part, &mut work, kid, dpi, ctx)?;
        }
        return Ok(work.px.as_chunks::<4>().0.iter().map(|px| px[3]).collect());
    }
    if kind != "sib" {
        return Err(unsupported());
    }
    let mut acc = vec![255u8; n];
    for kid in kids {
        let map = alpha_mod_map(pkg, part, image, kid, dpi, ctx)?;
        if map.len() != n {
            return Err(unsupported());
        }
        for (a, b) in acc.iter_mut().zip(map) {
            *a = ((u32::from(*a) * u32::from(b) + 127) / 255) as u8;
        }
    }
    Ok(acc)
}

fn apply_alpha_mod_step(
    pkg: &Package,
    part: &str,
    work: &mut Rgba,
    effect: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    match effect.local_name() {
        "cont" | "effectDag" | "alphaMod" => {
            let cont = if effect.local_name() == "alphaMod" {
                effect.child_by_local("cont").ok_or_else(unsupported)?
            } else {
                effect
            };
            apply_effect_container(pkg, part, work, cont, dpi, ctx)
        }
        "effect" => apply_effect_reference(pkg, part, work, effect, dpi, ctx),
        "alphaModFix" => {
            let amt = parse_i64_attr(effect, "amt")?.unwrap_or(100_000);
            apply_alpha_mod(work, amt);
            Ok(())
        }
        "alphaRepl" => apply_alpha_repl(work, effect),
        "alphaInv" => {
            apply_alpha_inv(work);
            Ok(())
        }
        "alphaCeiling" => {
            apply_alpha_ceiling(work);
            Ok(())
        }
        "alphaFloor" => {
            apply_alpha_floor(work);
            Ok(())
        }
        "alphaBiLevel" => {
            let thresh = parse_i64_attr(effect, "thresh")?.unwrap_or(50_000);
            apply_alpha_bilevel(work, thresh);
            Ok(())
        }
        "alphaOutset" => apply_alpha_outset(work, effect, dpi),
        "blur" => apply_blip_blur(work, effect, dpi),
        "softEdge" => apply_alpha_soft_edge(work, effect, dpi),
        "fill" => apply_fill_as_alpha_source(pkg, part, work, effect, dpi),
        "fillOverlay" => apply_fill_overlay(pkg, part, work, effect, dpi),
        "glow" => apply_glow_alpha(work, effect, dpi),
        "outerShdw" => apply_outer_shdw_effect(pkg, part, work, effect, dpi),
        "innerShdw" => apply_inner_shdw_effect(pkg, part, work, effect, dpi),
        "prstShdw" => apply_prst_shdw_effect(pkg, part, work, effect, dpi),
        "reflection" => apply_reflection_effect(work, effect, dpi),
        "relOff" => apply_rel_off(work, effect),
        "xfrm" => apply_xfrm_effect(work, effect, dpi),
        "blend" => apply_blend_effect(pkg, part, work, effect, dpi, ctx),
        "grayscl" => {
            grayscale_image(work);
            Ok(())
        }
        "lum" => {
            apply_blip_lum(work, effect);
            Ok(())
        }
        "tint" => apply_blip_tint(work, effect),
        "hsl" => apply_blip_hsl(work, effect),
        // 未知效果：跳过该步，保留已应用的变换。
        _ => Ok(()),
    }
}

fn apply_fill_as_alpha_source(
    pkg: &Package,
    part: &str,
    work: &mut Rgba,
    effect: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if effect.child_by_local("noFill").is_some() || effect.child_by_local("grpFill").is_some() {
        for px in work.px.as_chunks_mut::<4>().0 {
            px[3] = 0;
        }
        return Ok(());
    }
    let overlay = overlay_fill(pkg, part, effect, dpi)?;
    let (w, h) = (work.w as i32, work.h as i32);
    for y in 0..h {
        for x in 0..w {
            let (rgb, a) = overlay_color_at(&overlay, x, y, w, h, dpi);
            let i = ((y as u32 * work.w + x as u32) * 4) as usize;
            work.px[i] = rgb[0];
            work.px[i + 1] = rgb[1];
            work.px[i + 2] = rgb[2];
            work.px[i + 3] = a;
        }
    }
    Ok(())
}

fn alpha_mod_map(
    pkg: &Package,
    part: &str,
    image: &Rgba,
    effect: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<Vec<u8>, Error> {
    let n = (image.w as usize) * (image.h as usize);
    match effect.local_name() {
        "alphaModFix" => {
            let amt = parse_i64_attr(effect, "amt")?.unwrap_or(100_000);
            let a = ((amt.clamp(0, 100_000) * 255 + 50_000) / 100_000) as u8;
            Ok(vec![a; n])
        }
        "alphaRepl" => {
            let val: i64 = effect
                .attr("a")
                .ok_or_else(unsupported)?
                .parse()
                .map_err(|_| unsupported())?;
            let a = ((val.clamp(0, 100_000) * 255 + 50_000) / 100_000) as u8;
            Ok(vec![a; n])
        }
        "fill" => {
            let overlay = overlay_fill(pkg, part, effect, dpi)?;
            let (w, h) = (image.w as i32, image.h as i32);
            let mut map = Vec::with_capacity(n);
            for y in 0..h {
                for x in 0..w {
                    let (_, a) = overlay_color_at(&overlay, x, y, w, h, dpi);
                    map.push(a);
                }
            }
            Ok(map)
        }
        "cont" | "effectDag" => alpha_mod_container(pkg, part, image, effect, dpi, ctx),
        "alphaMod" => {
            let cont = effect.child_by_local("cont").ok_or_else(unsupported)?;
            alpha_mod_container(pkg, part, image, cont, dpi, ctx)
        }
        "effect" | "alphaInv" | "alphaCeiling" | "alphaFloor" | "alphaBiLevel" | "alphaOutset"
        | "blur" | "softEdge" | "glow" | "fillOverlay" | "outerShdw" | "innerShdw" | "prstShdw"
        | "reflection" | "relOff" | "xfrm" | "blend" => {
            let mut work = image.clone();
            apply_alpha_mod_step(pkg, part, &mut work, effect, dpi, ctx)?;
            Ok(work.px.as_chunks::<4>().0.iter().map(|px| px[3]).collect())
        }
        "grayscl" | "lum" | "tint" | "hsl" | "lumMod" | "lumOff" | "biLevel" | "clrRepl"
        | "clrChange" | "duotone" => Ok(vec![255; n]),
        // 未知子项不改变 alpha。
        _ => Ok(vec![255; n]),
    }
}

fn mix_u8(dst: u8, src: u8, src_a: u8) -> u8 {
    let a = u32::from(src_a);
    ((u32::from(src) * a + u32::from(dst) * (255 - a) + 127) / 255) as u8
}

fn blend_over(dst: [u8; 3], src: [u8; 3], src_a: u8) -> [u8; 3] {
    [
        mix_u8(dst[0], src[0], src_a),
        mix_u8(dst[1], src[1], src_a),
        mix_u8(dst[2], src[2], src_a),
    ]
}

fn ch_mult(d: u8, s: u8) -> u8 {
    ((u32::from(d) * u32::from(s) + 127) / 255) as u8
}

fn ch_screen(d: u8, s: u8) -> u8 {
    (255 - ((255 - u32::from(d)) * (255 - u32::from(s)) + 127) / 255) as u8
}

fn blend_mult(dst: [u8; 3], src: [u8; 3], src_a: u8) -> [u8; 3] {
    blend_over(
        dst,
        [
            ch_mult(dst[0], src[0]),
            ch_mult(dst[1], src[1]),
            ch_mult(dst[2], src[2]),
        ],
        src_a,
    )
}

fn blend_screen(dst: [u8; 3], src: [u8; 3], src_a: u8) -> [u8; 3] {
    blend_over(
        dst,
        [
            ch_screen(dst[0], src[0]),
            ch_screen(dst[1], src[1]),
            ch_screen(dst[2], src[2]),
        ],
        src_a,
    )
}

fn blend_darken(dst: [u8; 3], src: [u8; 3], src_a: u8) -> [u8; 3] {
    blend_over(
        dst,
        [dst[0].min(src[0]), dst[1].min(src[1]), dst[2].min(src[2])],
        src_a,
    )
}

fn blend_lighten(dst: [u8; 3], src: [u8; 3], src_a: u8) -> [u8; 3] {
    blend_over(
        dst,
        [dst[0].max(src[0]), dst[1].max(src[1]), dst[2].max(src[2])],
        src_a,
    )
}

fn apply_blip_lum(image: &mut Rgba, node: &Element) {
    let bright = node
        .attr("bright")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let contrast = node
        .attr("contrast")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let b = (bright as f64 / 100_000.0).clamp(-1.0, 1.0);
    let c = (contrast as f64 / 100_000.0).clamp(-0.9999, 1.0);
    let cf = if c >= 0.0 { 1.0 + c } else { 1.0 / (1.0 - c) };
    for px in image.px.as_chunks_mut::<4>().0 {
        for ch in &mut px[..3] {
            let mut v = f64::from(*ch) / 255.0;
            if b < 0.0 {
                v *= 1.0 + b;
            } else {
                v = v * (1.0 - b) + b;
            }
            v = (v - 0.5) * cf + 0.5;
            *ch = (v * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn apply_blip_tint(image: &mut Rgba, node: &Element) -> Result<(), Error> {
    let hue: i64 = node
        .attr("hue")
        .unwrap_or("0")
        .parse()
        .map_err(|_| unsupported())?;
    let amt: i64 = node
        .attr("amt")
        .unwrap_or("0")
        .parse()
        .map_err(|_| unsupported())?;
    let h = (hue as f64 / 21_600_000.0).rem_euclid(1.0);
    let t = (amt as f64 / 100_000.0).clamp(0.0, 1.0);
    for px in image.px.as_chunks_mut::<4>().0 {
        let rgb = [px[0], px[1], px[2]];
        let (_, _, l) = dml_rgb_hsl(rgb);
        let tinted = dml_hsl_rgb(h, 1.0, l);
        px[0] = mix_u8(rgb[0], tinted[0], (t * 255.0).round() as u8);
        px[1] = mix_u8(rgb[1], tinted[1], (t * 255.0).round() as u8);
        px[2] = mix_u8(rgb[2], tinted[2], (t * 255.0).round() as u8);
    }
    Ok(())
}

fn apply_blip_hsl(image: &mut Rgba, node: &Element) -> Result<(), Error> {
    let hue: i64 = node
        .attr("hue")
        .unwrap_or("0")
        .parse()
        .map_err(|_| unsupported())?;
    let sat: i64 = node
        .attr("sat")
        .unwrap_or("0")
        .parse()
        .map_err(|_| unsupported())?;
    let lum: i64 = node
        .attr("lum")
        .unwrap_or("0")
        .parse()
        .map_err(|_| unsupported())?;
    let dh = (hue as f64 / 21_600_000.0).rem_euclid(1.0);
    let ds = sat as f64 / 100_000.0;
    let dl = lum as f64 / 100_000.0;
    for px in image.px.as_chunks_mut::<4>().0 {
        let (h, s, l) = dml_rgb_hsl([px[0], px[1], px[2]]);
        let out = dml_hsl_rgb(
            (h + dh).rem_euclid(1.0),
            (s + ds).clamp(0.0, 1.0),
            (l + dl).clamp(0.0, 1.0),
        );
        px[0] = out[0];
        px[1] = out[1];
        px[2] = out[2];
    }
    Ok(())
}

fn apply_alpha_ceiling(image: &mut Rgba) {
    for px in image.px.as_chunks_mut::<4>().0 {
        if px[3] > 0 {
            px[3] = 255;
        }
    }
}

fn apply_alpha_floor(image: &mut Rgba) {
    for px in image.px.as_chunks_mut::<4>().0 {
        if px[3] < 255 {
            px[3] = 0;
        }
    }
}

fn apply_alpha_inv(image: &mut Rgba) {
    for px in image.px.as_chunks_mut::<4>().0 {
        px[3] = 255 - px[3];
    }
}

fn apply_alpha_repl(image: &mut Rgba, node: &Element) -> Result<(), Error> {
    let val: i64 = node
        .attr("a")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let a = ((val.clamp(0, 100_000) * 255 + 50_000) / 100_000) as u8;
    for px in image.px.as_chunks_mut::<4>().0 {
        px[3] = a;
    }
    Ok(())
}

fn apply_alpha_outset(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let rad_emu = parse_i64_attr(node, "rad")?.unwrap_or(0);
    apply_alpha_ceiling(image);
    let rad_px = dpi.emu_to_px_f(rad_emu.unsigned_abs() as f64).round() as i32;
    let rad_px = rad_px.clamp(0, 128);
    if rad_px > 0 {
        box_blur_rgba(image, rad_px);
    }
    if rad_emu >= 0 {
        apply_alpha_ceiling(image);
    } else {
        apply_alpha_floor(image);
    }
    Ok(())
}

fn apply_alpha_soft_edge(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let rad_emu = parse_i64_attr(node, "rad")?.unwrap_or(0);
    let rad_px = dpi.emu_to_px_f(rad_emu.max(0) as f64).round() as i32;
    let rad_px = rad_px.clamp(0, 128);
    if rad_px > 0 {
        box_blur_rgba(image, rad_px);
    }
    Ok(())
}

fn apply_glow_alpha(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let rad_emu = parse_i64_attr(node, "rad")?.unwrap_or(0);
    apply_alpha_ceiling(image);
    let rad_px = dpi.emu_to_px_f(rad_emu.max(0) as f64).round() as i32;
    let rad_px = rad_px.clamp(0, 128);
    if rad_px > 0 {
        box_blur_rgba(image, rad_px);
    }
    Ok(())
}

fn is_spatial_alpha_effect(name: &str) -> bool {
    matches!(
        name,
        "outerShdw"
            | "innerShdw"
            | "prstShdw"
            | "reflection"
            | "relOff"
            | "xfrm"
            | "blend"
            | "effect"
    )
}

fn parse_pct_100000(node: &Element, name: &str, default: i64) -> Result<i64, Error> {
    let Some(raw) = node.attr(name) else {
        return Ok(default);
    };
    if let Some(trimmed) = raw.strip_suffix('%') {
        let v: f64 = trimmed.parse().map_err(|_| unsupported())?;
        return Ok((v * 1_000.0).round() as i64);
    }
    raw.parse().map_err(|_| unsupported())
}

fn parse_angle_rad(node: &Element, name: &str, default: f64) -> Result<f64, Error> {
    let Some(raw) = node.attr(name) else {
        return Ok(default);
    };
    if raw == "0" || raw == "0%" {
        return Ok(0.0);
    }
    let n: f64 = raw.parse().map_err(|_| unsupported())?;
    if !n.is_finite() {
        return Err(unsupported());
    }
    Ok(n / 60_000.0 * std::f64::consts::PI / 180.0)
}

fn effect_dir_delta(dir: i64, dist_px: f64) -> (i32, i32) {
    let theta = dir as f64 / 60_000.0 * std::f64::consts::PI / 180.0;
    (
        (dist_px * theta.cos()).round() as i32,
        (dist_px * theta.sin()).round() as i32,
    )
}

fn effect_color(pkg: &Package, part: &str, node: &Element) -> ([u8; 3], u8) {
    for child in node.element_children() {
        if let Some(rgba) = color_rgba(pkg, part, child) {
            return rgba;
        }
    }
    ([0, 0, 0], 255)
}

fn rgba_at(image: &Rgba, x: i32, y: i32) -> [u8; 4] {
    if x < 0 || y < 0 || (x as u32) >= image.w || (y as u32) >= image.h {
        return [0, 0, 0, 0];
    }
    let i = ((y as u32 * image.w + x as u32) * 4) as usize;
    [
        image.px[i],
        image.px[i + 1],
        image.px[i + 2],
        image.px[i + 3],
    ]
}

fn shift_rgba(image: &Rgba, dx: i32, dy: i32) -> Rgba {
    let mut out = Rgba {
        w: image.w,
        h: image.h,
        px: vec![0; image.px.len()],
    };
    if dx == 0 && dy == 0 {
        out.px.copy_from_slice(&image.px);
        return out;
    }
    for y in 0..image.h as i32 {
        for x in 0..image.w as i32 {
            let src = rgba_at(image, x - dx, y - dy);
            let i = ((y as u32 * image.w + x as u32) * 4) as usize;
            out.px[i..i + 4].copy_from_slice(&src);
        }
    }
    out
}

fn affine_sample(
    image: &Rgba,
    sx: f64,
    sy: f64,
    kx: f64,
    ky: f64,
    tx: f64,
    ty: f64,
    around_center: bool,
) -> Result<Rgba, Error> {
    let tan_kx = kx.tan();
    let tan_ky = ky.tan();
    let det = sx * sy - tan_kx * tan_ky;
    if !det.is_finite() || det.abs() < 1e-8 {
        return Err(unsupported());
    }
    let cx = if around_center {
        f64::from(image.w) * 0.5
    } else {
        0.0
    };
    let cy = if around_center {
        f64::from(image.h) * 0.5
    } else {
        0.0
    };
    let mut out = Rgba {
        w: image.w,
        h: image.h,
        px: vec![0; image.px.len()],
    };
    for y in 0..image.h as i32 {
        for x in 0..image.w as i32 {
            let vx = f64::from(x) + 0.5 - tx - cx;
            let vy = f64::from(y) + 0.5 - ty - cy;
            let sx0 = (sy * vx - tan_kx * vy) / det + cx;
            let sy0 = (-tan_ky * vx + sx * vy) / det + cy;
            let px = rgba_at(image, sx0.floor() as i32, sy0.floor() as i32);
            let i = ((y as u32 * image.w + x as u32) * 4) as usize;
            out.px[i..i + 4].copy_from_slice(&px);
        }
    }
    Ok(out)
}

fn composite_under(image: &mut Rgba, under: &Rgba) {
    let n = image.px.len().min(under.px.len());
    let mut i = 0;
    while i + 3 < n {
        let src = [image.px[i], image.px[i + 1], image.px[i + 2]];
        let src_a = image.px[i + 3];
        let dst = [under.px[i], under.px[i + 1], under.px[i + 2]];
        let mixed = blend_over(dst, src, src_a);
        let dst_a = under.px[i + 3];
        let out_a = (u32::from(src_a) + (u32::from(dst_a) * (255 - u32::from(src_a)) + 127) / 255)
            .min(255) as u8;
        image.px[i] = mixed[0];
        image.px[i + 1] = mixed[1];
        image.px[i + 2] = mixed[2];
        image.px[i + 3] = out_a;
        i += 4;
    }
}

fn recolor_keep_alpha(image: &mut Rgba, color: [u8; 3], alpha: u8) {
    for px in image.px.as_chunks_mut::<4>().0 {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
        px[3] = ((u32::from(px[3]) * u32::from(alpha) + 127) / 255) as u8;
    }
}

fn apply_rel_off(image: &mut Rgba, node: &Element) -> Result<(), Error> {
    let tx = parse_pct_100000(node, "tx", 0)?;
    let ty = parse_pct_100000(node, "ty", 0)?;
    let dx = (i64::from(image.w) * tx / 100_000) as i32;
    let dy = (i64::from(image.h) * ty / 100_000) as i32;
    // 官方对本批 relOff 只移动不透明度、不移动 RGB：左半露出页底，右半仍是原来的蓝色。
    let shifted = shift_rgba(image, dx, dy);
    for (dst, src) in image
        .px
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(shifted.px.chunks_exact(4))
    {
        dst[3] = src[3];
    }
    Ok(())
}

fn apply_xfrm_effect(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let sx = parse_pct_100000(node, "sx", 100_000)? as f64 / 100_000.0;
    let sy = parse_pct_100000(node, "sy", 100_000)? as f64 / 100_000.0;
    let kx = parse_angle_rad(node, "kx", 0.0)?;
    let ky = parse_angle_rad(node, "ky", 0.0)?;
    let tx = dpi.emu_to_px_f(parse_i64_attr(node, "tx")?.unwrap_or(0) as f64);
    let ty = dpi.emu_to_px_f(parse_i64_attr(node, "ty")?.unwrap_or(0) as f64);
    if (sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9 && kx.abs() < 1e-12 && ky.abs() < 1e-12 {
        *image = shift_rgba(image, tx.round() as i32, ty.round() as i32);
        return Ok(());
    }
    *image = affine_sample(image, sx, sy, kx, ky, tx, ty, false)?;
    Ok(())
}

fn apply_outer_shadow_to_image(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
    sx: f64,
    sy: f64,
    kx: f64,
    ky: f64,
) -> Result<(), Error> {
    let (color, alpha) = effect_color(pkg, part, node);
    let blur_emu = parse_i64_attr(node, "blurRad")?.unwrap_or(0).max(0);
    let dist_emu = parse_i64_attr(node, "dist")?.unwrap_or(0).max(0);
    let dir = parse_i64_attr(node, "dir")?.unwrap_or(0);
    let mut shadow = image.clone();
    if (sx - 1.0).abs() > 1e-9 || (sy - 1.0).abs() > 1e-9 || kx.abs() > 1e-9 || ky.abs() > 1e-9 {
        shadow = affine_sample(&shadow, sx, sy, kx, ky, 0.0, 0.0, true)?;
    }
    let dist_px = dpi.emu_to_px_f(dist_emu as f64);
    let (dx, dy) = effect_dir_delta(dir, dist_px);
    shadow = shift_rgba(&shadow, dx, dy);
    let blur_px = dpi.emu_to_px_f(blur_emu as f64).round() as i32;
    let blur_px = blur_px.clamp(0, 128);
    if blur_px > 0 {
        box_blur_rgba(&mut shadow, blur_px);
    }
    recolor_keep_alpha(&mut shadow, color, alpha);
    composite_under(image, &shadow);
    Ok(())
}

fn apply_outer_shdw_effect(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let sx = parse_pct_100000(node, "sx", 100_000)? as f64 / 100_000.0;
    let sy = parse_pct_100000(node, "sy", 100_000)? as f64 / 100_000.0;
    let kx = parse_angle_rad(node, "kx", 0.0)?;
    let ky = parse_angle_rad(node, "ky", 0.0)?;
    apply_outer_shadow_to_image(pkg, part, image, node, dpi, sx, sy, kx, ky)
}

fn preset_shadow_scale(prst: &str) -> Option<(f64, f64, f64, f64)> {
    const SKEW: f64 = 40.89 * std::f64::consts::PI / 180.0;
    Some(match prst {
        "shdw1" | "shdw2" | "shdw5" | "shdw6" | "shdw13" | "shdw14" | "shdw17" | "shdw18" => {
            (1.0, 1.0, 0.0, 0.0)
        }
        "shdw3" | "shdw11" => (1.0, 0.5, SKEW, 0.0),
        "shdw4" | "shdw12" => (1.0, 0.5, -SKEW, 0.0),
        "shdw7" | "shdw15" => (1.0, -0.5, SKEW, 0.0),
        "shdw8" | "shdw16" => (1.0, -0.5, -SKEW, 0.0),
        "shdw9" => (0.75, 0.75, 0.0, 0.0),
        "shdw10" => (1.25, 1.25, 0.0, 0.0),
        "shdw19" => (1.0, 0.5, 0.0, 0.0),
        "shdw20" => (1.0, -1.0, 0.0, 0.0),
        _ => return None,
    })
}

fn apply_prst_shdw_effect(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let prst = node.attr("prst").ok_or_else(unsupported)?;
    let (sx, sy, kx, ky) = preset_shadow_scale(prst).ok_or_else(unsupported)?;
    apply_outer_shadow_to_image(pkg, part, image, node, dpi, sx, sy, kx, ky)
}

fn apply_inner_shdw_effect(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let (color, alpha) = effect_color(pkg, part, node);
    let blur_emu = parse_i64_attr(node, "blurRad")?.unwrap_or(0).max(0);
    let dist_emu = parse_i64_attr(node, "dist")?.unwrap_or(0).max(0);
    let dir = parse_i64_attr(node, "dir")?.unwrap_or(0);
    let mut shadow = image.clone();
    apply_alpha_ceiling(&mut shadow);
    apply_alpha_inv(&mut shadow);
    let dist_px = dpi.emu_to_px_f(dist_emu as f64);
    let (dx, dy) = effect_dir_delta(dir, dist_px);
    shadow = shift_rgba(&shadow, dx, dy);
    let blur_px = dpi.emu_to_px_f(blur_emu as f64).round() as i32;
    let blur_px = blur_px.clamp(0, 128);
    if blur_px > 0 {
        box_blur_rgba(&mut shadow, blur_px);
    }
    recolor_keep_alpha(&mut shadow, color, alpha);
    // 只叠在原图不透明区域内。
    for (dst, sh) in image
        .px
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(shadow.px.chunks_exact(4))
    {
        let cover = dst[3];
        let sh_a = ((u32::from(sh[3]) * u32::from(cover) + 127) / 255) as u8;
        let mixed = blend_over([dst[0], dst[1], dst[2]], [sh[0], sh[1], sh[2]], sh_a);
        dst[0] = mixed[0];
        dst[1] = mixed[1];
        dst[2] = mixed[2];
    }
    Ok(())
}

fn apply_reflection_effect(image: &mut Rgba, node: &Element, dpi: RenderDpi) -> Result<(), Error> {
    let blur_emu = parse_i64_attr(node, "blurRad")?.unwrap_or(0).max(0);
    let dist_emu = parse_i64_attr(node, "dist")?.unwrap_or(0).max(0);
    let fade_dir = parse_i64_attr(node, "fadeDir")?.unwrap_or(5_400_000);
    let sx = parse_pct_100000(node, "sx", 100_000)? as f64 / 100_000.0;
    let sy = parse_pct_100000(node, "sy", 100_000)? as f64 / 100_000.0;
    let kx = parse_angle_rad(node, "kx", 0.0)?;
    let ky = parse_angle_rad(node, "ky", 0.0)?;
    let st_a = parse_pct_100000(node, "stA", 100_000)?.clamp(0, 100_000) as f64 / 100_000.0;
    let st_pos = parse_pct_100000(node, "stPos", 0)?.clamp(0, 100_000) as f64 / 100_000.0;
    let end_a = parse_pct_100000(node, "endA", 0)?.clamp(0, 100_000) as f64 / 100_000.0;
    let end_pos = parse_pct_100000(node, "endPos", 100_000)?.clamp(0, 100_000) as f64 / 100_000.0;
    let mut y_max = -1i32;
    'rows: for y in (0..image.h as i32).rev() {
        for x in 0..image.w as i32 {
            if rgba_at(image, x, y)[3] > 0 {
                y_max = y;
                break 'rows;
            }
        }
    }
    let mut refl = Rgba {
        w: image.w,
        h: image.h,
        px: vec![0; image.px.len()],
    };
    if y_max >= 0 {
        for y in 0..image.h as i32 {
            for x in 0..image.w as i32 {
                let src = rgba_at(image, x, 2 * y_max - y);
                let i = ((y as u32 * image.w + x as u32) * 4) as usize;
                refl.px[i..i + 4].copy_from_slice(&src);
            }
        }
        let use_sy = sy.abs();
        if (sx - 1.0).abs() > 1e-9
            || (use_sy - 1.0).abs() > 1e-9
            || kx.abs() > 1e-9
            || ky.abs() > 1e-9
        {
            refl = affine_sample(&refl, sx, use_sy, kx, ky, 0.0, 0.0, true)?;
        }
        let dist_px = dpi.emu_to_px_f(dist_emu as f64);
        let (dx, dy) = effect_dir_delta(fade_dir, dist_px);
        refl = shift_rgba(&refl, dx, dy);
        let span = f64::from((image.h as i32 - y_max).max(1));
        for y in 0..refl.h as i32 {
            let t = ((f64::from(y - y_max) + 0.5) / span).clamp(0.0, 1.0);
            let fade = if t <= st_pos {
                st_a
            } else if t >= end_pos || end_pos <= st_pos {
                end_a
            } else {
                let u = (t - st_pos) / (end_pos - st_pos);
                st_a * (1.0 - u) + end_a * u
            };
            let fade_u = (fade.clamp(0.0, 1.0) * 255.0).round() as u32;
            for x in 0..refl.w as u32 {
                let i = ((y as u32 * refl.w + x) * 4) as usize;
                refl.px[i + 3] = ((u32::from(refl.px[i + 3]) * fade_u + 127) / 255) as u8;
            }
        }
        let blur_px = dpi.emu_to_px_f(blur_emu as f64).round() as i32;
        let blur_px = blur_px.clamp(0, 128);
        if blur_px > 0 {
            box_blur_rgba(&mut refl, blur_px);
        }
        composite_under(image, &refl);
    }
    Ok(())
}

fn apply_blend_effect(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    node: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    let blend = node.attr("blend").ok_or_else(unsupported)?;
    if !matches!(blend, "over" | "mult" | "screen" | "darken" | "lighten") {
        return Err(unsupported());
    }
    let cont = node.child_by_local("cont").ok_or_else(unsupported)?;
    let mut layer = image.clone();
    // blend 的子容器要产出图层（含 fill 的颜色），不能只取 alpha 图。
    for kid in cont.element_children() {
        apply_alpha_mod_step(pkg, part, &mut layer, kid, dpi, ctx)?;
    }
    let n = image.px.len().min(layer.px.len());
    let mut i = 0;
    while i + 3 < n {
        let d = [image.px[i], image.px[i + 1], image.px[i + 2]];
        let s = [layer.px[i], layer.px[i + 1], layer.px[i + 2]];
        let sa = layer.px[i + 3];
        let mixed = match blend {
            "over" => blend_over(d, s, sa),
            "mult" => blend_mult(d, s, sa),
            "screen" => blend_screen(d, s, sa),
            "darken" => blend_darken(d, s, sa),
            "lighten" => blend_lighten(d, s, sa),
            _ => unreachable!(),
        };
        image.px[i] = mixed[0];
        image.px[i + 1] = mixed[1];
        image.px[i + 2] = mixed[2];
        i += 4;
    }
    Ok(())
}

fn apply_effect_container(
    pkg: &Package,
    part: &str,
    image: &mut Rgba,
    cont: &Element,
    dpi: RenderDpi,
    ctx: &EffectRefCtx<'_>,
) -> Result<(), Error> {
    let kind = cont.attr("type").map(str::trim).unwrap_or("sib");
    let kids: Vec<&Element> = cont
        .element_children()
        .filter(|kid| !is_named_definition(kid, ctx))
        .collect();
    if kids.is_empty() {
        return Ok(());
    }
    if kind == "tree" {
        for kid in kids {
            apply_alpha_mod_step(pkg, part, image, kid, dpi, ctx)?;
        }
        return Ok(());
    }
    if kind != "sib" {
        return Err(unsupported());
    }
    let src = image.clone();
    let n = (image.w as usize) * (image.h as usize);
    let mut acc = vec![255u8; n];
    let mut had_map = false;
    for kid in kids {
        if is_spatial_alpha_effect(kid.local_name()) {
            apply_alpha_mod_step(pkg, part, image, kid, dpi, ctx)?;
        } else {
            let map = alpha_mod_map(pkg, part, &src, kid, dpi, ctx)?;
            if map.len() != n {
                return Err(unsupported());
            }
            for (a, b) in acc.iter_mut().zip(map) {
                *a = ((u32::from(*a) * u32::from(b) + 127) / 255) as u8;
            }
            had_map = true;
        }
    }
    if had_map {
        for (px, a) in image.px.as_chunks_mut::<4>().0.iter_mut().zip(acc) {
            px[3] = ((u32::from(px[3]) * u32::from(a) + 127) / 255) as u8;
        }
    }
    Ok(())
}

fn grayscale_image(image: &mut Rgba) {
    for px in image.px.as_chunks_mut::<4>().0 {
        let y =
            (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29 + 128) / 256;
        let y = y.min(255) as u8;
        px[0] = y;
        px[1] = y;
        px[2] = y;
    }
}

fn apply_lum(image: &mut Rgba, lum_mod: i64, lum_off: i64) {
    for px in image.px.as_chunks_mut::<4>().0 {
        for c in &mut px[..3] {
            let v = i64::from(*c) * lum_mod / 100_000 + 255 * lum_off / 100_000;
            *c = v.clamp(0, 255) as u8;
        }
    }
}

fn apply_alpha_mod(image: &mut Rgba, amt: i64) {
    for px in image.px.as_chunks_mut::<4>().0 {
        let v = i64::from(px[3]) * amt / 100_000;
        px[3] = v.clamp(0, 255) as u8;
    }
}

fn pic_box(pic: &Element, chain: &[super::layout_check::GroupXfrm]) -> (i64, i64, i64, i64) {
    pic.child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("xfrm"))
        .map(|xfrm| map_box(xfrm, chain))
        .unwrap_or((0, 0, 0, 0))
}

#[derive(Clone)]
struct Rgba {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

fn decode_raster(bytes: &[u8]) -> Result<Rgba, Error> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return decode_png(bytes);
    }
    if is_gdiplus_raster(bytes)
        || super::wic_raster::is_emf(bytes)
        || super::wic_raster::is_wmf(bytes)
    {
        let Some((w, h, px)) = decode_device_raster(bytes) else {
            return Err(unsupported());
        };
        if px.len() != (w as usize) * (h as usize) * 4 {
            return Err(unsupported());
        }
        return Ok(Rgba { w, h, px });
    }
    if super::wic_raster::is_webp(bytes) {
        let Some((w, h, px)) = super::wic_raster::decode_wic_raster(bytes) else {
            return Err(unsupported());
        };
        if px.len() != (w as usize) * (h as usize) * 4 {
            return Err(unsupported());
        }
        return Ok(Rgba { w, h, px });
    }
    Err(unsupported())
}

fn is_gdiplus_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM")
        || (bytes.len() >= 8 && (bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")))
}

fn decode_png(bytes: &[u8]) -> Result<Rgba, Error> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // insertOle / insertInk 预览图 PREVIEW_PNG 的 IDAT CRC 差 4，Office 仍能画。
    decoder.ignore_checksums(true);
    let mut reader = decoder.read_info().map_err(|_| unsupported())?;
    if reader.info().bit_depth != png::BitDepth::Eight {
        return Err(unsupported());
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|_| unsupported())?;
    if frame.width == 0 || frame.height == 0 || frame.width > MAX_PX || frame.height > MAX_PX {
        return Err(unsupported());
    }
    let raw = &buf[..frame.buffer_size()];
    let px = match frame.color_type {
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(raw.len() / 3 * 4);
            for chunk in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::Rgba => raw.to_vec(),
        _ => return Err(unsupported()),
    };
    if px.len() != (frame.width as usize) * (frame.height as usize) * 4 {
        return Err(unsupported());
    }
    Ok(Rgba {
        w: frame.width,
        h: frame.height,
        px,
    })
}

fn paint_image(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    image: &Rgba,
    crop: Option<CropBox>,
) -> Result<(), Error> {
    paint_image_covered(
        rgb,
        width,
        height,
        dest_x,
        dest_y,
        dest_w,
        dest_h,
        image,
        crop,
        |_, _| 255,
    )
}

fn paint_image_covered(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    image: &Rgba,
    crop: Option<CropBox>,
    cover: impl Fn(i32, i32) -> u8,
) -> Result<(), Error> {
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    let win = crop_window(crop, image);
    if let Some((sx0, sy0, src_w, src_h)) = win.whole() {
        if src_w == dest_w && src_h == dest_h {
            blit_image_window(
                rgb, width, height, dest_x, dest_y, dest_w, dest_h, image, sx0, sy0, cover,
            );
            return Ok(());
        }
        // 放大、缩小或单轴缩放走同一套路径。位置和尺寸靠近 Office，残差不自动标通过。
        if dest_w > MAX_PX || dest_h > MAX_PX {
            return Err(unsupported());
        }
        #[cfg(windows)]
        {
            // 未裁的放大仍走原来的紧凑目标位图，避免改动已验收的纯放大路径。
            // 裁后再放要把源矩形画在原图上，并按页面上的真实 dest_x/dest_y 取相位。
            let scaled = if sx0 == 0 && sy0 == 0 && src_w == image.w && src_h == image.h {
                scale_device_rgba(&image.px, image.w, image.h, dest_w, dest_h)
            } else {
                scale_device_rgba_window(
                    &image.px, image.w, image.h, sx0, sy0, src_w, src_h, dest_x, dest_y, dest_w,
                    dest_h,
                )
            };
            let Some(scaled) = scaled else {
                return Err(unsupported());
            };
            let scaled = Rgba {
                w: dest_w,
                h: dest_h,
                px: scaled,
            };
            blit_image_window(
                rgb, width, height, dest_x, dest_y, dest_w, dest_h, &scaled, 0, 0, cover,
            );
        }
        #[cfg(not(windows))]
        {
            // 非 Windows 没有 GDI+ 对照路径。不透明图沿用原来的最近邻，不声称与 Office 差 0。
            // 带透明像素的放大不能静默用最近邻冒充成功。
            let Some(source) = crop_rgba(image, sx0, sy0, src_w, src_h) else {
                return Err(unsupported());
            };
            if !image_is_opaque(&source) {
                return Err(unsupported());
            }
            blit_image_nearest(
                rgb, width, height, dest_x, dest_y, dest_w, dest_h, &source, cover,
            );
        }
        return Ok(());
    }
    let scaled = raster_frac_window(image, win, dest_x, dest_y, dest_w, dest_h)?;
    blit_image_window(
        rgb, width, height, dest_x, dest_y, dest_w, dest_h, &scaled, 0, 0, cover,
    );
    Ok(())
}

fn image_is_opaque(image: &Rgba) -> bool {
    image.px.as_chunks::<4>().0.iter().all(|px| px[3] == 255)
}

#[cfg(not(windows))]
fn crop_rgba(image: &Rgba, sx: u32, sy: u32, sw: u32, sh: u32) -> Option<Rgba> {
    if sx.checked_add(sw).is_none_or(|end| end > image.w)
        || sy.checked_add(sh).is_none_or(|end| end > image.h)
    {
        return None;
    }
    if sx == 0 && sy == 0 && sw == image.w && sh == image.h {
        return Some(Rgba {
            w: image.w,
            h: image.h,
            px: image.px.clone(),
        });
    }
    let mut px = Vec::with_capacity((sw as usize) * (sh as usize) * 4);
    for row in 0..sh {
        let i = (((sy + row) as usize) * (image.w as usize) + sx as usize) * 4;
        px.extend_from_slice(&image.px[i..i + (sw as usize) * 4]);
    }
    Some(Rgba { w: sw, h: sh, px })
}

fn blit_image_window(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    image: &Rgba,
    sx0: u32,
    sy0: u32,
    cover: impl Fn(i32, i32) -> u8,
) {
    for row in 0..dest_h {
        let y = dest_y + row as i32;
        if y < 0 || y >= height as i32 {
            continue;
        }
        let sy = sy0 + row;
        if sy >= image.h {
            continue;
        }
        for col in 0..dest_w {
            let x = dest_x + col as i32;
            if x < 0 || x >= width as i32 {
                continue;
            }
            let mask = cover(x, y);
            if mask == 0 {
                continue;
            }
            let sx = sx0 + col;
            if sx >= image.w {
                continue;
            }
            let si = ((sy as usize) * (image.w as usize) + sx as usize) * 4;
            let mut src = [
                image.px[si],
                image.px[si + 1],
                image.px[si + 2],
                image.px[si + 3],
            ];
            if mask < 255 {
                src[3] = ((u16::from(src[3]) * u16::from(mask) + 127) / 255) as u8;
            }
            let di = ((y as usize) * (width as usize) + x as usize) * 3;
            let dst = [rgb[di], rgb[di + 1], rgb[di + 2]];
            let mixed = over(dst, src);
            rgb[di..di + 3].copy_from_slice(&mixed);
        }
    }
}

#[cfg(not(windows))]
fn blit_image_nearest(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    image: &Rgba,
    cover: impl Fn(i32, i32) -> u8,
) {
    for row in 0..dest_h {
        let y = dest_y + row as i32;
        if y < 0 || y >= height as i32 {
            continue;
        }
        let sy = ((row as u64 * image.h as u64) / dest_h as u64).min(image.h as u64 - 1) as u32;
        for col in 0..dest_w {
            let x = dest_x + col as i32;
            if x < 0 || x >= width as i32 {
                continue;
            }
            let mask = cover(x, y);
            if mask == 0 {
                continue;
            }
            let sx = ((col as u64 * image.w as u64) / dest_w as u64).min(image.w as u64 - 1) as u32;
            let si = ((sy as usize) * (image.w as usize) + sx as usize) * 4;
            let mut src = [
                image.px[si],
                image.px[si + 1],
                image.px[si + 2],
                image.px[si + 3],
            ];
            if mask < 255 {
                src[3] = ((u16::from(src[3]) * u16::from(mask) + 127) / 255) as u8;
            }
            let di = ((y as usize) * (width as usize) + x as usize) * 3;
            let dst = [rgb[di], rgb[di + 1], rgb[di + 2]];
            let mixed = over(dst, src);
            rgb[di..di + 3].copy_from_slice(&mixed);
        }
    }
}

fn over(dst: [u8; 3], src: [u8; 4]) -> [u8; 3] {
    let a = u16::from(src[3]);
    if a == 255 {
        return [src[0], src[1], src[2]];
    }
    if a == 0 {
        return dst;
    }
    let inv = 255 - a;
    [
        ((u16::from(src[0]) * a + u16::from(dst[0]) * inv) / 255) as u8,
        ((u16::from(src[1]) * a + u16::from(dst[1]) * inv) / 255) as u8,
        ((u16::from(src[2]) * a + u16::from(dst[2]) * inv) / 255) as u8,
    ]
}

fn fill(rgb: &mut [u8], color: [u8; 3]) {
    for px in rgb.as_chunks_mut::<3>().0 {
        px.copy_from_slice(&color);
    }
}

fn fill_rect(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: [u8; 3],
) {
    for row in 0..h {
        let py = y + row;
        if py < 0 || py >= height as i32 {
            continue;
        }
        for col in 0..w {
            let px = x + col;
            if px < 0 || px >= width as i32 {
                continue;
            }
            let i = (py as usize * width as usize + px as usize) * 3;
            rgb[i..i + 3].copy_from_slice(&color);
        }
    }
}

fn blend_rect(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: [u8; 3],
    alpha: u8,
) {
    for row in 0..h {
        let py = y + row;
        if py < 0 || py >= height as i32 {
            continue;
        }
        for col in 0..w {
            let px = x + col;
            if px < 0 || px >= width as i32 {
                continue;
            }
            blend_src_over(rgb, width, height, px, py, color, alpha);
        }
    }
}

fn emu_span(emu: i64, dpi: RenderDpi) -> Result<u32, Error> {
    let px = emu_px(emu, dpi);
    if px < 1 || px > MAX_PX as i32 {
        return Err(unsupported());
    }
    Ok(px as u32)
}

fn emu_f(emu: i64, dpi: RenderDpi) -> f64 {
    dpi.emu_to_px_f(emu as f64)
}

fn emu_px(emu: i64, dpi: RenderDpi) -> i32 {
    let px = emu_f(emu, dpi);
    if !px.is_finite() {
        return 0;
    }
    px.round().clamp(-100_000.0, 100_000.0) as i32
}

fn parse_rgb(raw: &str) -> Option<[u8; 3]> {
    if raw.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(raw, 16).ok()?;
    Some([
        ((n >> 16) & 0xff) as u8,
        ((n >> 8) & 0xff) as u8,
        (n & 0xff) as u8,
    ])
}

fn encode_png(w: u32, h: u32, rgb: &[u8], dpi: RenderDpi) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // 仅非默认 DPI 写入 pHYs，使省略 dpi / dpi=96 的既有 PNG 字节保持不变。
    if !dpi.is_default() {
        let ppm = (dpi.get() / 0.0254).round() as u32;
        encoder.set_pixel_dims(Some(png::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png::Unit::Meter,
        }));
    }
    let mut writer = encoder.write_header().map_err(|_| unsupported())?;
    writer.write_image_data(rgb).map_err(|_| unsupported())?;
    drop(writer);
    Ok(out)
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::SlideImageUnsupported, "id")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flipped_solid_rect_keeps_the_same_box() {
        let xml = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipH="1" flipV="1"><a:off x="1828800" y="914400"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let (color, x, y, w, h) = plain_rect(&doc.root, &[], RenderDpi::DEFAULT).unwrap();
        assert_eq!(color, [0xEE, 0x44, 0x55]);
        assert_eq!((x, y, w, h), (192, 96, 96, 48));
    }

    #[test]
    fn grouped_rect_maps_emu_before_pixels() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="15000" cy="15000"/><a:chOff x="0" y="0"/><a:chExt cx="10000" cy="10000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let sp = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="5000" y="0"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let shape = crate::xml::parse(sp.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&shape.root, &chain, RenderDpi::DEFAULT).unwrap();
        // 5000×1.5=7500 EMU，先换算再取整是 1 像素。先取整再乘会变成 2。
        assert_eq!((x, y, w, h), (1, 0, 144, 72));
    }

    #[test]
    fn a_group_off_the_quarter_turn_fails() {
        let xml = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="100"><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/><a:chOff x="0" y="0"/><a:chExt cx="914400" cy="914400"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        assert!(group_turns(&doc.root));
    }

    #[test]
    fn a_quarter_turn_group_maps_the_solid_rects() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="762000" y="457200"/><a:ext cx="1524000" cy="609600"/><a:chOff x="762000" y="457200"/><a:chExt cx="1524000" cy="609600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        assert!(!group_turns(&group.root));
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln w="25400"><a:noFill/><a:prstDash val="solid"/></a:ln><a:effectLst/></p:spPr></p:sp>"#;
        let narrow = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="457200"/><a:ext cx="304800" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let narrow = crate::xml::parse(narrow.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (128, 0, 32, 160));
        let (_, x, y, w, h) = plain_rect(&narrow.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 120, 48, 32));
    }

    #[test]
    fn a_child_quarter_turn_maps_before_the_group() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="1371600" y="152400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="1371600" y="152400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let turned = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln w="25400"><a:noFill/><a:prstDash val="solid"/></a:ln><a:effectLst/></p:spPr></p:sp>"#;
        let plain = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="2667000" y="762000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let plain = crate::xml::parse(plain.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&turned.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 16, 32, 160));
        let (_, x, y, w, h) = plain_rect(&plain.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (280, 80, 48, 32));
    }

    #[test]
    fn a_child_turn_and_a_group_turn_compose() {
        let turned = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="2514600" y="914400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="2514600" y="914400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let flipped = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm flipH="1"><a:off x="2514600" y="3962400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="2514600" y="3962400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let flipped = crate::xml::parse(flipped.as_bytes()).unwrap();
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="1905000" y="1524000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="3810000" y="1524000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&turned.root)];
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (276, 84, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (340, 220, 32, 48));
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="1905000" y="4572000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="3810000" y="4572000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&flipped.root)];
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (416, 416, 32, 160));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (264, 480, 48, 32));
    }

    #[test]
    fn a_child_flip_keeps_the_solid_rectangle() {
        let plain = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="762000" y="762000"/><a:ext cx="2362200" cy="304800"/><a:chOff x="762000" y="762000"/><a:chExt cx="2362200" cy="304800"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let plain = crate::xml::parse(plain.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&plain.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipH="1"><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipV="1"><a:off x="2667000" y="762000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (80, 80, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (280, 80, 48, 32));

        let turned = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="1371600" y="2057400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="1371600" y="2057400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&turned.root)];
        let child = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="16200000" flipH="1"><a:off x="762000" y="2667000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let child = crate::xml::parse(child.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&child.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 216, 32, 160));

        let flipped = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm flipH="1"><a:off x="762000" y="4953000"/><a:ext cx="2362200" cy="304800"/><a:chOff x="762000" y="4953000"/><a:chExt cx="2362200" cy="304800"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let flipped = crate::xml::parse(flipped.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&flipped.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipV="1"><a:off x="762000" y="4953000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="2667000" y="4953000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (168, 520, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (80, 520, 48, 32));
    }

    #[test]
    fn a_nested_group_maps_from_the_inside_out() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="571500"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="571500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (100, 80, 80, 24));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (200, 80, 40, 24));

        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="3429000"/><a:ext cx="1333500" cy="571500"/><a:chOff x="952500" y="3429000"/><a:chExt cx="1333500" cy="571500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="3429000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="3429000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="3429000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="3429000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (176, 320, 24, 80));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (176, 420, 24, 40));
    }

    #[test]
    fn an_inner_quarter_turn_maps_before_the_outer_group() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="209550"/><a:ext cx="781050" cy="1333500"/><a:chOff x="952500" y="209550"/><a:chExt cx="781050" cy="1333500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (158, 22, 24, 80));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (158, 122, 24, 40));

        let chain = [super::super::layout_check::group_xfrm(&outer.root)];
        let extra = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="1143000"/><a:ext cx="571500" cy="190500"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let extra = crate::xml::parse(extra.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&extra.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (100, 120, 60, 20));
    }

    #[test]
    fn both_groups_turn_by_a_quarter() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="209550"/><a:ext cx="781050" cy="1333500"/><a:chOff x="952500" y="209550"/><a:chExt cx="781050" cy="1333500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (131, 109, 80, 24));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (71, 109, 40, 24));

        let chain = [super::super::layout_check::group_xfrm(&outer.root)];
        let extra = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="1143000"/><a:ext cx="571500" cy="190500"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let extra = crate::xml::parse(extra.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&extra.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (93, 51, 20, 60));
    }

    #[test]
    fn crop_percent_lands_on_whole_pixels_or_not_at_all() {
        assert_eq!(percent_px(25_000, 4), Some(1));
        assert_eq!(percent_px(33_333, 3), Some(1));
        assert_eq!(percent_px(0, 4), Some(0));
        assert_eq!(percent_px(12_500, 4), None);
        assert_eq!(percent_px(-25_000, 4), None);
    }

    #[test]
    fn one_to_one_crop_keeps_the_source_pixels() {
        let xml = r#"<p:pic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:blipFill><a:blip r:embed="rId2"/><a:srcRect l="25000" t="25000" r="25000" b="25000"/><a:stretch><a:fillRect/></a:stretch></p:blipFill></p:pic>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        assert_eq!(
            source_window(&doc.root, 4, 4)
                .unwrap()
                .and_then(CropBox::whole),
            Some((1, 1, 2, 2))
        );
        let frac = concat!(
            r#"<p:pic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" "#,
            r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<p:blipFill><a:blip r:embed="rId2"/><a:srcRect l="12500"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></p:blipFill></p:pic>"#,
        );
        let frac_doc = crate::xml::parse(frac.as_bytes()).unwrap();
        let frac_win = source_window(&frac_doc.root, 4, 4)
            .unwrap()
            .expect("frac crop");
        assert!(frac_win.whole().is_none(), "12.5% of 4px is not whole");
        assert!((frac_win.x - 0.5).abs() < 1e-9);
        assert!(frac_win.y.abs() < 1e-9);
        assert!((frac_win.w - 3.5).abs() < 1e-9);
        assert!((frac_win.h - 4.0).abs() < 1e-9);
    }

    #[test]
    fn two_stop_gradient_follows_the_office_curve() {
        let mut rgb = vec![0u8; 720 * 3];
        fill_gradient(
            &mut rgb,
            1,
            720,
            0,
            0,
            1,
            720,
            LinearGrad::ends(
                GradStop {
                    color: [0, 0, 0],
                    alpha: 255,
                },
                GradStop {
                    color: [255, 255, 255],
                    alpha: 255,
                },
                RIGHT_ANGLE,
                None,
            ),
        );
        let at = |y: usize| rgb[y * 3];
        assert_eq!(at(180), 105);
        assert_eq!(at(360), 186);
        assert_eq!(at(540), 238);

        let mut navy = vec![0u8; 720 * 3];
        fill_gradient(
            &mut navy,
            1,
            720,
            0,
            0,
            1,
            720,
            LinearGrad::ends(
                GradStop {
                    color: [0x0B, 0x25, 0x45],
                    alpha: 255,
                },
                GradStop {
                    color: [0x1B, 0x6C, 0xA8],
                    alpha: 255,
                },
                RIGHT_ANGLE,
                None,
            ),
        );
        assert_eq!(&navy[360 * 3..360 * 3 + 3], &[21, 82, 130]);
    }

    #[test]
    fn round_rect_stroke_covers_only_the_outer_pixel() {
        let mut rgb = vec![0u8; 8 * 6 * 3];
        let fill = RgbaFill {
            color: [255, 255, 255],
            alpha: 255,
            on: true,
        };
        fill_round(&mut rgb, 8, 6, 1, 1, 6, 4, 7, 5, 0, 0, fill, None);
        stroke_round(&mut rgb, 8, 6, 1, 1, 6, 4, 0, 1, 7, 5, [1, 2, 3]);
        assert_eq!(&rgb[(8 + 1) * 3..][..3], &[1, 2, 3]);
        assert_eq!(&rgb[(3 * 8 + 3) * 3..][..3], &[255, 255, 255]);

        // 半径 3、线宽 1 时，实色直边从第 4 像素开始。拐角像素走圆弧。
        let mut curved = vec![255u8; 16 * 24 * 3];
        let white = RgbaFill {
            color: [255, 255, 255],
            alpha: 255,
            on: true,
        };
        let inset = stroke_inset(3.0, 1.0);
        assert_eq!(inset, 4);
        paint_round_corners(
            &mut curved,
            16,
            24,
            1,
            1,
            14,
            20,
            15,
            21,
            inset,
            3.0,
            1.0,
            white,
            None,
            [1, 2, 3],
        );
        fill_round(
            &mut curved,
            16,
            24,
            1,
            1,
            14,
            20,
            15,
            21,
            3,
            inset,
            white,
            None,
        );
        stroke_round(
            &mut curved,
            16,
            24,
            1,
            1,
            14,
            20,
            inset,
            1,
            15,
            21,
            [1, 2, 3],
        );
        let at = |buf: &[u8], x: usize, y: usize| {
            let i = (y * 16 + x) * 3;
            [buf[i], buf[i + 1], buf[i + 2]]
        };
        assert_eq!(at(&curved, 1, 1), [255, 255, 255]);
        assert_eq!(at(&curved, 1, 5), [1, 2, 3]);
        let arc = at(&curved, 4, 1);
        assert!(arc[0] < 128, "圆弧没有描边 {arc:?}");
    }

    #[test]
    fn drawingml_font_slot_splits_digits_from_han() {
        assert!(matches!(font_slot('1', "zh-CN"), FontSlot::Latin));
        assert!(matches!(font_slot(' ', "zh-CN"), FontSlot::Latin));
        assert!(matches!(font_slot('万', "zh-CN"), FontSlot::Ea));
        assert!(matches!(font_slot('\u{201C}', "zh-CN"), FontSlot::Ea));
        assert!(matches!(font_slot('\u{201C}', "en-US"), FontSlot::Latin));
        assert!(matches!(font_slot('ا', "ar-SA"), FontSlot::Cs));
    }

    #[test]
    fn stroked_ellipse_device_box_grows_and_shrinks_by_half_stroke() {
        // stroke_f 1.333 → half rounds to 1px; outer expands, fill contracts (algn=ctr).
        let oval = Oval {
            x: 104.987,
            y: 225.722,
            w: 73.491,
            h: 73.491,
            fill: RgbaFill {
                color: [46, 117, 182],
                alpha: 255,
                on: true,
            },
            grad: None,
            stroke: Some([46, 117, 182]),
            align_in: false,
            stroke_f: 1.333,
            ang: 0.0,
            flip_h: false,
            flip_v: false,
        };
        assert_eq!(ellipse_device_box(&oval, true), Some((104, 225, 75, 75)));
        assert_eq!(ellipse_device_box(&oval, false), Some((106, 227, 71, 71)));
        let carried = Oval { x: 388.451, ..oval };
        assert_eq!(ellipse_device_box(&carried, true), Some((387, 225, 76, 75)));
    }

    #[test]
    fn table_header_uses_minor_font_and_bold_white() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:t>季度</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let fonts = MinorFonts {
            latin: "Calibri".to_string(),
            ea: "微软雅黑".to_string(),
        };
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let line = cell_line(&pkg, part, &doc.root, &fonts, true, RenderDpi::DEFAULT).unwrap();
        assert_eq!(line.latin, "Calibri");
        assert_eq!(line.ea, "微软雅黑");
        assert!(line.bold);
        assert_eq!(line.color, [255, 255, 255]);
        assert!((line.px - 24.0).abs() < 0.01, "{}", line.px);
        assert_eq!(line.align, "l");
        let body = cell_line(&pkg, part, &doc.root, &fonts, false, RenderDpi::DEFAULT).unwrap();
        assert!(!body.bold);
        assert_eq!(body.color, [0, 0, 0]);
    }

    #[test]
    fn table_run_properties_override_the_header_style() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1400" b="0"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="宋体"/></a:rPr><a:t>A</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let fonts = MinorFonts {
            latin: "Calibri".to_string(),
            ea: "微软雅黑".to_string(),
        };
        let pkg = Package::create();
        let line = cell_line(
            &pkg,
            "ppt/slides/slide1.xml",
            &doc.root,
            &fonts,
            true,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(line.latin, "Arial");
        assert_eq!(line.ea, "宋体");
        assert!(!line.bold);
        assert_eq!(line.color, [255, 0, 0]);
        assert!((line.px - 14.0 * 96.0 / 72.0).abs() < 0.01, "{}", line.px);
    }

    #[test]
    fn medium_style_header_is_only_the_known_guid() {
        let on = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr></a:tbl>"#;
        let off = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="0"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr></a:tbl>"#;
        let other = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="1"><a:tableStyleId>{00000000-0000-0000-0000-000000000000}</a:tableStyleId></a:tblPr></a:tbl>"#;
        assert!(header_is_bold_light(
            &crate::xml::parse(on.as_bytes()).unwrap().root
        ));
        assert!(!header_is_bold_light(
            &crate::xml::parse(off.as_bytes()).unwrap().root
        ));
        assert!(!header_is_bold_light(
            &crate::xml::parse(other.as_bytes()).unwrap().root
        ));
    }

    #[test]
    fn default_table_grid_is_two_pixel_half_black() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..24).contains(&x) && (8..24).contains(&y) {
                    [0x00, 0xAA, 0x00]
                } else {
                    [0xAA, 0xBB, 0xCC]
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            [0, 0, 0],
            true,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [0x55, 0x5D, 0x66], "左边外侧");
        assert_eq!(at(8, 16), [0x00, 0x55, 0x00], "左边内侧");
        assert_eq!(at(9, 16), [0x00, 0xAA, 0x00], "左边内侧下一列仍是填色");
        assert_eq!(at(23, 16), [0x00, 0x55, 0x00], "右边内侧");
        assert_eq!(at(24, 16), [0x55, 0x5D, 0x66], "右边外侧");
        assert_eq!(at(16, 7), [0x55, 0x5D, 0x66], "上边外侧");
        assert_eq!(at(16, 8), [0x00, 0x55, 0x00], "上边内侧");
        assert_eq!(at(16, 23), [0x00, 0x55, 0x00], "下边内侧");
        assert_eq!(at(16, 24), [0x55, 0x5D, 0x66], "下边外侧");
        assert_eq!(at(4, 16), [0xAA, 0xBB, 0xCC], "框外页底不动");
        assert_eq!(at(8, 8), [0x00, 0x2A, 0x00], "内角两次 50% 叠在填色上");
    }

    #[test]
    fn default_table_grid_half_accent_uses_the_same_two_pixel_coverage() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let fill = [233, 237, 244];
        let page = [170, 187, 204];
        let accent = [79, 129, 189];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..24).contains(&x) && (8..24).contains(&y) {
                    fill
                } else {
                    page
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            accent,
            true,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [125, 158, 197], "左边外侧 50% accent1 叠在页底");
        assert_eq!(
            at(8, 16),
            [156, 183, 217],
            "左边内侧 50% accent1 叠在 80% 带"
        );
        assert_eq!(at(9, 16), fill, "左边内侧下一列仍是填色");
        assert_eq!(at(16, 7), [125, 158, 197], "上边外侧");
        assert_eq!(at(16, 8), [156, 183, 217], "上边内侧");
        assert_eq!(at(4, 16), page, "框外页底不动");
    }

    #[test]
    fn default_table_grid_can_omit_inner_verticals() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let fill = [233, 237, 244];
        let page = [170, 187, 204];
        let accent = [79, 129, 189];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..40).contains(&x) && (8..24).contains(&y) {
                    fill
                } else {
                    page
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24, 40],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            accent,
            false,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [125, 158, 197], "左边外侧仍画");
        assert_eq!(at(8, 16), [156, 183, 217], "左边内侧仍画");
        assert_eq!(at(39, 16), [156, 183, 217], "右边内侧仍画");
        assert_eq!(at(40, 16), [125, 158, 197], "右边外侧仍画");
        assert_eq!(at(16, 7), [125, 158, 197], "上边外侧仍画");
        assert_eq!(at(16, 8), [156, 183, 217], "上边内侧仍画");
        assert_eq!(at(23, 16), fill, "竖向内线左侧不画");
        assert_eq!(at(24, 16), fill, "竖向内线本身不画");
    }

    #[test]
    fn table_grid_edges_round_the_cumulative_emu() {
        assert_eq!(
            table_grid_edges(192, &[812800, 812800, 812800], RenderDpi::DEFAULT),
            vec![192, 277, 363, 448]
        );
        assert_eq!(
            table_grid_edges(384, &[914400, 914400], RenderDpi::DEFAULT),
            vec![384, 480, 576]
        );
    }

    #[test]
    fn translucent_ellipse_composites_over_the_page() {
        let mut rgb = vec![0u8; 80 * 80 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[25, 100, 156]);
        }
        fill_ellipse(
            &mut rgb,
            80,
            80,
            &Oval {
                x: 10.0,
                y: 10.0,
                w: 40.0,
                h: 40.0,
                fill: RgbaFill {
                    color: [255, 255, 255],
                    alpha: 26,
                    on: true,
                },
                grad: None,
                stroke: Some([46, 117, 182]),
                align_in: false,
            stroke_f: 1.333,
                ang: 0.0,
                flip_h: false,
                flip_v: false,
            },
        );
        let at = |x: usize, y: usize| {
            let i = (y * 80 + x) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        let center = at(30, 30);
        assert_eq!(center, [48, 116, 166], "圆心应叠在页底上 {center:?}");
        assert_eq!(at(1, 1), [25, 100, 156]);
    }

    #[test]
    fn ellipse_edge_is_partial_not_a_step() {
        let signed = ellipse_signed(10, 15, 10.5, 10.5, 5.0, 5.0);
        assert!(signed.abs() < 1e-9, "{signed}");
        let edge = ellipse_cover(10, 15, 10.5, 10.5, 5.0, 5.0);
        assert!(edge > 0.4 && edge < 0.6, "{edge}");
        assert_eq!(ellipse_cover(10, 10, 10.5, 10.5, 5.0, 5.0), 1.0);
        assert_eq!(ellipse_cover(10, 20, 10.5, 10.5, 5.0, 5.0), 0.0);
    }

    #[test]
    fn para_lines_keep_text_after_a_break() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="112233"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>AAAA</a:t></a:r><a:br/><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="112233"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>BBBB</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let lines = para_lines(&pkg, part, &doc.root, RenderDpi::DEFAULT, None, None, false);
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            ["AAAA", "BBBB"]
        );
        assert_eq!(lines[1].color, [0x11, 0x22, 0x33]);
        assert_eq!(lines[1].latin, "Calibri");
        assert_eq!(
            para_line(&pkg, part, &doc.root, RenderDpi::DEFAULT)
                .unwrap()
                .text,
            "AAAA"
        );
    }

    #[test]
    fn text_line_italic_and_cap_all_and_field_text() {
        let italic = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800" i="1"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>HHHHHH</a:t></a:r></a:p>"#;
        let cap = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800" cap="all"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>hhhhhh</a:t></a:r></a:p>"#;
        let field = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:fld id="{00000000-0000-0000-0000-000000000001}" type="slidenum"><a:rPr sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>HHHHHH</a:t></a:fld></a:p>"#;
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let italic_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(italic.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert!(italic_line.italic, "rPr i=1 should set italic");
        assert_eq!(italic_line.text, "HHHHHH");
        let cap_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(cap.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(cap_line.text, "HHHHHH");
        assert!(!cap_line.italic);
        let field_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(field.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(field_line.text, "HHHHHH");
        assert_eq!(field_line.latin, "Calibri");
    }

    #[test]
    fn para_lines_read_spcpts_and_indent() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:pPr algn="l" marL="457200" indent="91440"><a:spcBef><a:spcPts val="2400"/></a:spcBef><a:spcAft><a:spcPts val="1200"/></a:spcAft></a:pPr><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>AAAA</a:t></a:r></a:p>"#;
        let pkg = Package::create();
        let line = para_line(
            &pkg,
            "ppt/slides/slide1.xml",
            &crate::xml::parse(xml.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert!(
            (line.space_before - 32.0).abs() < 0.01,
            "{}",
            line.space_before
        );
        assert!(
            (line.space_after - 16.0).abs() < 0.01,
            "{}",
            line.space_after
        );
        assert!(
            (line.margin_left - 48.0).abs() < 0.01,
            "{}",
            line.margin_left
        );
        assert!(
            (line.first_indent - 9.6).abs() < 0.01,
            "{}",
            line.first_indent
        );
        assert_eq!(line.align, "l");
    }

    #[test]
    fn translucent_gradient_blends_over_the_page() {
        let mut rgb = vec![0u8; 10 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        }
        fill_gradient(
            &mut rgb,
            10,
            1,
            0,
            0,
            10,
            1,
            LinearGrad::ends(
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                0,
                None,
            ),
        );
        let over =
            |dst: u8, src: u8| ((u16::from(src) * 128 + u16::from(dst) * 127 + 127) / 255) as u8;
        let mixed = [over(0xAA, 255), over(0xBB, 0), over(0xCC, 0)];
        assert_eq!(&rgb[..3], &mixed);
        assert_ne!(&rgb[..3], &[0xAA, 0xBB, 0xCC]);
        assert_ne!(&rgb[..3], &[255, 0, 0]);
    }

    #[test]
    fn translucent_red_blue_gradient_matches_srgb_float_composite() {
        let mut rgb = vec![0u8; 96 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        }
        fill_gradient(
            &mut rgb,
            96,
            1,
            0,
            0,
            96,
            1,
            LinearGrad::ends(
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                GradStop {
                    color: [0, 0, 255],
                    alpha: 128,
                },
                0,
                None,
            ),
        );
        let at = |x: usize| [rgb[x * 3], rgb[x * 3 + 1], rgb[x * 3 + 2]];
        // 与 Office 16.0 96x48 半透明红到蓝金样的端点和中点一致。
        assert_eq!(at(0), [212, 93, 102]);
        assert_eq!(at(48), [148, 93, 166]);
        assert_eq!(at(95), [85, 93, 229]);
        assert_ne!(at(24), at(0));
        assert_ne!(at(24), at(95));
    }

    #[test]
    fn default_line_spacing_is_120_percent_of_em() {
        let line = |px: f32| TextLine {
            text: "AAAA".to_string(),
            px,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            latin: "Calibri".to_string(),
            ea: String::new(),
            cs: String::new(),
            sym: String::new(),
            lang: String::new(),
            align: "l".to_string(),
            space_before: 0.0,
            space_after: 0.0,
            margin_left: 0.0,
            first_indent: 0.0,
            hang_bullet: String::new(),
            alpha: 255,
            spc_px: 0.0,
            small_cap_px: 0.0,
            small_cap: Vec::new(),
            baseline_dy: 0.0,
        };
        assert!((line_em(&line(24.0)) - 28.8).abs() < 1e-9);
        assert!((line_em(&line(48.0)) - 57.6).abs() < 1e-9);
        assert!((line_em(&line(96.0)) - 115.2).abs() < 1e-9);
    }

    fn blank(w: u32, h: u32) -> Vec<u8> {
        vec![255; (w * h * 3) as usize]
    }

    #[test]
    fn a_two_pixel_horizontal_line_is_a_solid_block() {
        let w = 400u32;
        let h = 200u32;
        let mut rgb = blank(w, h);
        paint_h_line(&mut rgb, w, h, 96, 288, 96, 2, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 95), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 288, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
    }

    #[test]
    fn a_two_pixel_vertical_line_is_a_solid_block() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        paint_v_line(&mut rgb, w, h, 96, 96, 288, 2, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 95, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 287), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 288), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);
    }

    #[test]
    fn a_one_pixel_horizontal_line_has_three_quarter_caps() {
        let w = 400u32;
        let h = 200u32;
        let mut rgb = blank(w, h);
        paint_h_line(&mut rgb, w, h, 96, 288, 96, 1, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 97, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 288, 96), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 96, 95), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
        let mut red = blank(w, h);
        paint_h_line(&mut red, w, h, 96, 288, 96, 1, [238, 68, 85]);
        assert_eq!(pixel(&red, w, 97, 96), [238, 68, 85]);
        assert_ne!(pixel(&red, w, 96, 96), [238, 68, 85]);
        assert_ne!(pixel(&red, w, 96, 96), [255, 255, 255]);
    }

    #[test]
    fn a_one_pixel_vertical_line_has_asymmetric_caps() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        paint_v_line(&mut rgb, w, h, 96, 96, 288, 1, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&rgb, w, 96, 97), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 287), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 288), [32, 32, 32]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 95), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 289), [255, 255, 255]);
        let mut red = blank(w, h);
        paint_v_line(&mut red, w, h, 96, 96, 288, 1, [238, 68, 85]);
        assert_eq!(pixel(&red, w, 96, 100), [238, 68, 85]);
        assert_eq!(pixel(&red, w, 96, 96), [244, 138, 149]);
        assert_eq!(pixel(&red, w, 96, 288), [240, 91, 106]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_diagonal_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        assert!(paint_diag_line(
            &mut rgb,
            w,
            h,
            96,
            96,
            288,
            288,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&rgb, w, 96, 96), [112, 112, 112]);
        assert_eq!(pixel(&rgb, w, 97, 97), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 288, 288), [80, 80, 80]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
        let mut shallow = blank(w, h);
        assert!(paint_diag_line(
            &mut shallow,
            w,
            h,
            96,
            96,
            288,
            144,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&shallow, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&shallow, w, 288, 144), [64, 64, 64]);
        let mut flipped = blank(w, h);
        assert!(paint_diag_line(
            &mut flipped,
            w,
            h,
            288,
            96,
            96,
            288,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 288, 96), [112, 112, 112]);
        assert_eq!(pixel(&flipped, w, 96, 288), [80, 80, 80]);
        let mut two = blank(w, h);
        assert!(paint_diag_line(
            &mut two,
            w,
            h,
            96,
            96,
            288,
            288,
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [8, 8, 8]);
        assert_eq!(pixel(&two, w, 97, 97), [0, 0, 0]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_elbow_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut l = blank(w, h);
        assert!(paint_elbow_line(
            &mut l,
            w,
            h,
            &[(96.0, 96.0), (288.0, 96.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&l, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&l, w, 200, 96), [0, 0, 0]);
        assert_eq!(pixel(&l, w, 288, 96), [48, 48, 48]);
        assert_eq!(pixel(&l, w, 288, 200), [0, 0, 0]);
        assert_eq!(pixel(&l, w, 288, 288), [32, 32, 32]);
        let mut flipped = blank(w, h);
        assert!(paint_elbow_line(
            &mut flipped,
            w,
            h,
            &[(96.0, 288.0), (288.0, 288.0), (288.0, 96.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 96, 288), [64, 64, 64]);
        assert_eq!(pixel(&flipped, w, 288, 288), [16, 16, 16]);
        assert_eq!(pixel(&flipped, w, 288, 96), [96, 96, 96]);
        let mut z = blank(w, h);
        assert!(paint_elbow_line(
            &mut z,
            w,
            h,
            &[(96.0, 96.0), (144.0, 96.0), (144.0, 288.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&z, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&z, w, 144, 96), [48, 48, 48]);
        assert_eq!(pixel(&z, w, 144, 288), [16, 16, 16]);
        assert_eq!(pixel(&z, w, 288, 288), [64, 64, 64]);
        let mut frac = blank(w, h);
        assert!(paint_elbow_line(
            &mut frac,
            w,
            h,
            &[(96.0, 96.0), (153.6, 96.0), (153.6, 288.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&frac, w, 153, 200), [255, 255, 255]);
        assert_ne!(pixel(&frac, w, 154, 200), [255, 255, 255]);
        let mut two = blank(w, h);
        assert!(paint_elbow_line(
            &mut two,
            w,
            h,
            &[(96.0, 96.0), (288.0, 96.0), (288.0, 288.0)],
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 96, 95), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 95), [96, 96, 96]);
        assert_eq!(pixel(&two, w, 288, 287), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 288), [255, 255, 255]);
    }

    #[test]
    fn bent4_and_bent5_follow_the_preset_guides() {
        let x = 914_400;
        let y = 914_400;
        let cx = 1_828_800;
        let cy = 1_828_800;
        let px = |pt: (f32, f32)| (pt.0, pt.1);
        let b4 = elbow_points(
            "bentConnector4",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b4.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (288.0, 192.0),
                (288.0, 288.0)
            ]
        );
        let b4h = elbow_points(
            "bentConnector4",
            x,
            y,
            cx,
            cy,
            true,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b4h.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (288.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (96.0, 192.0),
                (96.0, 288.0)
            ]
        );
        let b5 = elbow_points(
            "bentConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            75_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b5.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (144.0, 192.0),
                (240.0, 192.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let b5d = elbow_points(
            "bentConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b5d.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let mid = elbow_points(
            "bentConnector3",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            mid.iter().copied().map(px).collect::<Vec<_>>(),
            vec![(96.0, 96.0), (144.0, 96.0), (144.0, 288.0), (288.0, 288.0)]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_multi_elbow_keeps_the_turns() {
        let w = 400u32;
        let h = 400u32;
        let mut b4 = blank(w, h);
        assert!(paint_elbow_line(
            &mut b4,
            w,
            h,
            &[
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (288.0, 192.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&b4, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 144, 96), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 192, 144), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 240, 192), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 288, 240), [255, 255, 255]);
        assert_eq!(pixel(&b4, w, 240, 144), [255, 255, 255]);
        let mut b5 = blank(w, h);
        assert!(paint_elbow_line(
            &mut b5,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (144.0, 192.0),
                (240.0, 192.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&b5, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 144, 144), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 192, 192), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 240, 240), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&b5, w, 200, 120), [255, 255, 255]);
    }

    #[test]
    fn curved4_and_curved5_follow_the_preset_guides() {
        let x = 914_400;
        let y = 914_400;
        let cx = 1_828_800;
        let cy = 1_828_800;
        let c4 = curve_points(
            "curvedConnector4",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c4,
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (216.0, 192.0),
                (240.0, 192.0),
                (264.0, 192.0),
                (288.0, 240.0),
                (288.0, 288.0)
            ]
        );
        let c4h = curve_points(
            "curvedConnector4",
            x,
            y,
            cx,
            cy,
            true,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c4h,
            vec![
                (288.0, 96.0),
                (240.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (168.0, 192.0),
                (144.0, 192.0),
                (120.0, 192.0),
                (96.0, 240.0),
                (96.0, 288.0)
            ]
        );
        let c5 = curve_points(
            "curvedConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            75_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c5,
            vec![
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 120.0),
                (144.0, 144.0),
                (144.0, 168.0),
                (168.0, 192.0),
                (192.0, 192.0),
                (216.0, 192.0),
                (240.0, 216.0),
                (240.0, 240.0),
                (240.0, 264.0),
                (264.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let c5d = curve_points(
            "curvedConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c5d,
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 216.0),
                (192.0, 240.0),
                (192.0, 264.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let c3 = curve_points(
            "curvedConnector3",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c3,
            vec![
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 144.0),
                (144.0, 192.0),
                (144.0, 240.0),
                (216.0, 288.0),
                (288.0, 288.0)
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_multi_curve_keeps_the_turns() {
        let w = 400u32;
        let h = 400u32;
        let mut c4 = blank(w, h);
        assert!(paint_curve_line(
            &mut c4,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (216.0, 192.0),
                (240.0, 192.0),
                (264.0, 192.0),
                (288.0, 240.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&c4, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 192, 144), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 240, 192), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&c4, w, 130, 200), [255, 255, 255]);
        let mut c5 = blank(w, h);
        assert!(paint_curve_line(
            &mut c5,
            w,
            h,
            &[
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 120.0),
                (144.0, 144.0),
                (144.0, 168.0),
                (168.0, 192.0),
                (192.0, 192.0),
                (216.0, 192.0),
                (240.0, 216.0),
                (240.0, 240.0),
                (240.0, 264.0),
                (264.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&c5, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 144, 144), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 192, 192), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 240, 240), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&c5, w, 200, 120), [255, 255, 255]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_curve_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut c2 = blank(w, h);
        assert!(paint_curve_line(
            &mut c2,
            w,
            h,
            &[(96.0, 96.0), (192.0, 96.0), (288.0, 192.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&c2, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&c2, w, 97, 96), [64, 64, 64]);
        assert_eq!(pixel(&c2, w, 192, 96), [255, 255, 255]);
        assert_eq!(pixel(&c2, w, 205, 136), [64, 64, 64]);
        assert_eq!(pixel(&c2, w, 288, 285), [0, 0, 0]);
        assert_eq!(pixel(&c2, w, 288, 288), [32, 32, 32]);
        let mut flipped = blank(w, h);
        assert!(paint_curve_line(
            &mut flipped,
            w,
            h,
            &[(96.0, 288.0), (192.0, 288.0), (288.0, 192.0), (288.0, 96.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 96, 288), [64, 64, 64]);
        assert_eq!(pixel(&flipped, w, 288, 96), [96, 96, 96]);
        assert_eq!(pixel(&flipped, w, 288, 97), [0, 0, 0]);
        let mut c3 = blank(w, h);
        assert!(paint_curve_line(
            &mut c3,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 144.0),
                (192.0, 192.0),
                (192.0, 240.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&c3, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&c3, w, 192, 192), [8, 8, 8]);
        assert_eq!(pixel(&c3, w, 285, 288), [0, 0, 0]);
        assert_eq!(pixel(&c3, w, 288, 288), [64, 64, 64]);
        let mut frac = blank(w, h);
        assert!(paint_curve_line(
            &mut frac,
            w,
            h,
            &[
                (96.0, 96.0),
                (124.8, 96.0),
                (153.6, 144.0),
                (153.6, 192.0),
                (153.6, 240.0),
                (220.8, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&frac, w, 153, 192), [167, 167, 167]);
        assert_eq!(pixel(&frac, w, 154, 192), [88, 88, 88]);
        let mut two = blank(w, h);
        assert!(paint_curve_line(
            &mut two,
            w,
            h,
            &[(96.0, 96.0), (192.0, 96.0), (288.0, 192.0), (288.0, 288.0)],
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [32, 32, 32]);
        assert_eq!(pixel(&two, w, 96, 95), [88, 88, 88]);
        assert_eq!(pixel(&two, w, 234, 163), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 287), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 288), [191, 191, 191]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_rect_stroke_matches_office_corners() {
        let w = 400u32;
        let h = 400u32;
        let mut one = blank(w, h);
        assert!(paint_stroked_rect(
            &mut one,
            w,
            h,
            96,
            96,
            192,
            192,
            Some([255, 255, 255]),
            [0, 0, 0],
            1
        ));
        assert_eq!(pixel(&one, w, 96, 96), [48, 48, 48]);
        assert_eq!(pixel(&one, w, 288, 96), [48, 48, 48]);
        assert_eq!(pixel(&one, w, 96, 288), [16, 16, 16]);
        assert_eq!(pixel(&one, w, 288, 288), [16, 16, 16]);
        assert_eq!(pixel(&one, w, 192, 96), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 96, 192), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 288, 192), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 192, 288), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 97, 97), [255, 255, 255]);
        let mut two = blank(w, h);
        assert!(paint_stroked_rect(
            &mut two,
            w,
            h,
            96,
            96,
            192,
            192,
            None,
            [0, 0, 0],
            2
        ));
        assert_eq!(pixel(&two, w, 95, 95), [120, 120, 120]);
        assert_eq!(pixel(&two, w, 288, 95), [96, 96, 96]);
        assert_eq!(pixel(&two, w, 288, 288), [32, 32, 32]);
        assert_eq!(pixel(&two, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 192, 95), [0, 0, 0]);
        let mut on_bg = blank(w, h);
        for py in 0..h as i32 {
            for px in 0..w as i32 {
                let i = (py as usize * w as usize + px as usize) * 3;
                on_bg[i..i + 3].copy_from_slice(&[0xAA, 0xBB, 0xCC]);
            }
        }
        assert!(paint_stroked_rect(
            &mut on_bg,
            w,
            h,
            96,
            96,
            192,
            192,
            Some([255, 255, 255]),
            [0, 0, 0],
            1
        ));
        assert_eq!(pixel(&on_bg, w, 96, 96), [36, 38, 41]);
        assert_eq!(pixel(&on_bg, w, 288, 288), [12, 13, 14]);
        assert_eq!(pixel(&on_bg, w, 10, 10), [0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn translucent_solid_rect_matches_office_src_over() {
        let w = 40u32;
        let h = 40u32;
        let fill_bg = |rgb: &mut [u8], color: [u8; 3]| {
            for px in rgb.chunks_mut(3) {
                px.copy_from_slice(&color);
            }
        };
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut rgb, [0xAA, 0xBB, 0xCC]);
        blend_rect(&mut rgb, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55], 128);
        assert_eq!(pixel(&rgb, w, 4, 4), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&rgb, w, 19, 11), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&rgb, w, 3, 4), [0xAA, 0xBB, 0xCC]);
        // 一次除法的 blend 会得到 CC7F90，不能拿来画这一档。
        let mut one_shot = [0xAA, 0xBB, 0xCC];
        {
            let c = 128u16;
            for (k, src) in [0xEEu8, 0x44, 0x55].into_iter().enumerate() {
                let dst = u16::from(one_shot[k]);
                one_shot[k] = ((u16::from(src) * c + dst * (255 - c) + 127) / 255) as u8;
            }
        }
        assert_eq!(one_shot, [0xCC, 0x7F, 0x90]);

        let cases = [
            (
                [0xEE, 0x44, 0x55],
                [0xFF, 0xFF, 0xFF],
                128,
                [0xF6, 0xA1, 0xAA],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0x00, 0x00, 0x00],
                128,
                [0x77, 0x22, 0x2B],
            ),
            (
                [0x00, 0x00, 0xFF],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0x5D, 0xE6],
            ),
            (
                [0xFF, 0xFF, 0xFF],
                [0xAA, 0xBB, 0xCC],
                128,
                [0xD5, 0xDD, 0xE6],
            ),
            (
                [0x00, 0x00, 0x00],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0x5D, 0x66],
            ),
            (
                [0x00, 0xFF, 0x00],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0xDD, 0x66],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0x11, 0x22, 0x33],
                128,
                [0x7F, 0x33, 0x44],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                64,
                [0xBB, 0x9D, 0xAE],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                191,
                [0xDD, 0x62, 0x73],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                26,
                [0xB1, 0xAF, 0xC0],
            ),
        ];
        for (src, dst, cov, want) in cases {
            let mut page = vec![0u8; (w * h * 3) as usize];
            fill_bg(&mut page, dst);
            blend_rect(&mut page, w, h, 8, 8, 8, 8, src, cov);
            assert_eq!(
                pixel(&page, w, 10, 10),
                want,
                "src={src:?} dst={dst:?} cov={cov}"
            );
        }

        // 不透明红上面再叠 50% 蓝，以及两个 50% 连续叠在页底上。
        let mut over = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut over, [0xAA, 0xBB, 0xCC]);
        fill_rect(&mut over, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55]);
        blend_rect(&mut over, w, h, 12, 4, 16, 8, [0x00, 0x00, 0xFF], 128);
        assert_eq!(pixel(&over, w, 8, 6), [0xEE, 0x44, 0x55]);
        assert_eq!(pixel(&over, w, 14, 6), [0x77, 0x22, 0xAA]);
        assert_eq!(pixel(&over, w, 24, 6), [0x55, 0x5D, 0xE6]);

        let mut two = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut two, [0xAA, 0xBB, 0xCC]);
        blend_rect(&mut two, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55], 128);
        blend_rect(&mut two, w, h, 12, 4, 16, 8, [0x00, 0x00, 0xFF], 128);
        assert_eq!(pixel(&two, w, 8, 6), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&two, w, 14, 6), [0x66, 0x3F, 0xC8]);
        assert_eq!(pixel(&two, w, 24, 6), [0x55, 0x5D, 0xE6]);
    }

    fn pixel(rgb: &[u8], w: u32, x: i32, y: i32) -> [u8; 3] {
        let i = (y as usize * w as usize + x as usize) * 3;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    }

    #[cfg(windows)]
    #[test]
    fn slide_multiline_layout_follows_windows_cell_and_120_pitch() {
        // 验收：行距 1.2 倍字号；首墨走 Windows 单元格模型。
        // Office 16.0 金图 12/18/24 磅与此对齐，36/48/72 磅金图再高 1 像素。
        // 不要求灰阶与 Slide.Export 逐像素一致。
        let line = |pt: f64| TextLine {
            text: "AAAA".to_string(),
            px: (pt * 96.0 / 72.0) as f32,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            latin: "Calibri".to_string(),
            ea: String::new(),
            cs: String::new(),
            sym: String::new(),
            lang: String::new(),
            align: "l".to_string(),
            space_before: 0.0,
            space_after: 0.0,
            margin_left: 0.0,
            first_indent: 0.0,
            hang_bullet: String::new(),
            alpha: 255,
            spc_px: 0.0,
            small_cap_px: 0.0,
            small_cap: Vec::new(),
            baseline_dy: 0.0,
        };
        let office_first = [
            (12.0, 5),
            (18.0, 7),
            (24.0, 9),
            (36.0, 14),
            (48.0, 19),
            (72.0, 29),
        ];
        for (pt, office_dy) in office_first {
            let width = 400u32;
            let height = 400u32;
            let mut rgb = vec![255u8; (width * height * 3) as usize];
            let row = line(pt);
            let pitch = line_em(&row);
            let second = TextLine {
                text: "BBBB".to_string(),
                ..line(pt)
            };
            paint_text_block(
                &[row, second],
                0,
                0,
                400,
                400,
                "t",
                false,
                &mut rgb,
                width,
                height,
            );
            let ink_rows: Vec<i32> = (0..height as i32)
                .filter(|&y| {
                    (0..width as i32).any(|x| {
                        let i = (y as usize * width as usize + x as usize) * 3;
                        rgb[i] < 254 || rgb[i + 1] < 254 || rgb[i + 2] < 254
                    })
                })
                .collect();
            assert!(ink_rows.len() >= 2, "pt={pt} 应画出墨迹");
            let first = ink_rows[0];
            // 第二行首墨：在第一行首墨加一个行距附近寻找新的墨迹带。
            let expected_second = (f64::from(first) + pitch).round() as i32;
            let second_ink = ink_rows
                .iter()
                .copied()
                .find(|&y| (y - expected_second).abs() <= 1)
                .unwrap_or_else(|| {
                    panic!("pt={pt} 找不到第二行首墨, first={first}, expect~{expected_second}, rows={ink_rows:?}")
                });
            let face =
                Face::open_named((pt * 96.0 / 72.0) as f32, false, "Calibri").expect("Calibri");
            let mut cell_first = None;
            face.draw_slide("AAAA", 0.0, 0.0, [0, 0, 0], |_, y, _, cov| {
                if cov > 0 {
                    cell_first = Some(cell_first.map_or(y, |v: i32| v.min(y)));
                }
            });
            let cell_dy = cell_first.expect("cell ink");
            assert_eq!(first, cell_dy, "pt={pt} 块排版首墨应等于单元格模型");
            assert!(
                (second_ink - first - pitch.round() as i32).abs() <= 1,
                "pt={pt} pitch first={first} second={second_ink} em={pitch}"
            );
            let residual = first - office_dy;
            if pt <= 24.0 {
                assert_eq!(
                    residual, 0,
                    "pt={pt} 应对齐 Office 首墨 {office_dy}, 实际 {first}"
                );
            } else {
                assert_eq!(
                    residual, 1,
                    "pt={pt} 相对 Office 首墨 {office_dy} 的已知残余应是 +1, 实际 first={first}"
                );
            }
        }
    }

    #[test]
    fn round_rect_straight_edges_are_fully_covered() {
        // Office 16.0 竖直直边是整像素实心。192x96、半径 16 时，左右列不得叠到页底。
        let width = 200u32;
        let height = 100u32;
        let page = [170u8, 187, 204];
        let mut rgb = Vec::new();
        rgb.extend(std::iter::repeat_n(page, (width * height) as usize).flatten());
        let fill = RgbaFill {
            color: [0, 170, 0],
            alpha: 255,
            on: true,
        };
        assert!(fill_round_device(
            &mut rgb, width, height, 4, 2, 192, 96, 16.0, fill, None,
        ));
        let at = |x: i32, y: i32| -> [u8; 3] {
            let i = (y as usize * width as usize + x as usize) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        // 直边中点在 y=2+16 到 y=2+96-16 之间。
        assert_eq!(at(4, 50), [0, 170, 0]);
        assert_eq!(at(195, 50), [0, 170, 0]);
        assert_eq!(at(3, 50), page);
        assert_eq!(at(196, 50), page);

        // 与手测页同一外接矩形：slide 上 (384,96) 192x96。
        let width = 1280u32;
        let height = 720u32;
        let mut rgb = Vec::new();
        rgb.extend(std::iter::repeat_n(page, (width * height) as usize).flatten());
        assert!(fill_round_device(
            &mut rgb, width, height, 384, 96, 192, 96, 16.00032, fill, None,
        ));
        let at = |x: i32, y: i32| -> [u8; 3] {
            let i = (y as usize * width as usize + x as usize) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(384, 144), [0, 170, 0], "left mid");
        assert_eq!(at(575, 144), [0, 170, 0], "right mid");
        assert_eq!(at(383, 144), page, "outside left");
        assert_eq!(at(576, 144), page, "outside right");
    }

    #[test]
    fn linear_srgb_tint_matches_official_medium_style2_bands() {
        // 官方 3x2 多样本（默认 Office accent1 与 accent1=FF0000）实心区内像素。
        let office = [0x4F, 0x81, 0xBD];
        assert_eq!(tint_toward_white_linear_srgb(office, 0.60), [208, 216, 232]);
        assert_eq!(tint_toward_white_linear_srgb(office, 0.80), [233, 237, 244]);
        let red = [0xFF, 0x00, 0x00];
        assert_eq!(tint_toward_white_linear_srgb(red, 0.60), [255, 203, 203]);
        assert_eq!(tint_toward_white_linear_srgb(red, 0.80), [255, 231, 231]);
    }

    #[test]
    fn medium_style2_cell_fill_uses_header_then_body_relative_bands() {
        let accent = [0x4F, 0x81, 0xBD];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let off = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(off, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(off, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: false,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(no_band, Some(accent), 0, 1, 3, 3),
            None
        );
        assert_eq!(
            medium_style2_cell_fill(None, Some(accent), 0, 1, 3, 3),
            None
        );
        let first_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(first_col, Some(accent), 1, 0, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(first_col, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        let last_row = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: true,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(last_row, Some(accent), 2, 1, 3, 3),
            Some(accent)
        );
        let last_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: true,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(last_col, Some(accent), 1, 2, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(last_col, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 2, 2, 3, 3),
            Some([208, 216, 232])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 2, 3, 3),
            Some([208, 216, 232])
        );
    }

    #[test]
    fn medium_style1_cell_fill_uses_slot_header_and_80_white_bands() {
        let accent = [79, 129, 189];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
        let first_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: true,
            band_col: false,
        });
        // firstCol / lastRow / lastCol do not recolor cells.
        assert_eq!(
            medium_style1_cell_fill(first_col, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(first_col, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(no_first, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(no_first, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(no_band, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
    }

    #[test]
    fn medium_style4_cell_fill_uses_80_header_and_60_80_bands_for_row_and_flag_variants() {
        let accent = [79, 129, 189];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 2, 1, 3, 3),
            Some([208, 216, 232])
        );
        let both_off = Some(MediumStyle2Look {
            first_row: false,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(both_off, Some(accent), 0, 0, 3, 3),
            Some([233, 237, 244])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 0, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 2, 3, 3),
            Some([208, 216, 232])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_first_both = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
    }

    #[test]
    fn builtin_table_grid_style_id_is_the_ms_oe376_guid() {
        assert!(is_builtin_table_grid_style(
            "{5940675A-B579-460E-94D1-54222C63F5DA}"
        ));
        assert!(is_builtin_table_grid_style(
            "{5940675a-b579-460e-94d1-54222c63f5da}"
        ));
        assert!(!is_builtin_table_grid_style(
            "{2D5ABB26-0587-4C30-8999-92F81FD0307C}"
        ));
        assert!(!is_builtin_table_grid_style(
            "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"
        ));
    }

    #[test]
    fn dark_style2_base_cell_fill_uses_dk1_header_and_60_80_bands() {
        let colors = Some(DarkStyle2Colors {
            header: [0, 0, 0],
            body: [0, 0, 0],
            bar: [0, 0, 0],
        });
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: true,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(on, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(on, colors, 1, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(on, colors, 2, 1, 3, 3),
            Some([231, 231, 231])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 1, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(no_band, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            dark_style2_cell_fill(both, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 1, 1, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 2, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 2, 1, 3, 3),
            Some([231, 231, 231])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(no_first, colors, 0, 1, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(no_first, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let accent = Some(DarkStyle2Colors {
            header: [192, 80, 77],
            body: [79, 129, 189],
            bar: [0, 0, 0],
        });
        assert_eq!(
            dark_style2_cell_fill(on, accent, 0, 1, 3, 3),
            Some([192, 80, 77])
        );
        assert_eq!(
            dark_style2_cell_fill(on, accent, 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            dark_style2_cell_fill(on, accent, 2, 1, 3, 3),
            Some([233, 237, 244])
        );
    }

    #[test]
    fn dark_style2_scheme_maps_base_and_dual_slot_accents() {
        assert_eq!(
            dark_style2_scheme("{5202B0CA-FC54-4496-8BCA-5EF66A818D29}"),
            Some(("dk1", "dk1"))
        );
        assert_eq!(
            dark_style2_scheme("{0660B408-B3CF-4A94-85FC-2B1E0A45F4A2}"),
            Some(("accent2", "accent1"))
        );
        assert_eq!(
            dark_style2_scheme("{91EBBBCC-DAD2-459C-BE2E-F6DE35CF9A28}"),
            Some(("accent4", "accent3"))
        );
        assert_eq!(
            dark_style2_scheme("{46F890A9-2807-4EBB-B81D-B2AA78EC7F39}"),
            Some(("accent6", "accent5"))
        );
        assert_eq!(
            dark_style2_scheme("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"),
            None
        );
    }
}
