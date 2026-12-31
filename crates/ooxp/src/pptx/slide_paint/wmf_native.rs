/// 非负 EMU 边按 `floor(v + 0.5)` 落到设备像素。
#[cfg(any(windows, test))]
fn wmf_edge_floor_half(emu: i64, page_emu: i64, page_px: u32) -> Option<i32> {
    if emu < 0 || page_emu <= 0 || page_px == 0 {
        return None;
    }
    let page = i128::from(page_emu);
    let scaled = i128::from(emu) * i128::from(page_px);
    i32::try_from((scaled + page / 2) / page).ok()
}

/// 四条非负边分别取整，再由末边减起边得到宽高。退化矩形不进入本路径。
#[cfg(any(windows, test))]
fn wmf_dest_box(
    (x, y, cx, cy): (i64, i64, i64, i64),
    (page_cx, page_cy): (i64, i64),
    (page_w, page_h): (u32, u32),
) -> Option<(i32, i32, u32, u32)> {
    if x < 0 || y < 0 || cx <= 0 || cy <= 0 {
        return None;
    }
    let x0 = wmf_edge_floor_half(x, page_cx, page_w)?;
    let y0 = wmf_edge_floor_half(y, page_cy, page_h)?;
    let x1 = wmf_edge_floor_half(x.checked_add(cx)?, page_cx, page_w)?;
    let y1 = wmf_edge_floor_half(y.checked_add(cy)?, page_cy, page_h)?;
    let w = x1.checked_sub(x0)?;
    let h = y1.checked_sub(y0)?;
    if w <= 0 || h <= 0 || w > MAX_PX as i32 || h > MAX_PX as i32 {
        return None;
    }
    Some((x0, y0, w as u32, h as u32))
}

#[cfg(any(windows, test))]
fn wmf_i16(bytes: &[u8], at: usize) -> Option<i16> {
    bytes
        .get(at..at + 2)?
        .try_into()
        .ok()
        .map(i16::from_le_bytes)
}

#[cfg(any(windows, test))]
fn wmf_u16(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at + 2)?
        .try_into()
        .ok()
        .map(u16::from_le_bytes)
}

#[cfg(any(windows, test))]
fn wmf_i32(bytes: &[u8], at: usize) -> Option<i32> {
    bytes
        .get(at..at + 4)?
        .try_into()
        .ok()
        .map(i32::from_le_bytes)
}

/// 可放置 WMF 的 Aldus 框。非放置或退化框不进入本路径。
#[cfg(any(windows, test))]
fn parse_placeable_wmf(bytes: &[u8]) -> Option<(i16, i16, i16, i16, u16)> {
    if bytes.len() < 22 || !bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        return None;
    }
    let left = wmf_i16(bytes, 6)?;
    let top = wmf_i16(bytes, 8)?;
    let right = wmf_i16(bytes, 10)?;
    let bottom = wmf_i16(bytes, 12)?;
    let inch = wmf_u16(bytes, 14)?;
    if inch == 0 || right <= left || bottom <= top {
        return None;
    }
    Some((left, top, right, bottom, inch))
}

/// 0.01 毫米物理量，按最近整数对应 placeable 单位。
#[cfg(any(windows, test))]
fn placeable_himetric(units: i16, inch: u16) -> Option<i32> {
    if inch == 0 {
        return None;
    }
    let value = (f64::from(units) * 2540.0 / f64::from(inch)).round();
    if !value.is_finite() || value < f64::from(i32::MIN) || value > f64::from(i32::MAX) {
        return None;
    }
    Some(value as i32)
}

#[cfg(any(windows, test))]
struct EmfHeader {
    bounds: [i32; 4],
    frame: [i32; 4],
    device: [i32; 2],
}

#[cfg(any(windows, test))]
fn parse_emf_header(bytes: &[u8]) -> Option<EmfHeader> {
    if bytes.len() < 88 {
        return None;
    }
    if wmf_i32(bytes, 0)? != 1 {
        return None;
    }
    if wmf_i32(bytes, 40)? != 0x464D_4520 {
        return None;
    }
    Some(EmfHeader {
        bounds: [
            wmf_i32(bytes, 8)?,
            wmf_i32(bytes, 12)?,
            wmf_i32(bytes, 16)?,
            wmf_i32(bytes, 20)?,
        ],
        frame: [
            wmf_i32(bytes, 24)?,
            wmf_i32(bytes, 28)?,
            wmf_i32(bytes, 32)?,
            wmf_i32(bytes, 36)?,
        ],
        device: [wmf_i32(bytes, 72)?, wmf_i32(bytes, 76)?],
    })
}

/// 已识别的失败形态：设备边界铺满转换结果自己记下的参考设备。
/// 不用本机显示器宽高，也不看 GDI+ 成功或完整性标志。
#[cfg(any(windows, test))]
fn emf_bounds_cover_recorded_device(header: &EmfHeader) -> bool {
    let [left, top, right, bottom] = header.bounds;
    let [dev_w, dev_h] = header.device;
    dev_w > 0
        && dev_h > 0
        && left <= 0
        && top <= 0
        && right >= dev_w
        && bottom >= dev_h
}

/// 转换输出须能与源 placeable 框对应：原点按 himetric 对齐，物理框不超过源框，
/// 并且设备边界不是整块参考设备。
#[cfg(any(windows, test))]
fn converted_wmf_bounds_match(source: &[u8], converted: &[u8]) -> bool {
    let Some((left, top, right, bottom, inch)) = parse_placeable_wmf(source) else {
        return false;
    };
    if left < 0 || top < 0 {
        return false;
    }
    let Some(header) = parse_emf_header(converted) else {
        return false;
    };
    if emf_bounds_cover_recorded_device(&header) {
        return false;
    }
    let [b_left, b_top, b_right, b_bottom] = header.bounds;
    if b_right <= b_left || b_bottom <= b_top {
        return false;
    }
    let Some(origin_x) = placeable_himetric(left, inch) else {
        return false;
    };
    let Some(origin_y) = placeable_himetric(top, inch) else {
        return false;
    };
    let Some(far_x) = placeable_himetric(right, inch) else {
        return false;
    };
    let Some(far_y) = placeable_himetric(bottom, inch) else {
        return false;
    };
    let src_w = far_x.saturating_sub(origin_x);
    let src_h = far_y.saturating_sub(origin_y);
    if src_w <= 0 || src_h <= 0 {
        return false;
    }
    let [f_left, f_top, f_right, f_bottom] = header.frame;
    if f_left != origin_x || f_top != origin_y {
        return false;
    }
    let frame_w = f_right.saturating_sub(f_left);
    let frame_h = f_bottom.saturating_sub(f_top);
    frame_w > 0 && frame_h > 0 && frame_w <= src_w && frame_h <= src_h
}

#[cfg(windows)]
fn route_wmf_blip<'a>(
    pkg: &'a Package,
    slide_part: &str,
    fill: &Element,
) -> Option<&'a [u8]> {
    let blip = fill.child_by_local("blip")?;
    let rid = blip.attr_local("embed").filter(|s| !s.is_empty())?;
    let part = opc::resolve_id(pkg, slide_part, rid).ok()?;
    let bytes = pkg.get(&part).ok()?;
    parse_placeable_wmf(bytes)?;
    Some(bytes)
}

#[cfg(windows)]
fn src_rect_crops(fill: &Element) -> bool {
    let Some(rect) = fill.child_by_local("srcRect") else {
        return false;
    };
    ["l", "t", "r", "b"].iter().any(|name| {
        rect.attr(name)
            .is_some_and(|raw| raw.parse::<i64>().ok() != Some(0))
    })
}

#[cfg(windows)]
fn blip_has_draw_effects(fill: &Element) -> bool {
    fill.child_by_local("blip").is_some_and(|blip| {
        blip.element_children()
            .any(|child| child.local_name() != "extLst")
    })
}

#[cfg(windows)]
fn pic_has_effects(pic: &Element) -> bool {
    pic.child_by_local("spPr").is_some_and(|sp| {
        sp.element_children().any(|el| {
            matches!(el.local_name(), "effectLst" | "effectDag")
                && el.element_children().next().is_some()
        })
    })
}

/// 尝试把普通可放置 WMF 画进目标框。未画成返回 false。
#[allow(clippy::too_many_arguments)]
fn try_paint_native_wmf(
    pkg: &Package,
    slide_part: &str,
    pic: &Element,
    fill: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    ordinary_picture: bool,
) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (
            pkg, slide_part, pic, fill, chain, rgb, width, height, ordinary_picture,
        );
        false
    }
    #[cfg(windows)]
    {
        paint_native_wmf_windows(
            pkg, slide_part, pic, fill, chain, rgb, width, height, ordinary_picture,
        )
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn paint_native_wmf_windows(
    pkg: &Package,
    slide_part: &str,
    pic: &Element,
    fill: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    ordinary_picture: bool,
) -> bool {
    if !ordinary_picture || !chain.is_empty() {
        return false;
    }
    let Some(bytes) = route_wmf_blip(pkg, slide_part, fill) else {
        return false;
    };
    if src_rect_crops(fill)
        || fill.child_by_local("tile").is_some()
        || fill_rect_moves(fill)
        || blip_has_draw_effects(fill)
        || pic_has_effects(pic)
    {
        return false;
    }
    let Ok((flip_h, flip_v, rot)) = pic_xfrm(pic) else {
        return false;
    };
    if flip_h || flip_v || rot_is_on(rot) {
        return false;
    }
    let Some(page_emu) = slide_page_emu(pkg) else {
        return false;
    };
    let Some((dest_x, dest_y, dest_w, dest_h)) =
        wmf_dest_box(pic_box(pic, chain), page_emu, (width, height))
    else {
        return false;
    };
    let Some(converted) = convert_wmf_to_emfplus(bytes) else {
        return false;
    };
    if !converted_wmf_bounds_match(bytes, &converted) {
        return false;
    }
    // 画到目标窗当前像素上，保留下方叠放，并让边缘混色与已铺底的回放一致。
    paint_emfplus_on_slide_rgb(
        &converted, rgb, width, height, dest_x, dest_y, dest_w, dest_h,
    )
}

#[cfg(test)]
mod wmf_native_tests {
    use super::*;
    #[test]
    fn dest_edges_use_floor_half_on_non_negative_axes() {
        // 0.5 像素两侧：刚好半像素进位，略小于半像素不进位。
        assert_eq!(wmf_edge_floor_half(4_762, 914_400, 96), Some(0));
        assert_eq!(wmf_edge_floor_half(4_763, 914_400, 96), Some(1));
        let frame = (1_828_800, 914_400, 304_800, 304_800);
        let page = (12_192_000, 6_858_000);
        let boxed = wmf_dest_box(frame, page, (1280, 720)).unwrap();
        assert_eq!(boxed, (192, 96, 32, 32));
        assert_eq!(wmf_dest_box(frame, page, (1453, 818)), Some((218, 109, 36, 36)));
    }

    #[test]
    fn recorded_device_bounds_are_rejected_without_using_screen_size() {
        let mut converted = vec![0u8; 88];
        converted[0..4].copy_from_slice(&1i32.to_le_bytes());
        converted[40..44].copy_from_slice(&0x464D_4520i32.to_le_bytes());
        converted[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        converted[12..16].copy_from_slice(&(-1i32).to_le_bytes());
        converted[16..20].copy_from_slice(&800i32.to_le_bytes());
        converted[20..24].copy_from_slice(&600i32.to_le_bytes());
        converted[24..28].copy_from_slice(&0i32.to_le_bytes());
        converted[28..32].copy_from_slice(&0i32.to_le_bytes());
        converted[32..36].copy_from_slice(&100i32.to_le_bytes());
        converted[36..40].copy_from_slice(&100i32.to_le_bytes());
        converted[72..76].copy_from_slice(&800i32.to_le_bytes());
        converted[76..80].copy_from_slice(&600i32.to_le_bytes());
        let header = parse_emf_header(&converted).unwrap();
        assert!(emf_bounds_cover_recorded_device(&header));
        converted[16..20].copy_from_slice(&27i32.to_le_bytes());
        converted[20..24].copy_from_slice(&26i32.to_le_bytes());
        let header = parse_emf_header(&converted).unwrap();
        assert!(!emf_bounds_cover_recorded_device(&header));
    }

    #[cfg(windows)]
    #[test]
    fn fixture_wmf_converts_and_matches_placeable_frame() {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/pptx-raster/solid-green-32x32.wmf"),
        )
        .unwrap();
        let converted = convert_wmf_to_emfplus(&bytes).expect("fixture 应能转换");
        assert!(converted_wmf_bounds_match(&bytes, &converted));
        let rendered =
            crate::xlsx::render_emfplus_rgba(&converted, 32, 32).expect("fixture 应能绘制");
        assert_eq!(rendered.len(), 32 * 32 * 4);
    }
}
