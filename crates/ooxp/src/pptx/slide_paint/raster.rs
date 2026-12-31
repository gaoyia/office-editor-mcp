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
    if let Some((w, h, px)) = crate::raster::decode_portable_rgba(bytes) {
        return Ok(Rgba { w, h, px });
    }
    // 图元文件没有跨平台解码。Windows 仍用 GDI+；其它平台由调用方跳过该图。
    if super::wic_raster::is_emf(bytes) || super::wic_raster::is_wmf(bytes) {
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
            let source = extract_rgba(image, sx0, sy0, src_w, src_h)?;
            if image_is_opaque(&source) {
                blit_image_nearest(
                    rgb, width, height, dest_x, dest_y, dest_w, dest_h, &source, cover,
                );
            } else {
                let scaled = scale_transparent_image(&source, dest_w, dest_h);
                blit_image_window(
                    rgb, width, height, dest_x, dest_y, dest_w, dest_h, &scaled, 0, 0, cover,
                );
            }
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

/// 预乘 RGBA。只给普通透明 PNG 的 `p:pic` 使用，不能再交给直通 `over`。
#[cfg(windows)]
struct Pargb {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

/// 直通通道按 alpha 四舍五入成预乘值。不缩放时只做这一次转换。
#[cfg(any(windows, test))]
fn premul_channel(channel: u8, alpha: u8) -> u8 {
    if alpha == 255 {
        return channel;
    }
    if alpha == 0 {
        return 0;
    }
    ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8
}

/// 预乘源加上按剩余 alpha 四舍五入后的底色。透明像素不覆盖，不透明像素原样写入。
#[cfg(any(windows, test))]
fn over_premul(dst: [u8; 3], src: [u8; 4]) -> [u8; 3] {
    let alpha = src[3];
    if alpha == 255 {
        return [src[0], src[1], src[2]];
    }
    if alpha == 0 {
        return dst;
    }
    let inv = u16::from(255 - alpha);
    let mix = |premul: u8, under: u8| {
        let kept = (u16::from(under) * inv + 127) / 255;
        premul.saturating_add(kept as u8)
    };
    [
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
    ]
}

#[cfg(windows)]
fn extract_pargb_window(image: &Rgba, sx: u32, sy: u32, sw: u32, sh: u32) -> Result<Pargb, Error> {
    let Rgba { w, h, mut px } = extract_rgba(image, sx, sy, sw, sh)?;
    for [r, g, b, a] in px.as_chunks_mut::<4>().0 {
        *r = premul_channel(*r, *a);
        *g = premul_channel(*g, *a);
        *b = premul_channel(*b, *a);
    }
    Ok(Pargb { w, h, px })
}

#[cfg(windows)]
fn blit_pargb_window(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dest_x: i32,
    dest_y: i32,
    image: &Pargb,
) {
    for row in 0..image.h {
        let y = i64::from(dest_y) + i64::from(row);
        if y < 0 || y >= i64::from(height) {
            continue;
        }
        for col in 0..image.w {
            let x = i64::from(dest_x) + i64::from(col);
            if x < 0 || x >= i64::from(width) {
                continue;
            }
            let si = ((row as usize) * (image.w as usize) + col as usize) * 4;
            let src = [
                image.px[si],
                image.px[si + 1],
                image.px[si + 2],
                image.px[si + 3],
            ];
            let di = ((y as usize) * (width as usize) + x as usize) * 3;
            let dst = [rgb[di], rgb[di + 1], rgb[di + 2]];
            let mixed = over_premul(dst, src);
            rgb[di..di + 3].copy_from_slice(&mixed);
        }
    }
}

/// 普通透明 PNG 图片：保持源窗口和目标框，缩放时取 GDI+ 预乘结果再叠放。
#[cfg(windows)]
fn paint_plain_transparent_png(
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
    if dest_w == 0 || dest_h == 0 {
        return Ok(());
    }
    let win = crop_window(crop, image);
    if let Some((sx0, sy0, src_w, src_h)) = win.whole() {
        if src_w == dest_w && src_h == dest_h {
            let frame = extract_pargb_window(image, sx0, sy0, src_w, src_h)?;
            blit_pargb_window(rgb, width, height, dest_x, dest_y, &frame);
            return Ok(());
        }
        if dest_w > MAX_PX || dest_h > MAX_PX {
            return Err(unsupported());
        }
        let scaled = if sx0 == 0 && sy0 == 0 && src_w == image.w && src_h == image.h {
            scale_device_pargb(&image.px, image.w, image.h, dest_w, dest_h)
        } else {
            scale_device_pargb_window(
                &image.px, image.w, image.h, sx0, sy0, src_w, src_h, dest_x, dest_y, dest_w, dest_h,
            )
        };
        let Some(px) = scaled else {
            return Err(unsupported());
        };
        let frame = Pargb {
            w: dest_w,
            h: dest_h,
            px,
        };
        blit_pargb_window(rgb, width, height, dest_x, dest_y, &frame);
        return Ok(());
    }
    if dest_w > MAX_PX || dest_h > MAX_PX || win.w <= 0.0 || win.h <= 0.0 {
        return Err(unsupported());
    }
    let Some(px) = scale_device_pargb_window_f(
        &image.px, image.w, image.h, win.x, win.y, win.w, win.h, dest_x, dest_y, dest_w, dest_h,
    ) else {
        return Err(unsupported());
    };
    let frame = Pargb {
        w: dest_w,
        h: dest_h,
        px,
    };
    blit_pargb_window(rgb, width, height, dest_x, dest_y, &frame);
    Ok(())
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

/// 非负 EMU 边界按 `floor(v + 0.5)` 量化到设备像素，不让浮点误差改变半值结果。
#[cfg(windows)]
fn emu_edge_floor_half(emu: i64, dpi: RenderDpi) -> Option<i32> {
    if emu < 0 {
        return None;
    }
    let px = (i128::from(emu) * i128::from(dpi.get() as u32) + 457_200) / 914_400;
    i32::try_from(px).ok().filter(|&px| px <= 100_000)
}

/// 页面某一轴的 EMU 在请求 DPI 下是否正好落在整数设备像素上。
#[cfg(windows)]
fn emu_axis_exact_px(emu: i64, dpi: RenderDpi, px: u32) -> bool {
    if emu <= 0 {
        return false;
    }
    i128::from(emu) * i128::from(dpi.get() as u32) == i128::from(px) * 914_400
}

/// Device box from EMU origin+extent with independent edge rounding.
/// Official Slide.Export master full-bleed pic (ff45 @96): off=3175 ext=12185015
/// → round(x)=0, round(x+cx)=1280, span=1280; round(cx) alone was 1279 and left x=1279.
fn emu_box_px(x: i64, y: i64, cx: i64, cy: i64, dpi: RenderDpi) -> (i32, i32, i32, i32) {
    let x0 = emu_px(x, dpi);
    let y0 = emu_px(y, dpi);
    let x1 = emu_px(x.saturating_add(cx), dpi);
    let y1 = emu_px(y.saturating_add(cy), dpi);
    (x0, y0, x1 - x0, y1 - y0)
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
