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
    hatch_scale: Option<u32>,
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
            if let Some(patt_fill) = pr.child_by_local("pattFill") {
                if pr
                    .attr("shadeToTitle")
                    .is_some_and(|val| val == "1" || val.eq_ignore_ascii_case("true"))
                {
                    fill(rgb, WHITE);
                    return Ok(());
                }
                if let Ok(patt) = parse_patt_fill(pkg, part, patt_fill) {
                    if pr.element_children().all(|child| {
                        child.local_name() == "pattFill"
                            || (child.local_name() == "effectLst"
                                && child.element_children().next().is_none())
                    }) && paint_page_hatch(
                        rgb, width, height, [0, 0, i64::from(width), i64::from(height)], patt_fill,
                        patt, hatch_scale,
                    ) {
                        return Ok(());
                    }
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
        if let Some(reference) = bg.child_by_local("bgRef") {
            if paint_bg_ref_style(
                pkg,
                part,
                theme_part.as_deref(),
                reference,
                map,
                theme,
                rgb,
                width,
                height,
                dpi,
            ) {
                return Ok(());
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

/// 只画没有旋转、没有裁剪、拉伸铺满或基本平铺、全部不透明的嵌入 PNG，或各平台同样条件的 JPEG / GIF / BMP / TIFF / WebP，以及 Windows 上的 EMF / WMF。其余页底图返回 false，由调用方铺白。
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
    // 允许缩小：官方页底 stretch 会把大于画布的不透明 PNG 压到 sldSz。
    // 原先拒绝 image.w|h > 画布时，本页 bg 铺白，母版全页 pic（EMU 换算常为 1279px）
    // 盖住后右侧露 1 列白边（ff45 @96dpi x=1279）。
    // 放大、缩小、1:1 都走已验收的公开 GDI+ 路径（HighQualityBicubic、TileFlipXY、Half），
    // 不走 insertPicture 的逐字节拷贝。不把 t93u 扩到页底。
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


/// Theme background styles referenced by `p:bgRef` can be a picture or a
/// gradient whose colors are `phClr`, the color written on the reference.
fn paint_bg_ref_style(
    pkg: &Package,
    part: &str,
    theme_part: Option<&str>,
    reference: &Element,
    map: Option<&Element>,
    theme: Option<&Element>,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> bool {
    let Some(theme) = theme else {
        return false;
    };
    let Some(idx) = reference.attr("idx").and_then(|raw| raw.parse::<u32>().ok()) else {
        return false;
    };
    if idx == 0 || idx == 1000 {
        return false;
    }
    let Some(style) = fill_style(theme, idx) else {
        return false;
    };
    let Some(ph) = only_child(reference) else {
        return false;
    };
    let Some(ph_rgb) = plain_color(ph, map, Some(theme)) else {
        return false;
    };
    let mut style = style.clone();
    replace_ph_clr(&mut style, ph_rgb);
    if style.local_name() == "blipFill" {
        let Some(theme_part) = theme_part else {
            return false;
        };
        return paint_opaque_page_blip(pkg, theme_part, &style, rgb, width, height, dpi);
    }
    if style.local_name() == "gradFill" {
        let Some(grad) = linear_gradient_el(pkg, part, &style) else {
            return false;
        };
        if grad_is_translucent(&grad) {
            return false;
        }
        fill_gradient(rgb, width, height, 0, 0, width as i32, height as i32, grad);
        return true;
    }
    false
}

fn replace_ph_clr(el: &mut Element, rgb: [u8; 3]) {
    if el.local_name() == "schemeClr" && el.attr("val") == Some("phClr") {
        let prefix = el.name.split_once(':').map(|(p, _)| p.to_string());
        el.name = match prefix {
            Some(prefix) => format!("{prefix}:srgbClr"),
            None => "srgbClr".to_string(),
        };
        el.set_attr("val", format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
    }
    for child in el.element_children_mut() {
        replace_ph_clr(child, rgb);
    }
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

