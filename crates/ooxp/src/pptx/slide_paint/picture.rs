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
    Ok(load_blip_media(pkg, slide_part, fill, dpi)?.map(|loaded| loaded.image))
}

struct LoadedBlip {
    image: Rgba,
    #[cfg(windows)]
    plain_png: bool,
}

fn load_blip_media(
    pkg: &Package,
    slide_part: &str,
    fill: &Element,
    dpi: RenderDpi,
) -> Result<Option<LoadedBlip>, Error> {
    let Some(blip) = fill.child_by_local("blip") else {
        return Err(unsupported());
    };
    let Some(rid) = blip.attr_local("embed").filter(|s| !s.is_empty()) else {
        return Err(unsupported());
    };
    let part = opc::resolve_id(pkg, slide_part, rid)?;
    let bytes = pkg.get(&part)?;
    #[cfg(windows)]
    let plain_png = bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && blip.element_children().all(|child| child.local_name() == "extLst");
    // 无法解码时跳过整张图；能解码时，未知 blip 色变换只跳过该步骤。
    let mut image = match decode_raster(bytes) {
        Ok(image) => image,
        Err(_) => return Ok(None),
    };
    apply_blip_effects(pkg, slide_part, &mut image, blip, dpi)?;
    Ok(Some(LoadedBlip {
        image,
        #[cfg(windows)]
        plain_png,
    }))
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
    #[cfg_attr(not(windows), allow(unused_variables))] ordinary_picture: bool,
) -> Result<(), Error> {
    let Some(fill) = pic.child_by_local("blipFill") else {
        return Err(unsupported());
    };
    // 普通可放置 WMF 先走内存 EMF+ 路径；失败则继续原来的解码缩放，不丢图。
    if try_paint_native_wmf(
        pkg,
        slide_part,
        pic,
        fill,
        chain,
        rgb,
        width,
        height,
        ordinary_picture,
    ) {
        return Ok(());
    }
    let Some(loaded) = load_blip_media(pkg, slide_part, fill, dpi)? else {
        return Ok(());
    };
    let image = loaded.image;
    let (x, y, cx, cy) = pic_box(pic, chain);
    let (dest_x, dest_y, dest_w_i, dest_h_i) = emu_box_px(x, y, cx, cy, dpi);
    if dest_w_i <= 0 || dest_h_i <= 0 {
        return Err(unsupported());
    }
    let dest_w = dest_w_i as u32;
    let dest_h = dest_h_i as u32;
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
        // 只处理本页未编组、未变换的普通透明 PNG，不改变组合的中间栅格。
        #[cfg(windows)]
        if ordinary_picture && chain.is_empty() && !moved && loaded.plain_png
            && !image_is_opaque(&image)
        {
            let effects_empty = match pic.child_by_local("spPr") {
                Some(sp_pr) => parse_shape_effects(pkg, slide_part, sp_pr)
                    .map(|effects| effects.is_empty())
                    .unwrap_or(false),
                None => true,
            };
            if effects_empty {
                paint_plain_transparent_png(
                    rgb, width, height, dest_x, dest_y, dest_w, dest_h, &image, crop,
                )?;
                return Ok(());
            }
        }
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
        if image_is_opaque(&source) {
            Ok(raster_nearest(&source, dest_w, dest_h))
        } else {
            Ok(scale_transparent_image(&source, dest_w, dest_h))
        }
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
    let premultiply = cfg!(not(windows)) && src.as_chunks::<4>().0.iter().any(|p| p[3] != 255);
    for y in 0..out_h {
        for x in 0..out_w {
            let dx = f64::from(x) + 0.5 - ocx;
            let dy = f64::from(y) + 0.5 - ocy;
            let sx = cx + dx * icos - dy * isin - 0.5;
            let sy = cy + dx * isin + dy * icos - 0.5;
            let pix = sample_image_bilinear(src, width, height, sx, sy, premultiply);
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
    sample_image_bilinear(src, width, height, x, y, false)
}

fn sample_image_bilinear(
    src: &[u8],
    width: u32,
    height: u32,
    x: f64,
    y: f64,
    premultiply: bool,
) -> [u8; 4] {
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
    if premultiply {
        let samples = [
            (p00, (1.0 - fx) * (1.0 - fy)),
            (p10, fx * (1.0 - fy)),
            (p01, (1.0 - fx) * fy),
            (p11, fx * fy),
        ];
        let mut alpha = 0.0;
        let mut color = [0.0; 3];
        for (pixel, weight) in samples {
            let weighted_alpha = f64::from(pixel[3]) * weight;
            alpha += weighted_alpha;
            for k in 0..3 {
                color[k] += f64::from(pixel[k]) * weighted_alpha;
            }
        }
        let a = alpha.round() as u8;
        if a == 0 {
            return [0; 4];
        }
        return [
            (color[0] / alpha).round() as u8,
            (color[1] / alpha).round() as u8,
            (color[2] / alpha).round() as u8,
            a,
        ];
    }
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

// 调用前已经取出整像素裁剪窗口。限制采样中心，避免边缘混入裁掉的颜色或窗外透明像素。
fn scale_transparent_image(image: &Rgba, dest_w: u32, dest_h: u32) -> Rgba {
    let mut px = vec![0u8; dest_w as usize * dest_h as usize * 4];
    let source_center = |i: u32, src: u32, dst: u32| {
        ((f64::from(i) + 0.5) * f64::from(src) / f64::from(dst) - 0.5)
            .clamp(0.0, f64::from(src.saturating_sub(1)))
    };
    for (row, line) in px.chunks_exact_mut((dest_w as usize * 4).max(1)).enumerate() {
        let sy = source_center(row as u32, image.h, dest_h);
        for (col, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let sx = source_center(col as u32, image.w, dest_w);
            *out = sample_image_bilinear(&image.px, image.w, image.h, sx, sy, true);
        }
    }
    Rgba {
        w: dest_w,
        h: dest_h,
        px,
    }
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

