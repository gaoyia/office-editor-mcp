//! Windows 上用 GDI+ 的 AntiAliasGridFit 画图表文字。图里没写字体时用「等线」。

#[cfg(windows)]
mod win {

    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GlyphMetrics {
        black_box_x: u32,
        black_box_y: u32,
        glyph_origin_x: i32,
        glyph_origin_y: i32,
        cell_inc_x: i16,
        cell_inc_y: i16,
    }

    #[repr(C)]
    struct Fixed {
        fract: u16,
        value: i16,
    }

    #[repr(C)]
    struct TextMetric {
        height: i32,
        ascent: i32,
        descent: i32,
        internal_leading: i32,
        external_leading: i32,
        ave_char_width: i32,
        max_char_width: i32,
        weight: i32,
        overhang: i32,
        digitized_aspect_x: i32,
        digitized_aspect_y: i32,
        first_char: u16,
        last_char: u16,
        default_char: u16,
        break_char: u16,
        italic: u8,
        underlined: u8,
        struck_out: u8,
        pitch_and_family: u8,
        charset: u8,
        _pad: [u8; 3],
    }

    #[repr(C)]
    struct Mat2 {
        e_m11: Fixed,
        e_m12: Fixed,
        e_m21: Fixed,
        e_m22: Fixed,
    }

    /// GDI KERNINGPAIR: device-unit pair adjustment for the selected HFONT.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KerningPair {
        w_first: u16,
        w_second: u16,
        i_kern_amount: i32,
    }

    const GGO_GRAY8_BITMAP: u32 = 6;
    const GGO_GLYPH_INDEX: u32 = 0x80;
    const GDI_ERROR: u32 = 0xFFFF_FFFF;
    const ANTIALIASED_QUALITY: u32 = 4;
    const FW_NORMAL: i32 = 400;
    const FW_BOLD: i32 = 700;
    const FACES: [&str; 5] = ["等线", "DengXian", "微软雅黑", "Microsoft YaHei", "Calibri"];

    const FR_PRIVATE: u32 = 0x10;

    #[link(name = "gdi32")]
    extern "system" {
        fn AddFontResourceExW(name: *const u16, fl: u32, res: *mut c_void) -> i32;
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn GetTextFaceW(hdc: *mut c_void, count: i32, face: *mut u16) -> i32;
        fn GetFontData(
            hdc: *mut c_void,
            table: u32,
            offset: u32,
            buffer: *mut u8,
            size: u32,
        ) -> u32;
        fn GetTextMetricsW(hdc: *mut c_void, metric: *mut TextMetric) -> i32;
        fn GetOutlineTextMetricsW(hdc: *mut c_void, size: u32, metrics: *mut u8) -> u32;
        fn GetGlyphIndicesW(
            hdc: *mut c_void,
            lpstr: *const u16,
            c: i32,
            pgi: *mut u16,
            fl: u32,
        ) -> u32;
        fn CreateFontW(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike_out: u32,
            char_set: u32,
            out_precision: u32,
            clip_precision: u32,
            quality: u32,
            pitch_and_family: u32,
            face: *const u16,
        ) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        fn DeleteObject(obj: *mut c_void) -> i32;
        fn GetGlyphOutlineW(
            hdc: *mut c_void,
            u_char: u32,
            format: u32,
            metrics: *mut GlyphMetrics,
            buf_size: u32,
            buffer: *mut c_void,
            mat: *const Mat2,
        ) -> u32;
        fn GetKerningPairsW(hdc: *mut c_void, n_pairs: u32, pairs: *mut KerningPair) -> u32;
        fn GetEnhMetaFileBits(emf: *mut c_void, bytes: u32, buf: *mut u8) -> u32;
        fn DeleteEnhMetaFile(emf: *mut c_void) -> i32;
    }

    fn load_kern_pairs(dc: *mut c_void) -> HashMap<(u16, u16), i32> {
        let n = unsafe { GetKerningPairsW(dc, 0, std::ptr::null_mut()) };
        if n == 0 {
            return HashMap::new();
        }
        let mut buf = vec![
            KerningPair {
                w_first: 0,
                w_second: 0,
                i_kern_amount: 0,
            };
            n as usize
        ];
        let got = unsafe { GetKerningPairsW(dc, n, buf.as_mut_ptr()) };
        let mut map = HashMap::with_capacity(got as usize);
        for pair in buf.into_iter().take(got as usize) {
            map.insert((pair.w_first, pair.w_second), pair.i_kern_amount);
        }
        map
    }

    pub struct Face {
        dc: *mut c_void,
        font: *mut c_void,
        name: String,
        bold: bool,
        italic: bool,
        pt: f32,
        dpi: f32,
        /// Official Word Export pair-kern amounts from GetKerningPairs (device px).
        kern_pairs: HashMap<(u16, u16), i32>,
    }

    impl Drop for Face {
        fn drop(&mut self) {
            unsafe {
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
                if !self.dc.is_null() {
                    DeleteDC(self.dc);
                }
            }
        }
    }

    /// When GDI cannot open "MS Mincho" by family name (common for Windows cloud
    /// fonts), locate the system CloudFonts copy under LOCALAPPDATA and register
    /// it process-privately with AddFontResourceExW(FR_PRIVATE). Keeps the
    /// registration for the process lifetime so later CreateFontW / gray8 paint
    /// by name also resolve. Does not copy or ship any font file.
    pub fn ensure_ms_mincho_cloud_font() -> bool {
        static DONE: OnceLock<bool> = OnceLock::new();
        *DONE.get_or_init(register_ms_mincho_cloud_font)
    }

    fn register_ms_mincho_cloud_font() -> bool {
        if let Some(path) = find_ms_mincho_cloud_font_file() {
            let mut wide: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
            wide.push(0);
            let n = unsafe { AddFontResourceExW(wide.as_ptr(), FR_PRIVATE, std::ptr::null_mut()) };
            n > 0
        } else {
            false
        }
    }

    fn find_ms_mincho_cloud_font_file() -> Option<std::path::PathBuf> {
        let local = std::env::var_os("LOCALAPPDATA")?;
        let cache = std::path::PathBuf::from(local)
            .join("Microsoft")
            .join("FontCache");
        let entries = std::fs::read_dir(&cache).ok()?;
        // FontCache/<ver>/CloudFonts/MS Mincho/*.ttf — do not hard-code the
        // numeric cloud filename; confirm the name table says MS Mincho.
        for ver in entries.flatten() {
            let dir = ver.path().join("CloudFonts").join("MS Mincho");
            if !dir.is_dir() {
                continue;
            }
            let Ok(files) = std::fs::read_dir(&dir) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| {
                        e.eq_ignore_ascii_case("ttf")
                            || e.eq_ignore_ascii_case("otf")
                            || e.eq_ignore_ascii_case("ttc")
                    })
                    .unwrap_or(false);
                if !ext {
                    continue;
                }
                if ttf_name_is_ms_mincho(&path) {
                    return Some(path);
                }
            }
        }
        None
    }

    fn ttf_name_is_ms_mincho(path: &std::path::Path) -> bool {
        let Ok(data) = std::fs::read(path) else {
            return false;
        };
        for name in ttf_family_names(&data) {
            let low = name.to_ascii_lowercase();
            if low == "ms mincho" || low == "ms-mincho" || name.contains("明朝") {
                return true;
            }
        }
        false
    }

    /// Read OpenType name IDs 1/4/6 (family / full / PostScript).
    fn ttf_family_names(data: &[u8]) -> Vec<String> {
        if data.len() < 12 {
            return Vec::new();
        }
        let magic = &data[0..4];
        if magic == b"ttcf" && data.len() >= 16 {
            let off = u32::from_be_bytes([data[12], data[13], data[14], data[15]]) as usize;
            if off + 12 <= data.len() {
                return ttf_family_names_sfnt(&data[off..]);
            }
            return Vec::new();
        }
        if magic != &[0u8, 1, 0, 0][..] && magic != b"OTTO" && magic != b"true" && magic != b"typ1"
        {
            return Vec::new();
        }
        ttf_family_names_sfnt(data)
    }

    fn ttf_family_names_sfnt(data: &[u8]) -> Vec<String> {
        if data.len() < 12 {
            return Vec::new();
        }
        let ntables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let mut name_off = None;
        let mut name_len = 0usize;
        for i in 0..ntables {
            let o = 12 + i * 16;
            if o + 16 > data.len() {
                break;
            }
            if &data[o..o + 4] == b"name" {
                name_off =
                    Some(
                        u32::from_be_bytes([data[o + 8], data[o + 9], data[o + 10], data[o + 11]])
                            as usize,
                    );
                name_len =
                    u32::from_be_bytes([data[o + 12], data[o + 13], data[o + 14], data[o + 15]])
                        as usize;
                break;
            }
        }
        let Some(off) = name_off else {
            return Vec::new();
        };
        if off + name_len > data.len() || name_len < 6 {
            return Vec::new();
        }
        name_table_family_names(&data[off..off + name_len])
    }

    /// 解析已经定位好的 `name` 表。文件目录和 `GetFontData` 共用这一段。
    fn name_table_family_names(blob: &[u8]) -> Vec<String> {
        if blob.len() < 6 {
            return Vec::new();
        }
        let count = u16::from_be_bytes([blob[2], blob[3]]) as usize;
        let string_offset = u16::from_be_bytes([blob[4], blob[5]]) as usize;
        let mut out = Vec::new();
        for i in 0..count {
            let e = 6 + i * 12;
            if e + 12 > blob.len() {
                break;
            }
            let platform = u16::from_be_bytes([blob[e], blob[e + 1]]);
            let name_id = u16::from_be_bytes([blob[e + 6], blob[e + 7]]);
            if name_id != 1 && name_id != 4 && name_id != 6 {
                continue;
            }
            let length = u16::from_be_bytes([blob[e + 8], blob[e + 9]]) as usize;
            let offset = u16::from_be_bytes([blob[e + 10], blob[e + 11]]) as usize;
            let start = string_offset + offset;
            let end = start + length;
            if end > blob.len() {
                continue;
            }
            let raw = &blob[start..end];
            let s = if platform == 3 {
                let mut u16s = Vec::with_capacity(raw.len() / 2);
                let mut j = 0;
                while j + 1 < raw.len() {
                    u16s.push(u16::from_be_bytes([raw[j], raw[j + 1]]));
                    j += 2;
                }
                String::from_utf16_lossy(&u16s)
            } else if platform == 1 {
                String::from_utf8_lossy(raw).into_owned()
            } else {
                continue;
            };
            if !s.is_empty() {
                out.push(s);
            }
        }
        out
    }

    impl Face {
        /// 按顺序找本机有的字体。图里没写字体时，Excel 16.0 用「等线」。
        pub fn open(px: f32, bold: bool) -> Option<Self> {
            Self::open_dpi(px, bold, 96.0)
        }

        pub fn open_dpi(px: f32, bold: bool, dpi: f64) -> Option<Self> {
            let pt = (f64::from(px) * 72.0 / dpi) as f32;
            for name in FACES {
                let Some(mut face) = Self::new(px, bold, false, name, pt, dpi) else {
                    continue;
                };
                let actual = face.text_face();
                if actual == name || name == "Calibri" {
                    face.name = actual;
                    return Some(face);
                }
            }
            None
        }

        /// 按形状上写的字体名打开。找不到就退回图表那套默认字体。
        pub fn open_named(px: f32, bold: bool, name: &str) -> Option<Self> {
            let pt = (f64::from(px) * 72.0 / 96.0) as f32;
            if !name.is_empty() && !name.starts_with('+') {
                if let Some(mut face) = Self::new(px, bold, false, name, pt, 96.0) {
                    face.name = face.text_face();
                    if !face.name.is_empty() {
                        return Some(face);
                    }
                }
            }
            Self::open(px, bold)
        }

        /// 单元格文字。斜体只走这一条，图表字仍不加斜。
        pub fn open_cell(px: f32, bold: bool, italic: bool, name: &str) -> Option<Self> {
            Self::open_cell_dpi(px, bold, italic, name, 96.0)
        }

        /// 与 `open_cell` 相同，但按导出 DPI 把像素字号换回磅值。
        pub fn open_cell_dpi(
            px: f32,
            bold: bool,
            italic: bool,
            name: &str,
            dpi: f64,
        ) -> Option<Self> {
            let pt = (f64::from(px) * 72.0 / dpi) as f32;
            if !name.is_empty() && !name.starts_with('+') {
                if let Some(mut face) = Self::new(px, bold, italic, name, pt, dpi) {
                    face.name = face.text_face();
                    if !face.name.is_empty() {
                        return Some(face);
                    }
                }
            }
            Self::new(px, bold, italic, "Calibri", pt, dpi).map(|mut face| {
                face.name = face.text_face();
                face
            })
        }

        /// `px` 是 96 dpi 下的像素字号。负高度让 GDI 按字符高度而不是单元格高度来建。
        fn new(px: f32, bold: bool, italic: bool, name: &str, pt: f32, dpi: f64) -> Option<Self> {
            let height = -(px.round() as i32);
            if height == 0 {
                return None;
            }
            let mut face: Vec<u16> = name.encode_utf16().collect();
            face.push(0);
            unsafe {
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                let font = CreateFontW(
                    height,
                    0,
                    0,
                    0,
                    if bold { FW_BOLD } else { FW_NORMAL },
                    u32::from(italic),
                    0,
                    0,
                    0,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    face.as_ptr(),
                );
                if font.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                SelectObject(dc, font);
                let kern_pairs = load_kern_pairs(dc);
                Some(Self {
                    dc,
                    font,
                    name: name.to_string(),
                    bold,
                    italic,
                    pt,
                    dpi: dpi as f32,
                    kern_pairs,
                })
            }
        }

        fn text_face(&self) -> String {
            let mut buf = vec![0u16; 64];
            let n = unsafe { GetTextFaceW(self.dc, buf.len() as i32, buf.as_mut_ptr()) };
            if n <= 1 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..n as usize - 1])
        }

        pub fn family_name(&self) -> &str {
            &self.name
        }

        pub fn width(&self, text: &str) -> f64 {
            text.chars().map(|ch| self.advance(ch)).sum()
        }

        /// GDI+ 默认排版宽度。比字形前进宽度多出防裁切的边，幻灯片图例用它留空。
        pub fn layout_width(&self, text: &str) -> f64 {
            self.measure_layout(text)
                .unwrap_or_else(|| self.width(text))
        }

        /// GenericTypographic + 与 draw 相同的 STRING_FORMAT_TYPO 测宽。
        /// 用于 Word 拉丁换行决策：逐字 GetGlyphOutline 前进宽之和偏大，会过早断行。
        pub fn typo_width(&self, text: &str) -> f64 {
            self.measure_typo(text).unwrap_or_else(|| self.width(text))
        }

        /// Official Word Export (t546u k3): when w:kern threshold is active
        /// (1..=sz), pair advances use GetKerningPairs device amounts.
        pub fn kern_pair_px(&self, a: char, b: char) -> f64 {
            let Ok(a) = u16::try_from(a as u32) else {
                return 0.0;
            };
            let Ok(b) = u16::try_from(b as u32) else {
                return 0.0;
            };
            f64::from(*self.kern_pairs.get(&(a, b)).unwrap_or(&0))
        }

        /// Sum of GetKerningPairs adjustments across consecutive chars.
        pub fn kern_adjust_px(&self, text: &str) -> f64 {
            let mut chars = text.chars();
            let Some(mut prev) = chars.next() else {
                return 0.0;
            };
            let mut acc = 0.0;
            for ch in chars {
                acc += self.kern_pair_px(prev, ch);
                prev = ch;
            }
            acc
        }

        /// typo_width plus official pair-kern adjustments.
        pub fn typo_width_kerned(&self, text: &str) -> f64 {
            self.typo_width(text) + self.kern_adjust_px(text)
        }

        /// Tight ink extents of `text` relative to the typo baseline, in pixels:
        /// (above, below). Uses GetGlyphOutline black boxes. Spaces contribute nothing.
        pub fn typo_ink_vertical(&self, text: &str) -> (f64, f64) {
            let mut above = 0.0;
            let mut below = 0.0;
            for ch in text.chars() {
                let Some(m) = self.metrics(ch) else {
                    continue;
                };
                if m.black_box_x == 0 || m.black_box_y == 0 {
                    continue;
                }
                let top = f64::from(m.glyph_origin_y);
                let bot = f64::from(m.black_box_y as i32) - f64::from(m.glyph_origin_y);
                if top > above {
                    above = top;
                }
                if bot > below {
                    below = bot;
                }
            }
            (above.max(0.0), below.max(0.0))
        }

        /// Signed distance from typo baseline to the glyph ink bottom, in pixels.
        /// Positive = below the baseline; negative = ink ends above the baseline.
        /// Uses GetGlyphOutline black box (same source as typo_ink_vertical).
        pub fn typo_ink_bottom_from_baseline(&self, ch: char) -> Option<f64> {
            let m = self.metrics(ch)?;
            if m.black_box_x == 0 || m.black_box_y == 0 {
                return None;
            }
            Some(f64::from(m.black_box_y as i32) - f64::from(m.glyph_origin_y))
        }

        /// Horizontal ink-center of `ch` relative to the typo origin, in pixels.
        /// None when the glyph has no ink.
        pub fn typo_ink_center_x(&self, ch: char) -> Option<f64> {
            let m = self.metrics(ch)?;
            if m.black_box_x == 0 || m.black_box_y == 0 {
                return None;
            }
            Some(f64::from(m.glyph_origin_x) + f64::from(m.black_box_x) / 2.0)
        }

        fn measure_layout(&self, text: &str) -> Option<f64> {
            self.measure_string(text, false)
        }

        fn measure_typo(&self, text: &str) -> Option<f64> {
            self.measure_string(text, true)
        }

        fn measure_string(&self, text: &str, typographic: bool) -> Option<f64> {
            if text.is_empty() || gdiplus_token().is_none() {
                return None;
            }
            let chars: Vec<u16> = text.encode_utf16().collect();
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            unsafe {
                let mut pixels = [255u8; 4];
                let mut bitmap = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    1,
                    1,
                    4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    pixels.as_mut_ptr(),
                    &mut bitmap,
                ) != 0
                    || bitmap.is_null()
                {
                    return None;
                }
                // UNIT_POINT 按位图 DPI 换像素；必须用建 Face 时的导出 DPI，不能写死 96。
                GdipBitmapSetResolution(bitmap, self.dpi, self.dpi);
                let mut graphics = std::ptr::null_mut();
                if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                    GdipDisposeImage(bitmap);
                    return None;
                }
                GdipSetPageUnit(graphics, UNIT_PIXEL);
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return None;
                }
                let mut font = std::ptr::null_mut();
                let style = self.gdip_style();
                if GdipCreateFont(family, self.pt, style, UNIT_POINT, &mut font) != 0
                    || font.is_null()
                {
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return None;
                }
                let mut format = std::ptr::null_mut();
                if typographic {
                    let mut generic = std::ptr::null_mut();
                    if GdipStringFormatGetGenericTypographic(&mut generic) != 0
                        || GdipCloneStringFormat(generic, &mut format) != 0
                        || format.is_null()
                    {
                        GdipDeleteFont(font);
                        GdipDeleteFontFamily(family);
                        GdipDeleteGraphics(graphics);
                        GdipDisposeImage(bitmap);
                        return None;
                    }
                    // GenericTypographic 是共享对象，只删 clone。
                    GdipSetStringFormatFlags(format, STRING_FORMAT_TYPO);
                }
                let layout = RectF {
                    x: 0.0,
                    y: 0.0,
                    w: 10_000.0,
                    h: 1_000.0,
                };
                let mut bounds = RectF {
                    x: 0.0,
                    y: 0.0,
                    w: 0.0,
                    h: 0.0,
                };
                let status = GdipMeasureString(
                    graphics,
                    chars.as_ptr(),
                    chars.len() as i32,
                    font,
                    &layout,
                    format,
                    &mut bounds,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                if !format.is_null() {
                    GdipDeleteStringFormat(format);
                }
                GdipDeleteFont(font);
                GdipDeleteFontFamily(family);
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                (status == 0 && bounds.w > 0.0).then_some(f64::from(bounds.w))
            }
        }

        fn advance(&self, ch: char) -> f64 {
            let Some(metrics) = self.metrics(ch) else {
                return 0.0;
            };
            f64::from(metrics.cell_inc_x)
        }

        fn metrics(&self, ch: char) -> Option<GlyphMetrics> {
            let mut metrics = GlyphMetrics {
                black_box_x: 0,
                black_box_y: 0,
                glyph_origin_x: 0,
                glyph_origin_y: 0,
                cell_inc_x: 0,
                cell_inc_y: 0,
            };
            let mat = identity();
            let size = unsafe {
                GetGlyphOutlineW(
                    self.dc,
                    ch as u32,
                    GGO_GRAY8_BITMAP,
                    &mut metrics,
                    0,
                    std::ptr::null_mut(),
                    &mat,
                )
            };
            if size == GDI_ERROR {
                return None;
            }
            Some(metrics)
        }

        /// `top` 是字身顶部，和 fontdue 那条路径同一约定。
        pub fn draw(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            if text.is_empty() {
                return;
            }
            // Official Super/Sub em=comma embeds MS Mincho U+3001 with ink below the
            // PDF Tm baseline. GDI+ DrawString drops that descender (and may raise the
            // ink) for MS Mincho/MS Gothic; GetGlyphOutline gray8 keeps it. Yu Gothic
            // baseline comma stays on the GDI+ path.
            if text == "\u{3001}" && Self::script_comma_mark_face(self.name.as_str()) {
                self.draw_gray8(text, x, top, color, &mut blend);
                return;
            }
            if self.draw_gdiplus(text, x, top, color, &mut blend) {
                return;
            }
            self.draw_gray8(text, x, top, color, &mut blend);
        }

        fn script_comma_mark_face(name: &str) -> bool {
            name.eq_ignore_ascii_case("MS Mincho")
                || name.eq_ignore_ascii_case("MS Gothic")
                || name.contains("明朝")
        }

        /// Official `w:outline` is an unfilled glyph stroke of 0.14 pt in the
        /// run color. Typo origins and typo advance stay those of filled text.
        pub fn draw_outline(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            width_pt: f64,
            algn_inset: bool,
            cmpd_dbl: bool,
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            if text.is_empty() {
                return;
            }
            if self.draw_gdiplus_outline(
                text, x, top, color, width_pt, algn_inset, cmpd_dbl, &mut blend,
            ) {}
        }

        /// Horizontal typo scale at the same 11 pt size and typo baseline.
        /// `scale_x` is official `w:w/@w:val / 100`. Scale 1 keeps the existing draw path.
        pub fn draw_hscaled(
            &self,
            text: &str,
            x: f64,
            top: f64,
            scale_x: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            if text.is_empty() {
                return;
            }
            if !scale_x.is_finite() || scale_x <= 0.0 {
                return;
            }
            if (scale_x - 1.0).abs() < 1e-12 {
                self.draw(text, x, top, color, blend);
                return;
            }
            // MAT2 GetGlyphOutline gray8 with eM11 X-scale: outline-level w:w
            // before raster. GDI+ ScaleWorldTransform + GridFit re-hints after
            // scale and doubles CJK stems (w:w>100); keep that path out.
            self.draw_gray8_hscaled(text, x, top, scale_x, color, &mut blend);
        }

        /// 幻灯片文字走 Windows 单元格坐标：基线 = 字顶 + tmAscent，再用 GDI
        /// GetGlyphOutline 灰阶落点。这是布局近似，不保证与 PowerPoint 16.0
        /// Slide.Export 的字形灰阶逐像素一致。图表仍用上面的 typographic draw。
        pub fn draw_slide(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            if text.is_empty() {
                return;
            }
            self.draw_gray8(text, x, top, color, &mut blend);
        }

        fn draw_gray8(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            self.draw_gray8_with_mat(text, x, top, color, identity(), 1.0, blend);
        }

        /// 用 GetGlyphOutlineW 的 MAT2 在轮廓上水平缩放后再栅格化。
        fn draw_gray8_with_mat(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            mat: Mat2,
            advance_scale: f64,
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            let line = self.line_height();
            let mut cursor = x;
            for ch in text.chars() {
                let Some(metrics) = self.metrics(ch) else {
                    continue;
                };
                let size = unsafe {
                    GetGlyphOutlineW(
                        self.dc,
                        ch as u32,
                        GGO_GRAY8_BITMAP,
                        &mut GlyphMetrics {
                            black_box_x: 0,
                            black_box_y: 0,
                            glyph_origin_x: 0,
                            glyph_origin_y: 0,
                            cell_inc_x: 0,
                            cell_inc_y: 0,
                        },
                        0,
                        std::ptr::null_mut(),
                        &mat,
                    )
                };
                if size == GDI_ERROR || size == 0 {
                    cursor += f64::from(metrics.cell_inc_x) * advance_scale;
                    continue;
                }
                let mut buf = vec![0u8; size as usize];
                let mut got = metrics;
                let wrote = unsafe {
                    GetGlyphOutlineW(
                        self.dc,
                        ch as u32,
                        GGO_GRAY8_BITMAP,
                        &mut got,
                        size,
                        buf.as_mut_ptr().cast(),
                        &mat,
                    )
                };
                if wrote == GDI_ERROR {
                    cursor += f64::from(metrics.cell_inc_x) * advance_scale;
                    continue;
                }
                let pitch = (got.black_box_x as usize + 3) & !3;
                let baseline = top + line;
                let left = cursor + f64::from(got.glyph_origin_x);
                let glyph_top = baseline - f64::from(got.glyph_origin_y);
                for row in 0..got.black_box_y as usize {
                    for col in 0..got.black_box_x as usize {
                        let sample = buf.get(row * pitch + col).copied().unwrap_or(0);
                        if sample == 0 {
                            continue;
                        }
                        let cov = ((u16::from(sample) * 255) / 64).min(255) as u8;
                        blend(
                            left.round() as i32 + col as i32,
                            glyph_top.round() as i32 + row as i32,
                            color,
                            cov,
                        );
                    }
                }
                cursor += f64::from(got.cell_inc_x);
            }
        }

        /// Draw a glyph by font glyph index. Used for Cambria Math MATH
        /// size variants that have no Unicode cmap entry.
        pub fn draw_glyph(
            &self,
            gid: u16,
            x: f64,
            top: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            let mat = identity();
            let mut metrics = GlyphMetrics {
                black_box_x: 0,
                black_box_y: 0,
                glyph_origin_x: 0,
                glyph_origin_y: 0,
                cell_inc_x: 0,
                cell_inc_y: 0,
            };
            let flag = GGO_GRAY8_BITMAP | GGO_GLYPH_INDEX;
            let size = unsafe {
                GetGlyphOutlineW(
                    self.dc,
                    u32::from(gid),
                    flag,
                    &mut metrics,
                    0,
                    std::ptr::null_mut(),
                    &mat,
                )
            };
            if size == GDI_ERROR || size == 0 {
                return;
            }
            let mut buf = vec![0u8; size as usize];
            let mut got = metrics;
            let wrote = unsafe {
                GetGlyphOutlineW(
                    self.dc,
                    u32::from(gid),
                    flag,
                    &mut got,
                    size,
                    buf.as_mut_ptr().cast(),
                    &mat,
                )
            };
            if wrote == GDI_ERROR {
                return;
            }
            let pitch = (got.black_box_x as usize + 3) & !3;
            let baseline = top + self.typo_ascent();
            let left = x + f64::from(got.glyph_origin_x);
            let glyph_top = baseline - f64::from(got.glyph_origin_y);
            for row in 0..got.black_box_y as usize {
                for col in 0..got.black_box_x as usize {
                    let sample = buf.get(row * pitch + col).copied().unwrap_or(0);
                    if sample == 0 {
                        continue;
                    }
                    let cov = ((u16::from(sample) * 255) / 64).min(255) as u8;
                    blend(
                        left.round() as i32 + col as i32,
                        glyph_top.round() as i32 + row as i32,
                        color,
                        cov,
                    );
                }
            }
        }

        /// 把整段字画进一块白底，再按灰度还原覆盖率。字宽仍用 GDI 的前进宽度，轴线不跟着挪。
        ///
        /// Official XPS@96 (MuPDF): small glyphs (e.g. ruby rt 5.5pt) paint darker
        /// cores than GDI+ AntiAliasGridFit at 1x (LIB rt lum_min≈116 vs OFF≈60).
        /// Empirically 2x draw + box-filter recovers core density; keep the XPS
        /// Origin fractional phase so just_ruby (frac≈0.112) stays darker than
        /// pgnum_ruby (frac≈0.632) instead of a shared integer-phase pattern.
        /// Body sizes (em_px gate, 11pt≈14.7px) stay on the proven 1x path.
        fn draw_gdiplus(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) -> bool {
            if gdiplus_token().is_none() {
                return false;
            }
            let pad = 4i32;
            let dest_w = (self.width(text).ceil() as i32 + pad * 2 + 8).max(1);
            let dest_h = (self.em_box().ceil() as i32 + pad * 2 + 8).max(1);
            let em_px_1x = self.pt * self.dpi / 72.0;
            // 8.5px ≈ 6.4pt@96dpi: covers ruby default rt (5.5pt) and similar
            // small runs; 11pt body (≈14.7px) stays on the proven 1x path.
            let scale = if em_px_1x < 8.5 { 2i32 } else { 1i32 };
            let scale_f = scale as f32;
            // Keep subpixel phase (official XPS Origin fractional part).
            // AntiAliasGridFit snaps glyphs to the pixel grid and at 2x SS
            // collapses distinct XPS fracs (0.11/0.31/0.63) into ~2 patterns
            // (t_ruby matched just_ruby; two_ruby both matched pgnum). Use
            // AntiAlias (no grid-fit) on the SS path so each ruby frac paints
            // differently; 1x body text keeps GridFit below.
            let x_floor = x.floor();
            let y_floor = top.floor();
            let x_frac = (x - x_floor) as f32;
            let y_frac = (top - y_floor) as f32;
            let bw = dest_w.saturating_mul(scale);
            let bh = dest_h.saturating_mul(scale);
            let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
            let chars: Vec<u16> = text.encode_utf16().collect();
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            let drawn = unsafe {
                let mut bitmap = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    bw,
                    bh,
                    bw * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    pixels.as_mut_ptr().cast(),
                    &mut bitmap,
                ) != 0
                    || bitmap.is_null()
                {
                    return false;
                }
                // UNIT_POINT 按位图 DPI 换像素；必须用建 Face 时的导出 DPI，不能写死 96。
                // 2x path: raise bitmap DPI so the same pt size covers twice the pixels.
                GdipBitmapSetResolution(bitmap, self.dpi * scale_f, self.dpi * scale_f);
                let mut graphics = std::ptr::null_mut();
                if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetPageUnit(graphics, UNIT_PIXEL);
                // SS path: AntiAlias (no grid-fit) so XPS Origin fracs
                // 0.112/0.312/0.632 stay distinct. GridFit@2x collapsed
                // them into ~2 patterns (t_ruby==just, two_ruby twins).
                let hint = if scale > 1 {
                    TEXT_ANTIALIAS
                } else {
                    TEXT_ANTIALIAS_GRIDFIT
                };
                GdipSetTextRenderingHint(graphics, hint);
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut font = std::ptr::null_mut();
                let style = self.gdip_style();
                if GdipCreateFont(family, self.pt, style, UNIT_POINT, &mut font) != 0
                    || font.is_null()
                {
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut brush = std::ptr::null_mut();
                if GdipCreateSolidFill(0xFF00_0000, &mut brush) != 0 || brush.is_null() {
                    GdipDeleteFont(font);
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut generic = std::ptr::null_mut();
                let mut format = std::ptr::null_mut();
                if GdipStringFormatGetGenericTypographic(&mut generic) != 0
                    || GdipCloneStringFormat(generic, &mut format) != 0
                    || format.is_null()
                {
                    GdipDeleteBrush(brush);
                    GdipDeleteFont(font);
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetStringFormatFlags(format, STRING_FORMAT_TYPO);
                let rect = RectF {
                    x: (pad as f32 + x_frac) * scale_f,
                    y: (pad as f32 + y_frac) * scale_f,
                    w: ((dest_w - pad) * scale) as f32,
                    h: ((dest_h - pad) * scale) as f32,
                };
                let status = GdipDrawString(
                    graphics,
                    chars.as_ptr(),
                    chars.len() as i32,
                    font,
                    &rect,
                    format,
                    brush,
                );
                GdipDeleteStringFormat(format);
                GdipDeleteBrush(brush);
                GdipDeleteFont(font);
                GdipDeleteFontFamily(family);
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                status == 0
            };
            if !drawn {
                return false;
            }
            let ox = x_floor as i32 - pad;
            let oy = y_floor as i32 - pad;
            let n = (scale * scale) as u32;
            // Yu Gothic U+3001 (and similar) can make GdipDrawString succeed
            // with an empty bitmap at some pt sizes; return false so Face::draw
            // falls through to GetGlyphOutline gray8 instead of painting nothing.
            let mut any = false;
            for py in 0..dest_h {
                for px in 0..dest_w {
                    let mut acc = 0u32;
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let row = pixels[((py * scale + sy) * bw + px * scale + sx) as usize];
                            let red = ((row >> 16) & 0xff) as u8;
                            let green = ((row >> 8) & 0xff) as u8;
                            let blue = (row & 0xff) as u8;
                            if red == 255 && green == 255 && blue == 255 {
                                continue;
                            }
                            acc += (255 - u16::from(red))
                                .max(255 - u16::from(green))
                                .max(255 - u16::from(blue))
                                .min(255) as u32;
                        }
                    }
                    let cov = if scale == 1 {
                        acc.min(255) as u8
                    } else {
                        ((acc + n / 2) / n).min(255) as u8
                    };
                    if cov == 0 {
                        continue;
                    }
                    any = true;
                    blend(ox + px, oy + py, color, cov);
                }
            }
            any
        }

        /// Official ExportAsFixedFormat paints each visible letter as a 0.14 pt
        /// unfilled path in the run color. Spaces have no path.
        fn draw_gdiplus_outline(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            width_pt: f64,
            algn_inset: bool,
            cmpd_dbl: bool,
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) -> bool {
            if gdiplus_token().is_none() {
                return false;
            }
            // Official classic w:outline is 0.14 pt; w14:textOutline uses w/12700 pt.
            // GDI+ hairlines snap to a whole pixel, so paint at 4x and box-filter down.
            let width_pt = if width_pt.is_finite() && width_pt > 0.0 {
                width_pt
            } else {
                0.14
            };
            // Classic stroked outline: 4x. Filled algn/cmpd rings need 8x so
            // width/3 compound stripes still leave solid cores after box-filter
            // (official XPS Fill Path shows cov=255 pixels; 4x left cmpd max~199).
            let scale = if cmpd_dbl { 8i32 } else { 4i32 };
            // Pad grows with stroke so thick textOutline is not clipped.
            let width_f = width_pt as f32;
            let pad = (4.0 + width_f * self.dpi / 72.0 * 2.0).ceil() as i32 + 4;
            let dest_w = (self.width(text).ceil() as i32 + pad * 2 + 8).max(1);
            let dest_h = (self.em_box().ceil() as i32 + pad * 2 + 8).max(1);
            let bw = dest_w.saturating_mul(scale);
            let bh = dest_h.saturating_mul(scale);
            let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
            let chars: Vec<u16> = text.encode_utf16().collect();
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            let scale_f = scale as f32;
            let em_px = self.pt * self.dpi / 72.0 * scale_f;
            let pen_w = width_f * self.dpi / 72.0 * scale_f;
            let drawn = unsafe {
                let mut bitmap = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    bw,
                    bh,
                    bw * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    pixels.as_mut_ptr().cast(),
                    &mut bitmap,
                ) != 0
                    || bitmap.is_null()
                {
                    return false;
                }
                GdipBitmapSetResolution(bitmap, self.dpi * scale_f, self.dpi * scale_f);
                let mut graphics = std::ptr::null_mut();
                if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetPageUnit(graphics, UNIT_PIXEL);
                GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut generic = std::ptr::null_mut();
                let mut format = std::ptr::null_mut();
                if GdipStringFormatGetGenericTypographic(&mut generic) != 0
                    || GdipCloneStringFormat(generic, &mut format) != 0
                    || format.is_null()
                {
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetStringFormatFlags(format, STRING_FORMAT_TYPO);
                // FillModeWinding: widened outline rings must not cancel under Alternate.
                let mut path = std::ptr::null_mut();
                if GdipCreatePath(1, &mut path) != 0 || path.is_null() {
                    GdipDeleteStringFormat(format);
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let rect = RectF {
                    x: (pad * scale) as f32,
                    y: (pad * scale) as f32,
                    w: ((dest_w - pad) * scale) as f32,
                    h: ((dest_h - pad) * scale) as f32,
                };
                let added = GdipAddPathString(
                    path,
                    chars.as_ptr(),
                    chars.len() as i32,
                    family,
                    self.gdip_style(),
                    em_px,
                    &rect,
                    format,
                );
                let mut pen = std::ptr::null_mut();
                let mut status = -1i32;
                if added == 0
                    && GdipCreatePen1(0xFF00_0000, pen_w, UNIT_PIXEL, &mut pen) == 0
                    && !pen.is_null()
                {
                    GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                    GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                    GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                    // Official XPS: cmpd=dbl is a filled Path ring (SolidColorBrush).
                    // Widen+FillPath matches that. algn=in is also a filled ring in
                    // XPS, but WidenPath+clip left blacker inner stem edges vs the
                    // pre-f4120817 DrawPath+double-pen+clip path (d>16 174→180);
                    // keep the DrawPath inset that matched official better.
                    if algn_inset {
                        GdipSetPenWidth(pen, pen_w * 2.0);
                        GdipSetClipPath(graphics, path, COMBINE_MODE_INTERSECT);
                    }
                    if cmpd_dbl {
                        let compound: [f32; 4] = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
                        GdipSetPenCompoundArray(pen, compound.as_ptr(), 4);
                    }
                    let mut used_fill = false;
                    if cmpd_dbl {
                        let mut fill_path = std::ptr::null_mut();
                        if GdipClonePath(path, &mut fill_path) == 0 && !fill_path.is_null() {
                            if GdipWidenPath(fill_path, pen, std::ptr::null_mut(), 0.25) == 0 {
                                let mut brush = std::ptr::null_mut();
                                if GdipCreateSolidFill(0xFF00_0000, &mut brush) == 0
                                    && !brush.is_null()
                                {
                                    status = GdipFillPath(graphics, brush, fill_path);
                                    GdipDeleteBrush(brush);
                                    used_fill = status == 0;
                                }
                            }
                            GdipDeletePath(fill_path);
                        }
                    }
                    if !used_fill {
                        status = GdipDrawPath(graphics, pen, path);
                    }
                    GdipDeletePen(pen);
                }
                GdipDeletePath(path);
                GdipDeleteStringFormat(format);
                GdipDeleteFontFamily(family);
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                added == 0 && status == 0
            };
            if !drawn {
                return false;
            }
            let ox = x.round() as i32 - pad;
            let oy = top.round() as i32 - pad;
            let n = (scale * scale) as u32;
            for py in 0..dest_h {
                for px in 0..dest_w {
                    let mut acc = 0u32;
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let row = pixels[((py * scale + sy) * bw + px * scale + sx) as usize];
                            let red = ((row >> 16) & 0xff) as u8;
                            let green = ((row >> 8) & 0xff) as u8;
                            let blue = (row & 0xff) as u8;
                            acc += (255 - u16::from(red))
                                .max(255 - u16::from(green))
                                .max(255 - u16::from(blue))
                                .min(255) as u32;
                        }
                    }
                    let cov = ((acc + n / 2) / n).min(255) as u8;
                    if cov == 0 {
                        continue;
                    }
                    blend(ox + px, oy + py, color, cov);
                }
            }
            true
        }

        fn draw_gray8_hscaled(
            &self,
            text: &str,
            x: f64,
            top: f64,
            scale_x: f64,
            color: [u8; 3],
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            // 在字形轮廓上做水平缩放再栅格化，不用覆盖率位图拉伸。
            self.draw_gray8_with_mat(text, x, top, color, scale_x_mat(scale_x), scale_x, blend);
        }

        fn draw_gdiplus_rotated(
            &self,
            text: &str,
            origin_x: f64,
            origin_y: f64,
            deg: f64,
            color: [u8; 3],
            blend: &mut impl FnMut(i32, i32, [u8; 3], u8),
        ) -> bool {
            if gdiplus_token().is_none() {
                return false;
            }
            let typo_w = self.width(text);
            let typo_h = self.em_box();
            let (min_x, min_y, max_x, max_y) = typo_aabb_after_escapement(typo_w, typo_h, deg);
            let pad = 4i32;
            let bw = ((max_x - min_x).ceil() as i32 + pad * 2 + 8).max(1);
            let bh = ((max_y - min_y).ceil() as i32 + pad * 2 + 8).max(1);
            let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
            let chars: Vec<u16> = text.encode_utf16().collect();
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            let origin_bmp_x = pad as f32 - min_x;
            let origin_bmp_y = pad as f32 - min_y;
            let drawn = unsafe {
                let mut bitmap = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    bw,
                    bh,
                    bw * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    pixels.as_mut_ptr().cast(),
                    &mut bitmap,
                ) != 0
                    || bitmap.is_null()
                {
                    return false;
                }
                GdipBitmapSetResolution(bitmap, self.dpi, self.dpi);
                let mut graphics = std::ptr::null_mut();
                if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetPageUnit(graphics, UNIT_PIXEL);
                GdipSetTextRenderingHint(graphics, TEXT_ANTIALIAS_GRIDFIT);
                // p' = T * R * p：先按 escapement 旋转 typographic 点，再平移到位图原点。
                // GDI+ 正角为顺时针，故传入 -deg；Prepend 旋转使最终矩阵为 T*R。
                GdipTranslateWorldTransform(
                    graphics,
                    origin_bmp_x,
                    origin_bmp_y,
                    MATRIX_ORDER_APPEND,
                );
                GdipRotateWorldTransform(graphics, -deg as f32, MATRIX_ORDER_PREPEND);
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut font = std::ptr::null_mut();
                let style = self.gdip_style();
                if GdipCreateFont(family, self.pt, style, UNIT_POINT, &mut font) != 0
                    || font.is_null()
                {
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut brush = std::ptr::null_mut();
                if GdipCreateSolidFill(0xFF00_0000, &mut brush) != 0 || brush.is_null() {
                    GdipDeleteFont(font);
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let mut generic = std::ptr::null_mut();
                let mut format = std::ptr::null_mut();
                if GdipStringFormatGetGenericTypographic(&mut generic) != 0
                    || GdipCloneStringFormat(generic, &mut format) != 0
                    || format.is_null()
                {
                    GdipDeleteBrush(brush);
                    GdipDeleteFont(font);
                    GdipDeleteFontFamily(family);
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                GdipSetStringFormatFlags(format, STRING_FORMAT_TYPO);
                let rect = RectF {
                    x: 0.0,
                    y: 0.0,
                    w: (typo_w.ceil() as f32 + 8.0).max(1.0),
                    h: (typo_h.ceil() as f32 + 8.0).max(1.0),
                };
                let status = GdipDrawString(
                    graphics,
                    chars.as_ptr(),
                    chars.len() as i32,
                    font,
                    &rect,
                    format,
                    brush,
                );
                GdipDeleteStringFormat(format);
                GdipDeleteBrush(brush);
                GdipDeleteFont(font);
                GdipDeleteFontFamily(family);
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                status == 0
            };
            if !drawn {
                return false;
            }
            let ox = (origin_x + f64::from(min_x) - f64::from(pad)).round() as i32;
            let oy = (origin_y + f64::from(min_y) - f64::from(pad)).round() as i32;
            for py in 0..bh {
                for px in 0..bw {
                    let row = pixels[py as usize * bw as usize + px as usize];
                    let red = ((row >> 16) & 0xff) as u8;
                    let green = ((row >> 8) & 0xff) as u8;
                    let blue = (row & 0xff) as u8;
                    if red == 255 && green == 255 && blue == 255 {
                        continue;
                    }
                    let cov = (255 - u16::from(red))
                        .max(255 - u16::from(green))
                        .max(255 - u16::from(blue))
                        .min(255) as u8;
                    if cov == 0 {
                        continue;
                    }
                    blend(ox + px, oy + py, color, cov);
                }
            }
            true
        }

        fn text_metric(&self) -> Option<TextMetric> {
            let mut metric = TextMetric {
                height: 0,
                ascent: 0,
                descent: 0,
                internal_leading: 0,
                external_leading: 0,
                ave_char_width: 0,
                max_char_width: 0,
                weight: 0,
                overhang: 0,
                digitized_aspect_x: 0,
                digitized_aspect_y: 0,
                first_char: 0,
                last_char: 0,
                default_char: 0,
                break_char: 0,
                italic: 0,
                underlined: 0,
                struck_out: 0,
                pitch_and_family: 0,
                charset: 0,
                _pad: [0; 3],
            };
            let ok = unsafe { GetTextMetricsW(self.dc, &mut metric) };
            (ok != 0 && metric.ascent > 0).then_some(metric)
        }

        fn gdip_style(&self) -> i32 {
            let mut style = 0;
            if self.bold {
                style |= FONT_STYLE_BOLD;
            }
            if self.italic {
                style |= FONT_STYLE_ITALIC;
            }
            style
        }

        /// 单元格左缘留白。Excel 取平均字宽的一半，20 磅加粗微软雅黑是 7 像素。
        pub fn cell_pad(&self) -> f64 {
            self.text_metric()
                .map(|m| f64::from(m.ave_char_width / 2).max(1.0))
                .unwrap_or(2.0)
        }

        /// 按 GDI 前进宽度逐字画。整段 GDI+ 会把有的字压窄 1 像素，标题就会越排越偏。
        /// 像素仍用 GDI+。GDI 灰阶能把汉字收进字框，但整表字形更灰，差会多出约六千像素。
        pub fn draw_cells(
            &self,
            text: &str,
            x: f64,
            top: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            let mut cursor = x;
            for ch in text.chars() {
                let advance = self.advance(ch);
                let piece = ch.to_string();
                self.draw(&piece, cursor, top, color, &mut blend);
                cursor += advance;
            }
        }

        /// 把 typographic 左上角放到 `(origin_x, origin_y)`，再按 Excel/GDI escapement
        /// 角度（逆时针，90 表示自下而上）旋转整段字。像素优先走 GDI+ 世界变换。
        pub fn draw_cells_rotated(
            &self,
            text: &str,
            origin_x: f64,
            origin_y: f64,
            deg: f64,
            color: [u8; 3],
            mut blend: impl FnMut(i32, i32, [u8; 3], u8),
        ) {
            if text.is_empty() {
                return;
            }
            if deg.abs() < 1e-9 {
                self.draw_cells(text, origin_x, origin_y, color, blend);
                return;
            }
            if self.draw_gdiplus_rotated(text, origin_x, origin_y, deg, color, &mut blend) {
                return;
            }
            self.draw_gray8(text, 0.0, 0.0, color, &mut |px, py, rgb, cov| {
                let (rx, ry) = rotate_escapement(f64::from(px), f64::from(py), deg);
                blend(
                    (origin_x + rx).round() as i32,
                    (origin_y + ry).round() as i32,
                    rgb,
                    cov,
                );
            });
        }

        /// 基线到字顶的距离。画字时用它，避免汉字高出数字「0」的黑框。
        pub fn line_height(&self) -> f64 {
            self.text_metric()
                .map(|m| f64::from(m.ascent))
                .unwrap_or(12.0)
        }

        /// Typographic ascent (OUTLINETEXTMETRIC otmAscent). Cambria Math
        /// `TEXTMETRIC.tmAscent` uses the huge WinAscent box and would drop
        /// MATH size-variant glyphs by tens of pixels.
        pub fn typo_ascent_px(&self) -> f64 {
            self.typo_ascent()
        }

        fn typo_ascent(&self) -> f64 {
            unsafe {
                let size = GetOutlineTextMetricsW(self.dc, 0, std::ptr::null_mut());
                if size < 104 {
                    return self.line_height();
                }
                let mut buf = vec![0u8; size as usize];
                if GetOutlineTextMetricsW(self.dc, size, buf.as_mut_ptr()) == 0 {
                    return self.line_height();
                }
                let ascent = i32::from_le_bytes(buf[100..104].try_into().unwrap_or([0; 4]));
                if ascent > 0 {
                    f64::from(ascent)
                } else {
                    self.line_height()
                }
            }
        }

        /// GDI TEXTMETRIC descent, used for close-enough underline placement.
        pub fn descent(&self) -> f64 {
            self.text_metric()
                .map(|m| f64::from(m.descent))
                .unwrap_or(0.0)
        }

        /// GDI+ 单元格设计单位：em、升部、降部。量不到时返回空，不改用别的字体表。
        fn gdip_cell_design(&self) -> Option<(u16, u16, u16)> {
            gdiplus_token()?;
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            unsafe {
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    return None;
                }
                let (mut em, mut ascent, mut descent) = (0u16, 0u16, 0u16);
                let style = self.gdip_style();
                let valid = GdipGetEmHeight(family, style, &mut em) == 0
                    && GdipGetCellAscent(family, style, &mut ascent) == 0
                    && GdipGetCellDescent(family, style, &mut descent) == 0;
                GdipDeleteFontFamily(family);
                if !valid || em == 0 {
                    return None;
                }
                Some((em, ascent, descent))
            }
        }

        /// 单元格升部与降部，单位是像素。
        /// 换算与 `cell_height` 相同：点大小 × 导出 DPI / 72 × 设计单位 / em。
        pub fn cell_metrics(&self) -> Option<(f64, f64)> {
            let (em, ascent, descent) = self.gdip_cell_design()?;
            let scale = f64::from(self.pt) * f64::from(self.dpi) / 72.0 / f64::from(em);
            Some((scale * f64::from(ascent), scale * f64::from(descent)))
        }

        /// Design ascent + descent at this face's point size and export DPI.
        /// Unlike TEXTMETRIC height this excludes device-rounded internal/extra
        /// leading, so different families retain their real typographic cells.
        pub fn cell_height(&self) -> Option<f64> {
            let (em, ascent, descent) = self.gdip_cell_design()?;
            Some(
                f64::from(self.pt) * f64::from(self.dpi) / 72.0
                    * (f64::from(ascent) + f64::from(descent))
                    / f64::from(em),
            )
        }

        /// Word 单倍行距相对 em 的比例。
        /// 拉丁字体用设计行距（hhea ascent - descent + lineGap）。
        /// 含 U+4E00 的东亚字体用 1.3 × (cell ascent + cell descent) / em。
        pub fn word_line_em_ratio(&self) -> Option<f64> {
            gdiplus_token()?;
            let mut name: Vec<u16> = self.name.encode_utf16().collect();
            name.push(0);
            unsafe {
                let mut family = std::ptr::null_mut();
                if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family)
                    != 0
                    || family.is_null()
                {
                    return None;
                }
                let (mut em, mut ascent, mut descent, mut spacing) = (0u16, 0u16, 0u16, 0u16);
                let style = self.gdip_style();
                let valid = GdipGetEmHeight(family, style, &mut em) == 0
                    && GdipGetCellAscent(family, style, &mut ascent) == 0
                    && GdipGetCellDescent(family, style, &mut descent) == 0
                    && GdipGetLineSpacing(family, style, &mut spacing) == 0;
                GdipDeleteFontFamily(family);
                if !valid || em == 0 {
                    return None;
                }
                let east_asian = self.has_glyph('\u{4e00}');
                let ratio = if east_asian {
                    1.3 * (f64::from(ascent) + f64::from(descent)) / f64::from(em)
                } else {
                    f64::from(spacing) / f64::from(em)
                };
                if ratio.is_finite() && ratio > 0.2 && ratio < 4.0 {
                    Some(ratio)
                } else {
                    None
                }
            }
        }

        fn has_glyph(&self, ch: char) -> bool {
            let mut units = [0u16; 2];
            let encoded = ch.encode_utf16(&mut units);
            let mut indices = [0u16; 2];
            let n = unsafe {
                GetGlyphIndicesW(
                    self.dc,
                    encoded.as_ptr(),
                    encoded.len() as i32,
                    indices.as_mut_ptr(),
                    1,
                )
            };
            n != GDI_ERROR && indices[0] != 0xFFFF
        }

        /// cmap 里有这个字符。`GGI_MARK_NONEXISTING_GLYPHS` 不让系统另找字体。
        pub fn covers_glyph(&self, ch: char) -> bool {
            self.has_glyph(ch)
        }

        /// 选中的就是请求的家族。`GetTextFace` 对不上时再看字体名表，避免把系统替代当成覆盖。
        pub fn matches_requested_family(&self, requested: &str) -> bool {
            if requested.is_empty() {
                return false;
            }
            if self.text_face().eq_ignore_ascii_case(requested) {
                return true;
            }
            self.font_data_names()
                .iter()
                .any(|name| name.eq_ignore_ascii_case(requested))
        }

        /// 只取 `name` 表。表名按本机字节序传入，不读整份字体。
        fn font_data_names(&self) -> Vec<String> {
            const NAME_TABLE_LIMIT: u32 = 1_048_576;
            unsafe {
                let tag = u32::from_le_bytes(*b"name");
                let size = GetFontData(self.dc, tag, 0, std::ptr::null_mut(), 0);
                if size == GDI_ERROR || size < 6 || size > NAME_TABLE_LIMIT {
                    return Vec::new();
                }
                let mut buf = vec![0u8; size as usize];
                let wrote = GetFontData(self.dc, tag, 0, buf.as_mut_ptr(), size);
                if wrote == GDI_ERROR || wrote < 6 || wrote > size {
                    return Vec::new();
                }
                name_table_family_names(&buf[..wrote as usize])
            }
        }

        /// 一整行的高度，含内部行距。标题下面的绘图区从这里往下排。
        pub fn em_box(&self) -> f64 {
            self.text_metric()
                .map(|m| f64::from(m.height))
                .unwrap_or_else(|| self.line_height())
        }
    }

    const TEXT_ANTIALIAS_GRIDFIT: i32 = 3;
    const TEXT_ANTIALIAS: i32 = 4;
    const UNIT_WORLD: i32 = 0;
    const UNIT_PIXEL: i32 = 2;
    const UNIT_POINT: i32 = 3;
    const FONT_STYLE_BOLD: i32 = 1;
    const FONT_STYLE_ITALIC: i32 = 2;
    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
    /// 预乘 32 位目标。普通透明 PNG 缩放要保留这份表示，不能再反预乘回直通色。
    const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
    /// GenericTypographic 再加不换行、保留行尾空格、不裁切。
    const STRING_FORMAT_TYPO: i32 = 0x7804;

    #[repr(C)]
    struct GdiplusStartupInput {
        version: u32,
        callback: *mut c_void,
        suppress_background: i32,
        suppress_codecs: i32,
    }

    #[repr(C)]
    struct RectF {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    }

    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdipCreateBitmapFromScan0(
            width: i32,
            height: i32,
            stride: i32,
            format: i32,
            scan0: *mut u8,
            bitmap: *mut *mut c_void,
        ) -> i32;
        fn GdipBitmapSetResolution(bitmap: *mut c_void, xdpi: f32, ydpi: f32) -> i32;
        fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
        fn GdipSetPageUnit(graphics: *mut c_void, unit: i32) -> i32;
        fn GdipSetTextRenderingHint(graphics: *mut c_void, hint: i32) -> i32;
        fn GdipGetEmHeight(family: *mut c_void, style: i32, value: *mut u16) -> i32;
        fn GdipGetCellAscent(family: *mut c_void, style: i32, value: *mut u16) -> i32;
        fn GdipGetCellDescent(family: *mut c_void, style: i32, value: *mut u16) -> i32;
        fn GdipGetLineSpacing(family: *mut c_void, style: i32, value: *mut u16) -> i32;
        fn GdipCreateFontFamilyFromName(
            name: *const u16,
            collection: *mut c_void,
            family: *mut *mut c_void,
        ) -> i32;
        fn GdipCreateFont(
            family: *mut c_void,
            size: f32,
            style: i32,
            unit: i32,
            font: *mut *mut c_void,
        ) -> i32;
        fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
        fn GdipCreateHatchBrush(
            style: i32,
            foreground: u32,
            background: u32,
            brush: *mut *mut c_void,
        ) -> i32;
        fn GdipCreateTexture(image: *mut c_void, wrap_mode: i32, texture: *mut *mut c_void) -> i32;
        fn GdipSetTextureWrapMode(texture: *mut c_void, wrap_mode: i32) -> i32;
        fn GdipCreateLineBrushFromRect(
            rect: *const RectF,
            color1: u32,
            color2: u32,
            mode: i32,
            wrap: i32,
            brush: *mut *mut c_void,
        ) -> i32;
        fn GdipSetLineGammaCorrection(brush: *mut c_void, use_gamma: i32) -> i32;
        fn GdipSetLineSigmaBlend(brush: *mut c_void, focus: f32, scale: f32) -> i32;
        fn GdipSetLineWrapMode(brush: *mut c_void, wrap: i32) -> i32;
        fn GdipSetLineTransform(brush: *mut c_void, matrix: *mut c_void) -> i32;
        fn GdipCreatePen2(brush: *mut c_void, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
        fn GdipCreateMatrix2(
            m11: f32,
            m12: f32,
            m21: f32,
            m22: f32,
            dx: f32,
            dy: f32,
            matrix: *mut *mut c_void,
        ) -> i32;
        fn GdipDeleteMatrix(matrix: *mut c_void) -> i32;
        fn GdipSetWorldTransform(graphics: *mut c_void, matrix: *mut c_void) -> i32;
        fn GdipStringFormatGetGenericTypographic(format: *mut *mut c_void) -> i32;
        fn GdipCloneStringFormat(src: *mut c_void, clone: *mut *mut c_void) -> i32;
        fn GdipSetStringFormatFlags(format: *mut c_void, flags: i32) -> i32;
        fn GdipMeasureString(
            graphics: *mut c_void,
            text: *const u16,
            length: i32,
            font: *mut c_void,
            layout: *const RectF,
            format: *mut c_void,
            bounds: *mut RectF,
            codepoints: *mut i32,
            lines: *mut i32,
        ) -> i32;
        fn GdipDrawString(
            graphics: *mut c_void,
            text: *const u16,
            length: i32,
            font: *mut c_void,
            layout: *const RectF,
            format: *mut c_void,
            brush: *mut c_void,
        ) -> i32;
        fn GdipDeleteStringFormat(format: *mut c_void) -> i32;
        fn GdipDeleteBrush(brush: *mut c_void) -> i32;
        fn GdipDeleteFont(font: *mut c_void) -> i32;
        fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
        fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
        fn GdipDisposeImage(image: *mut c_void) -> i32;
        fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipFillEllipse(
            graphics: *mut c_void,
            brush: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
        fn GdipCreatePath(mode: i32, path: *mut *mut c_void) -> i32;
        fn GdipCreatePath2(
            points: *const PointF,
            types: *const u8,
            count: i32,
            mode: i32,
            path: *mut *mut c_void,
        ) -> i32;
        fn GdipStartPathFigure(path: *mut c_void) -> i32;
        fn GdipAddPathLine(path: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
        fn GdipAddPathBezier(
            path: *mut c_void,
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
            x3: f32,
            y3: f32,
            x4: f32,
            y4: f32,
        ) -> i32;
        fn GdipAddPathArc(
            path: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
            start_angle: f32,
            sweep: f32,
        ) -> i32;
        fn GdipClosePathFigure(path: *mut c_void) -> i32;
        fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
        fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
        fn GdipAddPathString(
            path: *mut c_void,
            string: *const u16,
            length: i32,
            family: *mut c_void,
            style: i32,
            em_size: f32,
            layout_rect: *const RectF,
            format: *mut c_void,
        ) -> i32;
        fn GdipDeletePath(path: *mut c_void) -> i32;
        fn GdipFillRectangle(
            graphics: *mut c_void,
            brush: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
        fn GdipDrawRectangle(
            graphics: *mut c_void,
            pen: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
        fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
        fn GdipDrawLine(
            graphics: *mut c_void,
            pen: *mut c_void,
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
        ) -> i32;
        fn GdipDrawLines(
            graphics: *mut c_void,
            pen: *mut c_void,
            points: *const PointF,
            count: i32,
        ) -> i32;
        fn GdipDrawBeziers(
            graphics: *mut c_void,
            pen: *mut c_void,
            points: *const PointF,
            count: i32,
        ) -> i32;
        fn GdipSetPenLineJoin(pen: *mut c_void, join: i32) -> i32;
        fn GdipSetPenStartCap(pen: *mut c_void, cap: i32) -> i32;
        fn GdipSetPenEndCap(pen: *mut c_void, cap: i32) -> i32;
        fn GdipSetPenWidth(pen: *mut c_void, width: f32) -> i32;
        fn GdipSetPenCompoundArray(pen: *mut c_void, dash: *const f32, count: i32) -> i32;
        fn GdipSetClipPath(graphics: *mut c_void, path: *mut c_void, combine_mode: i32) -> i32;
        fn GdipClonePath(path: *mut c_void, clone: *mut *mut c_void) -> i32;
        fn GdipWidenPath(
            path: *mut c_void,
            pen: *mut c_void,
            matrix: *mut c_void,
            flatness: f32,
        ) -> i32;
        fn GdipDeletePen(pen: *mut c_void) -> i32;
        fn GdipTranslateWorldTransform(graphics: *mut c_void, dx: f32, dy: f32, order: i32) -> i32;
        fn GdipRotateWorldTransform(graphics: *mut c_void, angle: f32, order: i32) -> i32;
        fn GdipScaleWorldTransform(graphics: *mut c_void, sx: f32, sy: f32, order: i32) -> i32;

        fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetCompositingMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetCompositingQuality(graphics: *mut c_void, quality: i32) -> i32;
        fn GdipCreateImageAttributes(attr: *mut *mut c_void) -> i32;
        fn GdipSetImageAttributesWrapMode(
            attr: *mut c_void,
            wrap: i32,
            color: u32,
            clamp: i32,
        ) -> i32;
        fn GdipDisposeImageAttributes(attr: *mut c_void) -> i32;
        fn GdipDrawImageRectI(
            graphics: *mut c_void,
            image: *mut c_void,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) -> i32;
        fn GdipDrawImageRectRect(
            graphics: *mut c_void,
            image: *mut c_void,
            dst_x: f32,
            dst_y: f32,
            dst_w: f32,
            dst_h: f32,
            src_x: f32,
            src_y: f32,
            src_w: f32,
            src_h: f32,
            src_unit: i32,
            attrs: *mut c_void,
            callback: *mut c_void,
            callback_data: *mut c_void,
        ) -> i32;
        fn GdipLoadImageFromStream(stream: *mut c_void, image: *mut *mut c_void) -> i32;
        fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
        fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
        fn GdipConvertToEmfPlus(
            graphics: *mut c_void,
            metafile: *mut c_void,
            conversion_success: *mut i32,
            emf_type: i32,
            description: *const u16,
            out_metafile: *mut *mut c_void,
        ) -> i32;
        fn GdipGetHemfFromMetafile(metafile: *mut c_void, emf: *mut *mut c_void) -> i32;
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CreateStreamOnHGlobal(
            hglobal: *mut c_void,
            delete_on_release: i32,
            stream: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    }

    const SMOOTHING_ANTIALIAS: i32 = 4;
    const PIXEL_OFFSET_HALF: i32 = 4;
    const PIXEL_OFFSET_NONE: i32 = 3;
    const LINE_JOIN_ROUND: i32 = 2;
    const LINE_CAP_FLAT: i32 = 0;
    const LINE_CAP_ROUND: i32 = 2;
    // CombineModeIntersect: keep stroke only inside the glyph path.
    const COMBINE_MODE_INTERSECT: i32 = 1;

    const INTERPOLATION_NEAREST_NEIGHBOR: i32 = 5;
    const INTERPOLATION_HIGH_QUALITY_BICUBIC: i32 = 7;
    const COMPOSITING_MODE_SOURCE_COPY: i32 = 1;
    const COMPOSITING_QUALITY_HIGH_QUALITY: i32 = 2;
    const WRAP_MODE_TILE: i32 = 0;
    const WRAP_MODE_TILE_FLIP_XY: i32 = 3;
    const LINEAR_GRADIENT_HORIZONTAL: i32 = 0;
    const SMOOTHING_NONE: i32 = 3;
    const MATRIX_ORDER_PREPEND: i32 = 0;
    const MATRIX_ORDER_APPEND: i32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PointF {
        x: f32,
        y: f32,
    }

    /// 在设备原点生成不透明的 8×8 GDI＋图案纹理。
    pub(crate) fn device_hatch_tile(
        style: i32,
        foreground: [u8; 3],
        background: [u8; 3],
    ) -> Option<[[u8; 3]; 64]> {
        gdiplus_token()?;
        let argb = |[r, g, b]: [u8; 3]| u32::from_be_bytes([255, r, g, b]);
        let mut pixels = [0u32; 64];
        // 位图只在本作用域借用像素。三种原生对象按与创建相反的顺序释放。
        let painted = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                8,
                8,
                32,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return None;
            }
            let mut graphics = std::ptr::null_mut();
            let painted = if GdipGetImageGraphicsContext(bitmap, &mut graphics) == 0
                && !graphics.is_null()
            {
                let mut brush = std::ptr::null_mut();
                let painted =
                    if GdipCreateHatchBrush(style, argb(foreground), argb(background), &mut brush)
                        == 0
                        && !brush.is_null()
                    {
                        let ok = GdipSetPageUnit(graphics, UNIT_PIXEL) == 0
                            && GdipFillRectangle(graphics, brush, 0.0, 0.0, 8.0, 8.0) == 0;
                        GdipDeleteBrush(brush);
                        ok
                    } else {
                        false
                    };
                GdipDeleteGraphics(graphics);
                painted
            } else {
                false
            };
            GdipDisposeImage(bitmap);
            painted
        };
        (painted && pixels.iter().all(|pixel| pixel >> 24 == 255)).then(|| {
            pixels.map(|pixel| {
                let [_, r, g, b] = pixel.to_be_bytes();
                [r, g, b]
            })
        })
    }

    /// 用 GDI+ 抗锯齿和半像素偏移，填充设备像素矩形里的椭圆。
    /// 回调坐标是页面像素，覆盖率从 0 到 255。
    pub fn fill_device_ellipse(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        mut blend: impl FnMut(i32, i32, u8),
    ) -> bool {
        if w <= 0 || h <= 0 || gdiplus_token().is_none() {
            return false;
        }
        let pad = 2i32;
        let bw = w + pad * 2;
        let bh = h + pad * 2;
        let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF);
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(0xFF00_0000, &mut brush) != 0 || brush.is_null() {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let status =
                GdipFillEllipse(graphics, brush, pad as f32, pad as f32, w as f32, h as f32);
            GdipDeleteBrush(brush);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let red = ((row >> 16) & 0xff) as u8;
                let green = ((row >> 8) & 0xff) as u8;
                let blue = (row & 0xff) as u8;
                if red == 255 && green == 255 && blue == 255 {
                    continue;
                }
                let cov = (255 - u16::from(red))
                    .max(255 - u16::from(green))
                    .max(255 - u16::from(blue))
                    .min(255) as u8;
                if cov == 0 {
                    continue;
                }
                blend(x - pad + px, y - pad + py, cov);
            }
        }
        true
    }

    /// 用与椭圆相同的 GDI+ 抗锯齿和半像素偏移，填充圆角矩形。半径不超过短边的一半。
    pub fn fill_device_round_rect(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: f64,
        mut blend: impl FnMut(i32, i32, u8),
    ) -> bool {
        if w <= 0 || h <= 0 || gdiplus_token().is_none() {
            return false;
        }
        let pad = 2i32;
        let bw = w + pad * 2;
        let bh = h + pad * 2;
        let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
        let max_r = f64::from(w.min(h)) / 2.0;
        let r = radius.clamp(0.0, max_r) as f32;
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF);
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(0xFF00_0000, &mut brush) != 0 || brush.is_null() {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let fx = pad as f32;
            let fy = pad as f32;
            let fw = w as f32;
            let fh = h as f32;
            let status = if r <= 0.0 {
                GdipFillRectangle(graphics, brush, fx, fy, fw, fh)
            } else {
                let d = r * 2.0;
                let mut path = std::ptr::null_mut();
                let ok = GdipCreatePath(0, &mut path) == 0
                    && !path.is_null()
                    && GdipAddPathArc(path, fx, fy, d, d, 180.0, 90.0) == 0
                    && GdipAddPathArc(path, fx + fw - d, fy, d, d, 270.0, 90.0) == 0
                    && GdipAddPathArc(path, fx + fw - d, fy + fh - d, d, d, 0.0, 90.0) == 0
                    && GdipAddPathArc(path, fx, fy + fh - d, d, d, 90.0, 90.0) == 0
                    && GdipClosePathFigure(path) == 0
                    && GdipFillPath(graphics, brush, path) == 0;
                if !path.is_null() {
                    GdipDeletePath(path);
                }
                if ok {
                    0
                } else {
                    1
                }
            };
            GdipDeleteBrush(brush);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let red = ((row >> 16) & 0xff) as u8;
                let green = ((row >> 8) & 0xff) as u8;
                let blue = (row & 0xff) as u8;
                if red == 255 && green == 255 && blue == 255 {
                    continue;
                }
                let cov = (255 - u16::from(red))
                    .max(255 - u16::from(green))
                    .max(255 - u16::from(blue))
                    .min(255) as u8;
                if cov == 0 {
                    continue;
                }
                // Office 16.0 在圆角矩形的竖直直边上是整像素实心：左右列贴着外接矩形，
                // 外侧一列仍是页底。GDI+ FillPath 会把这两列画成约 96% 覆盖。拐角窗口仍用 GDI+ 抗锯齿。
                let wx = x - pad + px;
                let wy = y - pad + py;
                let corner = r.floor() as i32;
                let in_box = wx >= x && wx < x + w && wy >= y && wy < y + h;
                let in_corner = corner > 0
                    && in_box
                    && ((wx < x + corner && wy < y + corner)
                        || (wx >= x + w - corner && wy < y + corner)
                        || (wx < x + corner && wy >= y + h - corner)
                        || (wx >= x + w - corner && wy >= y + h - corner));
                let cov = if in_box && !in_corner { 255 } else { cov };
                blend(wx, wy, cov);
            }
        }
        true
    }

    /// 把不透明纯色圆角矩形画在真实页面坐标上：公开 GDI+ `FillPath`，抗锯齿与半像素偏移，
    /// 实际颜色叠在已有页像素上。不要先在白底上抽覆盖率再混合——那条路径拐角会差 1，
    /// 再对 `floor(r)` 窗外强制 255 还会盖住相切处的抗锯齿。渐变仍走原来的覆盖率回调，不改。
    pub fn fill_device_opaque_round_rect(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: f64,
        color: [u8; 3],
    ) -> bool {
        if w <= 0 || h <= 0 || gdiplus_token().is_none() {
            return false;
        }
        if page_w == 0 || page_h == 0 || rgb.len() != (page_w as usize) * (page_h as usize) * 3 {
            return false;
        }
        let pad = 4i32;
        let origin_x = x.saturating_sub(pad);
        let origin_y = y.saturating_sub(pad);
        let Some(far_x) = x.checked_add(w).and_then(|v| v.checked_add(pad)) else {
            return false;
        };
        let Some(far_y) = y.checked_add(h).and_then(|v| v.checked_add(pad)) else {
            return false;
        };
        let Some(buf_w) = far_x.checked_sub(origin_x).filter(|&v| v > 0) else {
            return false;
        };
        let Some(buf_h) = far_y.checked_sub(origin_y).filter(|&v| v > 0) else {
            return false;
        };
        if buf_w > i32::MAX / 4 || buf_h > i32::MAX / 4 {
            return false;
        }
        let mut pixels = vec![0xFFFF_FFFFu32; (buf_w as usize) * (buf_h as usize)];
        for py in 0..buf_h {
            for px in 0..buf_w {
                let [r, g, b] = page_pixel(rgb, page_w, page_h, origin_x + px, origin_y + py);
                pixels[(py as usize) * (buf_w as usize) + (px as usize)] =
                    0xFF00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
            }
        }
        let argb = 0xFF00_0000
            | (u32::from(color[0]) << 16)
            | (u32::from(color[1]) << 8)
            | u32::from(color[2]);
        let max_r = f64::from(w.min(h)) / 2.0;
        let r = radius.clamp(0.0, max_r) as f32;
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                buf_w,
                buf_h,
                buf_w * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF);
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(argb, &mut brush) != 0 || brush.is_null() {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let translated = GdipTranslateWorldTransform(
                graphics,
                -(origin_x as f32),
                -(origin_y as f32),
                MATRIX_ORDER_PREPEND,
            ) == 0;
            let status = if !translated {
                1
            } else if r <= 0.0 {
                GdipFillRectangle(graphics, brush, x as f32, y as f32, w as f32, h as f32)
            } else {
                let fx = x as f32;
                let fy = y as f32;
                let fw = w as f32;
                let fh = h as f32;
                let d = r * 2.0;
                let mut path = std::ptr::null_mut();
                let ok = GdipCreatePath(0, &mut path) == 0
                    && !path.is_null()
                    && GdipAddPathArc(path, fx, fy, d, d, 180.0, 90.0) == 0
                    && GdipAddPathArc(path, fx + fw - d, fy, d, d, 270.0, 90.0) == 0
                    && GdipAddPathArc(path, fx + fw - d, fy + fh - d, d, d, 0.0, 90.0) == 0
                    && GdipAddPathArc(path, fx, fy + fh - d, d, d, 90.0, 90.0) == 0
                    && GdipClosePathFigure(path) == 0
                    && GdipFillPath(graphics, brush, path) == 0;
                if !path.is_null() {
                    GdipDeletePath(path);
                }
                if ok {
                    0
                } else {
                    1
                }
            };
            GdipDeleteBrush(brush);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..buf_h {
            for px in 0..buf_w {
                let pix = pixels[(py as usize) * (buf_w as usize) + (px as usize)];
                let color = [
                    ((pix >> 16) & 0xff) as u8,
                    ((pix >> 8) & 0xff) as u8,
                    (pix & 0xff) as u8,
                ];
                set_page_pixel(rgb, page_w, page_h, origin_x + px, origin_y + py, color);
            }
        }
        true
    }

    /// 用 GDI+ 抗锯齿画不透明实线斜线。1 像素用无像素偏移，2 像素用半像素偏移。
    /// 与 PowerPoint 16.0 的 `Slide.Export` 对齐。回调坐标是页面像素，覆盖率从 0 到 255。
    pub fn fill_device_line(
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        width_px: i32,
        mut blend: impl FnMut(i32, i32, u8),
    ) -> bool {
        if (width_px != 1 && width_px != 2) || gdiplus_token().is_none() {
            return false;
        }
        let pad = width_px + 3;
        let min_x = x0.min(x1) - pad;
        let min_y = y0.min(y1) - pad;
        let max_x = x0.max(x1) + pad;
        let max_y = y0.max(y1) + pad;
        let bw = max_x - min_x + 1;
        let bh = max_y - min_y + 1;
        if bw <= 0 || bh <= 0 {
            return false;
        }
        let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
        let offset = if width_px == 1 {
            PIXEL_OFFSET_NONE
        } else {
            PIXEL_OFFSET_HALF
        };
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, offset);
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(0xFF00_0000, width_px as f32, UNIT_PIXEL, &mut pen) != 0
                || pen.is_null()
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let status = GdipDrawLine(
                graphics,
                pen,
                (x0 - min_x) as f32,
                (y0 - min_y) as f32,
                (x1 - min_x) as f32,
                (y1 - min_y) as f32,
            );
            GdipDeletePen(pen);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let red = ((row >> 16) & 0xff) as u8;
                let green = ((row >> 8) & 0xff) as u8;
                let blue = (row & 0xff) as u8;
                if red == 255 && green == 255 && blue == 255 {
                    continue;
                }
                let cov = (255 - u16::from(red))
                    .max(255 - u16::from(green))
                    .max(255 - u16::from(blue))
                    .min(255) as u8;
                if cov == 0 {
                    continue;
                }
                blend(min_x + px, min_y + py, cov);
            }
        }
        true
    }

    /// 用 GDI+ 抗锯齿画不透明实线直角折线。1 像素用无像素偏移，2 像素用半像素偏移，圆角接缝，平头线帽。
    /// 与 PowerPoint 16.0 的 `Slide.Export` 对齐。端点可以是分数像素。回调坐标是页面像素，覆盖率从 0 到 255。
    pub fn fill_device_polyline(
        points: &[(f32, f32)],
        width_px: i32,
        mut blend: impl FnMut(i32, i32, u8),
    ) -> bool {
        if (width_px != 1 && width_px != 2) || gdiplus_token().is_none() {
            return false;
        }
        let mut pts = Vec::new();
        for &p in points {
            if pts.last().is_none_or(|q| *q != p) {
                pts.push(p);
            }
        }
        if pts.len() < 2 {
            return false;
        }
        let pad = width_px + 3;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for &(x, y) in &pts {
            if !x.is_finite() || !y.is_finite() {
                return false;
            }
            min_x = min_x.min(x.floor() as i32 - pad);
            min_y = min_y.min(y.floor() as i32 - pad);
            max_x = max_x.max(x.ceil() as i32 + pad);
            max_y = max_y.max(y.ceil() as i32 + pad);
        }
        let bw = max_x.saturating_sub(min_x).saturating_add(1);
        let bh = max_y.saturating_sub(min_y).saturating_add(1);
        if bw <= 0 || bh <= 0 {
            return false;
        }
        let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
        let offset = if width_px == 1 {
            PIXEL_OFFSET_NONE
        } else {
            PIXEL_OFFSET_HALF
        };
        let gdi_pts: Vec<PointF> = pts
            .iter()
            .map(|&(x, y)| PointF {
                x: x - min_x as f32,
                y: y - min_y as f32,
            })
            .collect();
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, offset);
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(0xFF00_0000, width_px as f32, UNIT_PIXEL, &mut pen) != 0
                || pen.is_null()
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
            GdipSetPenStartCap(pen, LINE_CAP_FLAT);
            GdipSetPenEndCap(pen, LINE_CAP_FLAT);
            let status = GdipDrawLines(graphics, pen, gdi_pts.as_ptr(), gdi_pts.len() as i32);
            GdipDeletePen(pen);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let red = ((row >> 16) & 0xff) as u8;
                let green = ((row >> 8) & 0xff) as u8;
                let blue = (row & 0xff) as u8;
                if red == 255 && green == 255 && blue == 255 {
                    continue;
                }
                let cov = (255 - u16::from(red))
                    .max(255 - u16::from(green))
                    .max(255 - u16::from(blue))
                    .min(255) as u8;
                if cov == 0 {
                    continue;
                }
                blend(min_x + px, min_y + py, cov);
            }
        }
        true
    }

    /// 设备路径上的一段直线或三次贝塞尔。坐标是页面像素。
    #[derive(Clone, Copy)]
    pub enum DeviceFillSeg {
        Line {
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
        },
        Cubic {
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
            x3: f32,
            y3: f32,
            x4: f32,
            y4: f32,
        },
    }

    /// 连接符原生渐变画刷：两停点、伽马、TileFlipXY 和 SigmaBell(1,1)。
    pub struct DeviceConnectorGrad {
        pub start: [u8; 3],
        pub end: [u8; 3],
        pub m11: f32,
        pub m12: f32,
        pub m21: f32,
        pub m22: f32,
        pub dx: f32,
        pub dy: f32,
    }

    pub enum DeviceConnectorBrush<'a> {
        Solid([u8; 3]),
        Gradient(&'a DeviceConnectorGrad),
        TextureRows(&'a [[u8; 3]]),
    }

    fn argb_opaque([r, g, b]: [u8; 3]) -> u32 {
        0xFF00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
    }

    /// 用整页原点承载平头、圆连接、抗锯齿及半像素偏移的折线。
    /// 局部位图即使补回整数平移，也会改变某些渐变和边缘覆盖；只在成功后写回 RGB。
    pub fn stroke_device_connector(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        points: &[(f32, f32)],
        width_px: f32,
        source: DeviceConnectorBrush<'_>,
    ) -> bool {
        if page_w == 0
            || page_h == 0
            || points.len() < 2
            || !width_px.is_finite()
            || width_px <= 0.0
            || rgb.len() < (page_w as usize) * (page_h as usize) * 3
            || gdiplus_token().is_none()
        {
            return false;
        }
        if points
            .iter()
            .any(|&(x, y)| !x.is_finite() || !y.is_finite())
        {
            return false;
        }
        let mut pixels: Vec<u32> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .map(argb_opaque)
            .collect();
        // 纹理宽 1、高为周期。借用的像素保留至纹理笔、画刷和位图全部释放。
        let mut tex_pixels: Vec<u32> = match &source {
            DeviceConnectorBrush::TextureRows(rows) if !rows.is_empty() => {
                rows.iter().copied().map(argb_opaque).collect()
            }
            DeviceConnectorBrush::TextureRows(_) => return false,
            _ => Vec::new(),
        };
        let Ok(tex_height) = i32::try_from(tex_pixels.len()) else {
            return false;
        };
        let gdi_pts: Vec<PointF> = points.iter().map(|&(x, y)| PointF { x, y }).collect();
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                page_w as i32,
                page_h as i32,
                (page_w as i32) * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipBitmapSetResolution(bitmap, 96.0, 96.0) != 0
                || GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0
                || graphics.is_null()
            {
                GdipDisposeImage(bitmap);
                return false;
            }
            if GdipSetPageUnit(graphics, UNIT_PIXEL) != 0
                || GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) != 0
                || GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) != 0
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut brush = std::ptr::null_mut();
            let mut matrix = std::ptr::null_mut();
            let mut tex_bitmap = std::ptr::null_mut();
            let mut pen = std::ptr::null_mut();
            let ready = match source {
                DeviceConnectorBrush::Gradient(grad) => {
                    let rect = RectF {
                        x: 0.0,
                        y: -512.0,
                        w: 1024.0,
                        h: 1024.0,
                    };
                    GdipCreateLineBrushFromRect(
                        &rect,
                        argb_opaque(grad.start),
                        argb_opaque(grad.end),
                        LINEAR_GRADIENT_HORIZONTAL,
                        WRAP_MODE_TILE_FLIP_XY,
                        &mut brush,
                    ) == 0
                        && !brush.is_null()
                        && GdipSetLineWrapMode(brush, WRAP_MODE_TILE_FLIP_XY) == 0
                        && GdipSetLineGammaCorrection(brush, 1) == 0
                        && GdipSetLineSigmaBlend(brush, 1.0, 1.0) == 0
                        && GdipCreateMatrix2(
                            grad.m11,
                            grad.m12,
                            grad.m21,
                            grad.m22,
                            grad.dx,
                            grad.dy,
                            &mut matrix,
                        ) == 0
                        && !matrix.is_null()
                        && GdipSetLineTransform(brush, matrix) == 0
                        && GdipCreatePen2(brush, width_px, UNIT_PIXEL, &mut pen) == 0
                        && !pen.is_null()
                }
                DeviceConnectorBrush::Solid(color) => {
                    GdipCreatePen1(argb_opaque(color), width_px, UNIT_PIXEL, &mut pen) == 0
                        && !pen.is_null()
                }
                DeviceConnectorBrush::TextureRows(_) => {
                    GdipCreateBitmapFromScan0(
                        1,
                        tex_height,
                        4,
                        PIXEL_FORMAT_32BPP_ARGB,
                        tex_pixels.as_mut_ptr().cast(),
                        &mut tex_bitmap,
                    ) == 0
                        && !tex_bitmap.is_null()
                        && GdipBitmapSetResolution(tex_bitmap, 96.0, 96.0) == 0
                        && GdipCreateTexture(tex_bitmap, WRAP_MODE_TILE, &mut brush) == 0
                        && !brush.is_null()
                        && GdipSetTextureWrapMode(brush, WRAP_MODE_TILE) == 0
                        && GdipCreatePen2(brush, width_px, UNIT_PIXEL, &mut pen) == 0
                        && !pen.is_null()
                }
            };
            let stroked = ready
                && GdipSetPenLineJoin(pen, LINE_JOIN_ROUND) == 0
                && GdipSetPenStartCap(pen, LINE_CAP_FLAT) == 0
                && GdipSetPenEndCap(pen, LINE_CAP_FLAT) == 0
                && GdipDrawLines(graphics, pen, gdi_pts.as_ptr(), gdi_pts.len() as i32) == 0;
            if !pen.is_null() {
                GdipDeletePen(pen);
            }
            if !brush.is_null() {
                GdipDeleteBrush(brush);
            }
            if !matrix.is_null() {
                GdipDeleteMatrix(matrix);
            }
            if !tex_bitmap.is_null() {
                GdipDisposeImage(tex_bitmap);
            }
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            stroked
        };
        if !drawn {
            return false;
        }
        for (dest, px) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
            let [_, r, g, b] = px.to_be_bytes();
            *dest = [r, g, b];
        }
        true
    }

    /// 在已铺好的页面 RGB 上画圆角连接的闭合多边形。
    /// 调用方提供已经计入相位的设备顶点；原生失败不改 RGB。
    pub fn stroke_device_closed_polygon(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        points: &[(f32, f32)],
        width_px: i32,
        color: [u8; 3],
    ) -> bool {
        let Some(stride) = i32::try_from(page_w).ok().and_then(|w| w.checked_mul(4)) else {
            return false;
        };
        let Ok(device_h) = i32::try_from(page_h) else {
            return false;
        };
        let Some(expected_len) = (page_w as usize)
            .checked_mul(page_h as usize)
            .and_then(|n| n.checked_mul(3))
        else {
            return false;
        };
        let Ok(point_count) = i32::try_from(points.len()) else {
            return false;
        };
        if stride == 0
            || device_h == 0
            || points.len() < 3
            || (width_px != 1 && width_px != 2)
            || rgb.len() != expected_len
            || gdiplus_token().is_none()
        {
            return false;
        }
        if points
            .iter()
            .any(|&(x, y)| !x.is_finite() || !y.is_finite())
        {
            return false;
        }
        let mut pixels: Vec<u32> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .map(argb_opaque)
            .collect();
        let gdi_pts: Vec<PointF> = points.iter().map(|&(x, y)| PointF { x, y }).collect();
        // 保留预设路径的重合拐点。同一闭合路径不能拆成各边分别抗锯齿。
        let mut types = vec![1; points.len()];
        types[0] = 0;
        types[points.len() - 1] = 0x81;
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                page_w as i32,
                device_h,
                stride,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipBitmapSetResolution(bitmap, 96.0, 96.0) != 0
                || GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0
                || graphics.is_null()
            {
                GdipDisposeImage(bitmap);
                return false;
            }
            if GdipSetPageUnit(graphics, UNIT_PIXEL) != 0
                || GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) != 0
                || GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) != 0
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut pen = std::ptr::null_mut();
            let mut path = std::ptr::null_mut();
            let stroked = GdipCreatePen1(argb_opaque(color), width_px as f32, UNIT_PIXEL, &mut pen)
                == 0
                && !pen.is_null()
                && GdipSetPenLineJoin(pen, LINE_JOIN_ROUND) == 0
                && GdipCreatePath2(gdi_pts.as_ptr(), types.as_ptr(), point_count, 0, &mut path)
                    == 0
                && !path.is_null()
                && GdipDrawPath(graphics, pen, path) == 0;
            if !path.is_null() {
                GdipDeletePath(path);
            }
            if !pen.is_null() {
                GdipDeletePen(pen);
            }
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            stroked
        };
        if !drawn {
            return false;
        }
        for (dest, px) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
            let [_, r, g, b] = px.to_be_bytes();
            *dest = [r, g, b];
        }
        true
    }

    /// 在已铺好的页面 RGB 上，用逻辑坐标、世界单位笔宽和等比矩阵画不透明圆头折线。
    /// 顶点须保留逻辑最小值；矩阵负责比例和平移。覆盖模式为 AntiAlias8x4（值 4）和半像素偏移。
    pub fn stroke_logical_ink(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        points: &[(f32, f32)],
        width_logical: f32,
        color: [u8; 3],
        scale: f32,
        tx: f32,
        ty: f32,
    ) -> bool {
        if page_w == 0
            || page_h == 0
            || points.len() < 2
            || !width_logical.is_finite()
            || width_logical <= 0.0
            || !scale.is_finite()
            || scale <= 0.0
            || !tx.is_finite()
            || !ty.is_finite()
            || rgb.len() < (page_w as usize) * (page_h as usize) * 3
            || gdiplus_token().is_none()
        {
            return false;
        }
        if points
            .iter()
            .any(|&(x, y)| !x.is_finite() || !y.is_finite())
        {
            return false;
        }
        let mut pixels: Vec<u32> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .map(argb_opaque)
            .collect();
        let gdi_pts: Vec<PointF> = points.iter().map(|&(x, y)| PointF { x, y }).collect();
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                page_w as i32,
                page_h as i32,
                (page_w as i32) * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipBitmapSetResolution(bitmap, 96.0, 96.0) != 0
                || GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0
                || graphics.is_null()
            {
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut matrix = std::ptr::null_mut();
            let mut pen = std::ptr::null_mut();
            let ready = GdipSetPageUnit(graphics, UNIT_PIXEL) == 0
                && GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) == 0
                && GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) == 0
                && GdipCreateMatrix2(scale, 0.0, 0.0, scale, tx * scale, ty * scale, &mut matrix)
                    == 0
                && !matrix.is_null()
                && GdipSetWorldTransform(graphics, matrix) == 0
                && GdipCreatePen1(argb_opaque(color), width_logical, UNIT_WORLD, &mut pen) == 0
                && !pen.is_null()
                && GdipSetPenLineJoin(pen, LINE_JOIN_ROUND) == 0
                && GdipSetPenStartCap(pen, LINE_CAP_ROUND) == 0
                && GdipSetPenEndCap(pen, LINE_CAP_ROUND) == 0
                && GdipDrawLines(graphics, pen, gdi_pts.as_ptr(), gdi_pts.len() as i32) == 0;
            if !pen.is_null() {
                GdipDeletePen(pen);
            }
            if !matrix.is_null() {
                GdipDeleteMatrix(matrix);
            }
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            ready
        };
        if !drawn {
            return false;
        }
        for (dest, px) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
            let [_, r, g, b] = px.to_be_bytes();
            *dest = [r, g, b];
        }
        true
    }

    /// Medium Style 4 默认网格：整页画布、像素单位、AntiAlias8x4、半像素偏移、不透明平头笔。
    /// 每段是 `(x1, y1, x2, y2, 线宽)`，按调用方顺序逐段描，失败时不改传入的 RGB。
    pub fn stroke_ms4_default_grid(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        dpi: f32,
        color: [u8; 3],
        segs: &[(f32, f32, f32, f32, f32)],
    ) -> bool {
        let (Ok(w), Ok(h)) = (i32::try_from(page_w), i32::try_from(page_h)) else {
            return false;
        };
        let Some(stride) = w.checked_mul(4) else {
            return false;
        };
        let Some(count) = (page_w as usize).checked_mul(page_h as usize) else {
            return false;
        };
        if w == 0
            || h == 0
            || !dpi.is_finite()
            || dpi <= 0.0
            || count.checked_mul(3) != Some(rgb.len())
            || segs.is_empty()
            || gdiplus_token().is_none()
        {
            return false;
        }
        if segs.iter().any(|&(x1, y1, x2, y2, w)| {
            !x1.is_finite()
                || !y1.is_finite()
                || !x2.is_finite()
                || !y2.is_finite()
                || !w.is_finite()
                || w <= 0.0
        }) {
            return false;
        }
        // 保留整页原点和裁剪边界；局部位图会改变分数位置的覆盖率。
        let mut pixels = Vec::new();
        if pixels.try_reserve_exact(count).is_err() {
            return false;
        }
        pixels.extend(rgb.as_chunks::<3>().0.iter().copied().map(argb_opaque));
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                w,
                h,
                stride,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipBitmapSetResolution(bitmap, dpi, dpi) != 0
                || GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0
                || graphics.is_null()
            {
                GdipDisposeImage(bitmap);
                return false;
            }
            if GdipSetPageUnit(graphics, UNIT_PIXEL) != 0
                || GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) != 0
                || GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) != 0
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut ok = true;
            let mut pens: Vec<(u32, *mut c_void)> = Vec::new();
            for &(x1, y1, x2, y2, width) in segs {
                let key = width.to_bits();
                let pen = if let Some((_, pen)) = pens.iter().find(|(bits, _)| *bits == key) {
                    *pen
                } else {
                    let mut pen = std::ptr::null_mut();
                    if GdipCreatePen1(argb_opaque(color), width, UNIT_PIXEL, &mut pen) != 0
                        || pen.is_null()
                        || GdipSetPenStartCap(pen, LINE_CAP_FLAT) != 0
                        || GdipSetPenEndCap(pen, LINE_CAP_FLAT) != 0
                    {
                        if !pen.is_null() {
                            GdipDeletePen(pen);
                        }
                        ok = false;
                        break;
                    }
                    pens.push((key, pen));
                    pen
                };
                if GdipDrawLine(graphics, pen, x1, y1, x2, y2) != 0 {
                    ok = false;
                    break;
                }
            }
            for (_, pen) in pens {
                GdipDeletePen(pen);
            }
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            ok
        };
        if !drawn {
            return false;
        }
        for (dest, px) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
            let [_, r, g, b] = px.to_be_bytes();
            *dest = [r, g, b];
        }
        true
    }

    /// 用 GDI+ 抗锯齿和半像素偏移，把多条闭合轮廓一次按交替规则填进页面 RGB。
    pub fn fill_device_alternate_figures(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        figures: &[Vec<DeviceFillSeg>],
        color: [u8; 3],
    ) -> bool {
        if page_w == 0
            || page_h == 0
            || figures.is_empty()
            || rgb.len() < (page_w as usize) * (page_h as usize) * 3
            || gdiplus_token().is_none()
        {
            return false;
        }
        let n = (page_w as usize) * (page_h as usize);
        let mut pixels = vec![0u32; n];
        for (i, px) in pixels.iter_mut().enumerate() {
            let o = i * 3;
            *px = 0xFF00_0000
                | (u32::from(rgb[o]) << 16)
                | (u32::from(rgb[o + 1]) << 8)
                | u32::from(rgb[o + 2]);
        }
        let argb = 0xFF00_0000
            | (u32::from(color[0]) << 16)
            | (u32::from(color[1]) << 8)
            | u32::from(color[2]);
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                page_w as i32,
                page_h as i32,
                (page_w as i32) * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipBitmapSetResolution(bitmap, 96.0, 96.0) != 0
                || GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0
                || graphics.is_null()
            {
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut brush = std::ptr::null_mut();
            if GdipSetPageUnit(graphics, UNIT_PIXEL) != 0
                || GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) != 0
                || GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) != 0
                || GdipCreateSolidFill(argb, &mut brush) != 0
                || brush.is_null()
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let mut path = std::ptr::null_mut();
            // FillModeAlternate = 0，内外轮廓一次交替填充，不把两次覆盖相减。
            let mut ok = GdipCreatePath(0, &mut path) == 0 && !path.is_null();
            if ok {
                for figure in figures {
                    if figure.is_empty() {
                        ok = false;
                        break;
                    }
                    if GdipStartPathFigure(path) != 0 {
                        ok = false;
                        break;
                    }
                    for seg in figure {
                        let status = match *seg {
                            DeviceFillSeg::Line { x1, y1, x2, y2 } => {
                                GdipAddPathLine(path, x1, y1, x2, y2)
                            }
                            DeviceFillSeg::Cubic {
                                x1,
                                y1,
                                x2,
                                y2,
                                x3,
                                y3,
                                x4,
                                y4,
                            } => GdipAddPathBezier(path, x1, y1, x2, y2, x3, y3, x4, y4),
                        };
                        if status != 0 {
                            ok = false;
                            break;
                        }
                    }
                    if !ok || GdipClosePathFigure(path) != 0 {
                        ok = false;
                        break;
                    }
                }
            }
            let filled = ok && GdipFillPath(graphics, brush, path) == 0;
            if !path.is_null() {
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            filled
        };
        if !drawn {
            return false;
        }
        for (i, px) in pixels.iter().enumerate() {
            let o = i * 3;
            rgb[o] = ((px >> 16) & 0xff) as u8;
            rgb[o + 1] = ((px >> 8) & 0xff) as u8;
            rgb[o + 2] = (px & 0xff) as u8;
        }
        true
    }

    /// 用 GDI+ 抗锯齿画不透明实线三次贝塞尔连接符。1 像素用无像素偏移，2 像素用半像素偏移，圆角接缝，平头线帽。
    /// 与 PowerPoint 16.0 的 `Slide.Export` 对齐。控制点按 EMU 整数运算后再换成分数像素。回调坐标是页面像素，覆盖率从 0 到 255。
    /// `points` 的个数必须是 4、7、10…（一段或首尾相接的多段三次贝塞尔）。
    pub fn fill_device_beziers(
        points: &[(f32, f32)],
        width_px: i32,
        mut blend: impl FnMut(i32, i32, u8),
    ) -> bool {
        if (width_px != 1 && width_px != 2) || gdiplus_token().is_none() {
            return false;
        }
        if points.len() < 4 || !(points.len() - 1).is_multiple_of(3) {
            return false;
        }
        let pad = width_px + 3;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for &(x, y) in points {
            if !x.is_finite() || !y.is_finite() {
                return false;
            }
            min_x = min_x.min(x.floor() as i32 - pad);
            min_y = min_y.min(y.floor() as i32 - pad);
            max_x = max_x.max(x.ceil() as i32 + pad);
            max_y = max_y.max(y.ceil() as i32 + pad);
        }
        let bw = max_x.saturating_sub(min_x).saturating_add(1);
        let bh = max_y.saturating_sub(min_y).saturating_add(1);
        if bw <= 0 || bh <= 0 {
            return false;
        }
        let mut pixels = vec![0xFFFF_FFFFu32; (bw as usize) * (bh as usize)];
        let offset = if width_px == 1 {
            PIXEL_OFFSET_NONE
        } else {
            PIXEL_OFFSET_HALF
        };
        let gdi_pts: Vec<PointF> = points
            .iter()
            .map(|&(x, y)| PointF {
                x: x - min_x as f32,
                y: y - min_y as f32,
            })
            .collect();
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, offset);
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(0xFF00_0000, width_px as f32, UNIT_PIXEL, &mut pen) != 0
                || pen.is_null()
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
            GdipSetPenStartCap(pen, LINE_CAP_FLAT);
            GdipSetPenEndCap(pen, LINE_CAP_FLAT);
            let status = GdipDrawBeziers(graphics, pen, gdi_pts.as_ptr(), gdi_pts.len() as i32);
            GdipDeletePen(pen);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let red = ((row >> 16) & 0xff) as u8;
                let green = ((row >> 8) & 0xff) as u8;
                let blue = (row & 0xff) as u8;
                if red == 255 && green == 255 && blue == 255 {
                    continue;
                }
                let cov = (255 - u16::from(red))
                    .max(255 - u16::from(green))
                    .max(255 - u16::from(blue))
                    .min(255) as u8;
                if cov == 0 {
                    continue;
                }
                blend(min_x + px, min_y + py, cov);
            }
        }
        true
    }

    /// 用 GDI+ 抗锯齿画不透明实线直角矩形描边。可带不透明实心填充。
    /// 1 像素用无像素偏移，2 像素用半像素偏移，圆角接缝，平头线帽。
    /// 外角半透明像素要叠在页面已有底色上，因此位图从目标像素初始化，再写回。
    /// 与 PowerPoint 16.0 的 `Slide.Export` 对齐。
    pub fn fill_device_stroked_rect(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        fill: Option<[u8; 3]>,
        stroke: [u8; 3],
        width_px: i32,
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
    ) -> bool {
        if (width_px != 1 && width_px != 2) || w <= 0 || h <= 0 || gdiplus_token().is_none() {
            return false;
        }
        let pad = width_px + 3;
        let min_x = x.saturating_sub(pad);
        let min_y = y.saturating_sub(pad);
        let max_x = x.saturating_add(w).saturating_add(pad);
        let max_y = y.saturating_add(h).saturating_add(pad);
        let bw = max_x.saturating_sub(min_x).saturating_add(1);
        let bh = max_y.saturating_sub(min_y).saturating_add(1);
        if bw <= 0 || bh <= 0 {
            return false;
        }
        let mut pixels = vec![0u32; (bw as usize) * (bh as usize)];
        for py in 0..bh {
            for px in 0..bw {
                let color = page_pixel(rgb, page_w, page_h, min_x + px, min_y + py);
                pixels[py as usize * bw as usize + px as usize] = 0xFF00_0000
                    | (u32::from(color[0]) << 16)
                    | (u32::from(color[1]) << 8)
                    | u32::from(color[2]);
            }
        }
        let offset = if width_px == 1 {
            PIXEL_OFFSET_NONE
        } else {
            PIXEL_OFFSET_HALF
        };
        let fx = (x - min_x) as f32;
        let fy = (y - min_y) as f32;
        let fw = w as f32;
        let fh = h as f32;
        let stroke_argb = 0xFF00_0000
            | (u32::from(stroke[0]) << 16)
            | (u32::from(stroke[1]) << 8)
            | u32::from(stroke[2]);
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                bh,
                bw * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, offset);
            if let Some(fill) = fill {
                let fill_argb = 0xFF00_0000
                    | (u32::from(fill[0]) << 16)
                    | (u32::from(fill[1]) << 8)
                    | u32::from(fill[2]);
                let mut brush = std::ptr::null_mut();
                if GdipCreateSolidFill(fill_argb, &mut brush) != 0 || brush.is_null() {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
                let status = GdipFillRectangle(graphics, brush, fx, fy, fw, fh);
                GdipDeleteBrush(brush);
                if status != 0 {
                    GdipDeleteGraphics(graphics);
                    GdipDisposeImage(bitmap);
                    return false;
                }
            }
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(stroke_argb, width_px as f32, UNIT_PIXEL, &mut pen) != 0
                || pen.is_null()
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
            GdipSetPenStartCap(pen, LINE_CAP_FLAT);
            GdipSetPenEndCap(pen, LINE_CAP_FLAT);
            let status = GdipDrawRectangle(graphics, pen, fx, fy, fw, fh);
            GdipDeletePen(pen);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            status == 0
        };
        if !drawn {
            return false;
        }
        for py in 0..bh {
            for px in 0..bw {
                let row = pixels[py as usize * bw as usize + px as usize];
                let color = [
                    ((row >> 16) & 0xff) as u8,
                    ((row >> 8) & 0xff) as u8,
                    (row & 0xff) as u8,
                ];
                set_page_pixel(rgb, page_w, page_h, min_x + px, min_y + py, color);
            }
        }
        true
    }

    /// 用不透明纯色填充绕中心顺时针旋转的矩形。
    /// 公开 GDI+：`TranslateTransform` 到中心、`RotateTransform`、`FillRectangle`，
    /// 加上已有形状路径里的抗锯齿和半像素偏移。必须画在真实页面坐标上。
    pub fn fill_device_rotated_rect(
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        deg: f32,
        color: [u8; 3],
    ) -> bool {
        if w <= 0.0 || h <= 0.0 || !w.is_finite() || !h.is_finite() || !deg.is_finite() {
            return false;
        }
        if !x.is_finite() || !y.is_finite() || gdiplus_token().is_none() {
            return false;
        }
        if page_w == 0 || page_h == 0 || rgb.len() != (page_w as usize) * (page_h as usize) * 3 {
            return false;
        }
        let (min_x, min_y, max_x, max_y) = rotated_rect_bounds(x, y, w, h, deg);
        let pad = 4.0;
        let origin_x = (min_x - pad).floor() as i32;
        let origin_y = (min_y - pad).floor() as i32;
        let far_x = (max_x + pad).ceil() as i32;
        let far_y = (max_y + pad).ceil() as i32;
        let Some(buf_w) = far_x.checked_sub(origin_x).filter(|&v| v > 0) else {
            return false;
        };
        let Some(buf_h) = far_y.checked_sub(origin_y).filter(|&v| v > 0) else {
            return false;
        };
        if buf_w > i32::MAX / 4 || buf_h > i32::MAX / 4 {
            return false;
        }
        let mut pixels = vec![0xFFFF_FFFFu32; (buf_w as usize) * (buf_h as usize)];
        for py in 0..buf_h {
            for px in 0..buf_w {
                let [r, g, b] = page_pixel(rgb, page_w, page_h, origin_x + px, origin_y + py);
                pixels[(py as usize) * (buf_w as usize) + (px as usize)] =
                    0xFF00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
            }
        }
        let argb = 0xFF00_0000
            | (u32::from(color[0]) << 16)
            | (u32::from(color[1]) << 8)
            | u32::from(color[2]);
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let drawn = unsafe {
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                buf_w,
                buf_h,
                buf_w * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                pixels.as_mut_ptr().cast(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return false;
            }
            GdipBitmapSetResolution(bitmap, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return false;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF);
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(argb, &mut brush) != 0 || brush.is_null() {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return false;
            }
            let ok = GdipTranslateWorldTransform(
                graphics,
                -(origin_x as f32),
                -(origin_y as f32),
                MATRIX_ORDER_PREPEND,
            ) == 0
                && GdipTranslateWorldTransform(graphics, cx, cy, MATRIX_ORDER_PREPEND) == 0
                && GdipRotateWorldTransform(graphics, deg, MATRIX_ORDER_PREPEND) == 0
                && GdipFillRectangle(graphics, brush, -w / 2.0, -h / 2.0, w, h) == 0;
            GdipDeleteBrush(brush);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            ok
        };
        if !drawn {
            return false;
        }
        for py in 0..buf_h {
            for px in 0..buf_w {
                let pix = pixels[(py as usize) * (buf_w as usize) + (px as usize)];
                let color = [
                    ((pix >> 16) & 0xff) as u8,
                    ((pix >> 8) & 0xff) as u8,
                    (pix & 0xff) as u8,
                ];
                set_page_pixel(rgb, page_w, page_h, origin_x + px, origin_y + py, color);
            }
        }
        true
    }

    fn rotated_rect_bounds(x: f32, y: f32, w: f32, h: f32, deg: f32) -> (f32, f32, f32, f32) {
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let rad = (deg as f64).to_radians();
        let (c, s) = (rad.cos() as f32, rad.sin() as f32);
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (px, py) in corners {
            let dx = px - cx;
            let dy = py - cy;
            let nx = cx + dx * c + dy * s;
            let ny = cy - dx * s + dy * c;
            min_x = min_x.min(nx);
            min_y = min_y.min(ny);
            max_x = max_x.max(nx);
            max_y = max_y.max(ny);
        }
        (min_x, min_y, max_x, max_y)
    }

    /// 用公开 GDI+ HighQualityBicubic、TileFlipXY 与半像素偏移放大 RGBA 源图。
    /// 失败或尚未启动 GDI+ 时返回 None。1:1 拷贝与不支持的缩小由调用方处理。
    pub fn scale_device_rgba(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        scale_device_rgba_window(src, src_w, src_h, 0, 0, src_w, src_h, 0, 0, dest_w, dest_h)
    }

    /// 从整张源图的窗口 `sx,sy,sw,sh` 放大到 `dest_w×dest_h`。
    /// 按页面上的真实目标原点 `dest_x,dest_y` 进入 GDI+（公开的 `PixelOffsetMode.Half`
    /// 与 `DrawImage` 目标矩形相位在目标位图/Graphics 坐标系里）。先抽出裁剪窗口，
    /// 或画在 (0,0) 的紧位图，会对不上部分裁剪倍率。这不是针对某个 dest_y 的特判。
    /// 返回直通 RGBA，供既有调用方继续使用。
    pub fn scale_device_rgba_window(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: u32,
        sy: u32,
        sw: u32,
        sh: u32,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        if sw == 0
            || sh == 0
            || sx.checked_add(sw).is_none_or(|end| end > src_w)
            || sy.checked_add(sh).is_none_or(|end| end > src_h)
        {
            return None;
        }
        scale_device_window_impl(
            src, src_w, src_h, sx as f32, sy as f32, sw as f32, sh as f32, dest_x, dest_y, dest_w,
            dest_h, false,
        )
    }

    /// 与 [`scale_device_rgba_window`] 同一套采样，但目标位图保留预乘颜色，不做反预乘。
    pub fn scale_device_pargb_window(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: u32,
        sy: u32,
        sw: u32,
        sh: u32,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        if sw == 0
            || sh == 0
            || sx.checked_add(sw).is_none_or(|end| end > src_w)
            || sy.checked_add(sh).is_none_or(|end| end > src_h)
        {
            return None;
        }
        scale_device_window_impl(
            src, src_w, src_h, sx as f32, sy as f32, sw as f32, sh as f32, dest_x, dest_y, dest_w,
            dest_h, true,
        )
    }

    /// 未裁整图缩放到目标尺寸，返回预乘 RGBA。
    pub fn scale_device_pargb(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        scale_device_pargb_window(src, src_w, src_h, 0, 0, src_w, src_h, 0, 0, dest_w, dest_h)
    }

    /// 从源图的浮点窗口放大到 dest_w×dest_h。
    /// 供 PPT 对不齐的 srcRect 裁剪使用。整数窗口仍走 scale_device_rgba_window，避免改已验收路径。
    pub fn scale_device_rgba_window_f(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
        sw: f64,
        sh: f64,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        if !(sw.is_finite() && sh.is_finite() && sx.is_finite() && sy.is_finite())
            || sw <= 0.0
            || sh <= 0.0
        {
            return None;
        }
        scale_device_window_impl(
            src, src_w, src_h, sx as f32, sy as f32, sw as f32, sh as f32, dest_x, dest_y, dest_w,
            dest_h, false,
        )
    }

    /// 浮点窗口缩放，目标保留预乘颜色。
    pub fn scale_device_pargb_window_f(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
        sw: f64,
        sh: f64,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
    ) -> Option<Vec<u8>> {
        if !(sw.is_finite() && sh.is_finite() && sx.is_finite() && sy.is_finite())
            || sw <= 0.0
            || sh <= 0.0
        {
            return None;
        }
        scale_device_window_impl(
            src, src_w, src_h, sx as f32, sy as f32, sw as f32, sh as f32, dest_x, dest_y, dest_w,
            dest_h, true,
        )
    }

    /// 共用 GDI+ 窗口缩放。`dest_pargb` 为真时目标用 32bppPARGB，读回预乘字节；为假时保持原来的直通 ARGB。
    fn scale_device_window_impl(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f32,
        sy: f32,
        sw: f32,
        sh: f32,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
        dest_pargb: bool,
    ) -> Option<Vec<u8>> {
        if src_w == 0 || src_h == 0 || dest_w == 0 || dest_h == 0 {
            return None;
        }
        if src_w > i32::MAX as u32
            || src_h > i32::MAX as u32
            || dest_w > i32::MAX as u32
            || dest_h > i32::MAX as u32
        {
            return None;
        }
        if src.len() != (src_w as usize) * (src_h as usize) * 4 {
            return None;
        }
        gdiplus_token()?;
        let origin_x = dest_x.min(0);
        let origin_y = dest_y.min(0);
        let draw_x = dest_x.checked_sub(origin_x)?;
        let draw_y = dest_y.checked_sub(origin_y)?;
        let buf_w = (draw_x as u64).checked_add(u64::from(dest_w))?;
        let buf_h = (draw_y as u64).checked_add(u64::from(dest_h))?;
        if buf_w > i32::MAX as u64 || buf_h > i32::MAX as u64 {
            return None;
        }
        let buf_w = buf_w as u32;
        let buf_h = buf_h as u32;
        let img_w = src_w as i32;
        let img_h = src_h as i32;
        let bw = buf_w as i32;
        let buf_hi = buf_h as i32;
        let dest_format = if dest_pargb {
            PIXEL_FORMAT_32BPP_PARGB
        } else {
            PIXEL_FORMAT_32BPP_ARGB
        };
        // 源始终按直通 ARGB 交给 GDI+，不把同一份缓存再标成预乘。
        let mut src_pixels = vec![0u32; (src_w as usize) * (src_h as usize)];
        for (i, chunk) in src.as_chunks::<4>().0.iter().enumerate() {
            src_pixels[i] = (u32::from(chunk[3]) << 24)
                | (u32::from(chunk[0]) << 16)
                | (u32::from(chunk[1]) << 8)
                | u32::from(chunk[2]);
        }
        let mut dest_pixels = vec![0u32; (buf_w as usize) * (buf_h as usize)];
        let ok = unsafe {
            let mut src_bmp = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                img_w,
                img_h,
                img_w * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                src_pixels.as_mut_ptr().cast(),
                &mut src_bmp,
            ) != 0
                || src_bmp.is_null()
            {
                return None;
            }
            GdipBitmapSetResolution(src_bmp, 96.0, 96.0);
            let mut dest_bmp = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                bw,
                buf_hi,
                bw * 4,
                dest_format,
                dest_pixels.as_mut_ptr().cast(),
                &mut dest_bmp,
            ) != 0
                || dest_bmp.is_null()
            {
                GdipDisposeImage(src_bmp);
                return None;
            }
            GdipBitmapSetResolution(dest_bmp, 96.0, 96.0);
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(dest_bmp, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(dest_bmp);
                GdipDisposeImage(src_bmp);
                return None;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_NONE);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF);
            GdipSetInterpolationMode(graphics, INTERPOLATION_HIGH_QUALITY_BICUBIC);
            GdipSetCompositingMode(graphics, COMPOSITING_MODE_SOURCE_COPY);
            GdipSetCompositingQuality(graphics, COMPOSITING_QUALITY_HIGH_QUALITY);
            let mut attrs = std::ptr::null_mut();
            if GdipCreateImageAttributes(&mut attrs) != 0 || attrs.is_null() {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(dest_bmp);
                GdipDisposeImage(src_bmp);
                return None;
            }
            GdipSetImageAttributesWrapMode(attrs, WRAP_MODE_TILE_FLIP_XY, 0, 0);
            let status = GdipDrawImageRectRect(
                graphics,
                src_bmp,
                draw_x as f32,
                draw_y as f32,
                dest_w as f32,
                dest_h as f32,
                sx,
                sy,
                sw,
                sh,
                UNIT_PIXEL,
                attrs,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            GdipDisposeImageAttributes(attrs);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(dest_bmp);
            GdipDisposeImage(src_bmp);
            status == 0
        };
        if !ok {
            return None;
        }
        let buf_w_us = buf_w as usize;
        let dw_us = dest_w as usize;
        let mut out = Vec::with_capacity(dw_us * (dest_h as usize) * 4);
        for row in 0..dest_h as usize {
            let start = (draw_y as usize + row) * buf_w_us + draw_x as usize;
            for px in dest_pixels[start..start + dw_us].iter().copied() {
                out.push(((px >> 16) & 0xff) as u8);
                out.push(((px >> 8) & 0xff) as u8);
                out.push((px & 0xff) as u8);
                out.push(((px >> 24) & 0xff) as u8);
            }
        }
        Some(out)
    }

    fn page_pixel(rgb: &[u8], page_w: u32, page_h: u32, x: i32, y: i32) -> [u8; 3] {
        if x < 0 || y < 0 || x >= page_w as i32 || y >= page_h as i32 {
            return [255, 255, 255];
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        if i + 2 >= rgb.len() {
            return [255, 255, 255];
        }
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    }

    fn set_page_pixel(rgb: &mut [u8], page_w: u32, page_h: u32, x: i32, y: i32, color: [u8; 3]) {
        if x < 0 || y < 0 || x >= page_w as i32 || y >= page_h as i32 {
            return;
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        if i + 2 >= rgb.len() {
            return;
        }
        rgb[i..i + 3].copy_from_slice(&color);
    }

    /// 用 GDI+ 把 JPEG / GIF / BMP / TIFF 等栅格图解码成 RGBA。失败或尚未启动时返回 None。
    pub fn decode_device_raster(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if bytes.is_empty() {
            return None;
        }
        gdiplus_token()?;
        let mut dest_pixels = Vec::new();
        let mut width = 0u32;
        let mut height = 0u32;
        let ok = unsafe {
            const GMEM_MOVEABLE: u32 = 0x0002;
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if handle.is_null() {
                return None;
            }
            let locked = GlobalLock(handle);
            if locked.is_null() {
                GlobalFree(handle);
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast(), bytes.len());
            GlobalUnlock(handle);
            let mut stream = std::ptr::null_mut();
            if CreateStreamOnHGlobal(handle, 1, &mut stream) != 0 || stream.is_null() {
                GlobalFree(handle);
                return None;
            }
            let mut image = std::ptr::null_mut();
            let loaded = GdipLoadImageFromStream(stream, &mut image);
            release_com(stream);
            if loaded != 0 || image.is_null() {
                return None;
            }
            if GdipGetImageWidth(image, &mut width) != 0
                || GdipGetImageHeight(image, &mut height) != 0
                || width == 0
                || height == 0
                || width > 4096
                || height > 4096
            {
                GdipDisposeImage(image);
                return None;
            }
            dest_pixels.resize((width as usize) * (height as usize), 0);
            let mut dest_bmp = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                width as i32,
                height as i32,
                (width as i32) * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                dest_pixels.as_mut_ptr().cast(),
                &mut dest_bmp,
            ) != 0
                || dest_bmp.is_null()
            {
                GdipDisposeImage(image);
                return None;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(dest_bmp, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(dest_bmp);
                GdipDisposeImage(image);
                return None;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_NONE);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_NONE);
            GdipSetInterpolationMode(graphics, INTERPOLATION_NEAREST_NEIGHBOR);
            GdipSetCompositingMode(graphics, COMPOSITING_MODE_SOURCE_COPY);
            let status = GdipDrawImageRectRect(
                graphics,
                image,
                0.0,
                0.0,
                width as f32,
                height as f32,
                0.0,
                0.0,
                width as f32,
                height as f32,
                UNIT_PIXEL,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(dest_bmp);
            GdipDisposeImage(image);
            status == 0
        };
        if !ok {
            return None;
        }
        let mut out = Vec::with_capacity(dest_pixels.len() * 4);
        for px in dest_pixels {
            out.push(((px >> 16) & 0xff) as u8);
            out.push(((px >> 8) & 0xff) as u8);
            out.push((px & 0xff) as u8);
            out.push(((px >> 24) & 0xff) as u8);
        }
        Some((width, height, out))
    }

    /// 把 EMF / WMF 整幅画进目标框。图元 bounds 可以不从原点起，不按名义宽高先采样。
    pub fn render_metafile_rgba(bytes: &[u8], dest_w: u32, dest_h: u32) -> Option<Vec<u8>> {
        if bytes.is_empty() || dest_w == 0 || dest_h == 0 || dest_w > 4096 || dest_h > 4096 {
            return None;
        }
        gdiplus_token()?;
        let mut dest_pixels = vec![0u32; (dest_w as usize) * (dest_h as usize)];
        let ok = unsafe {
            const GMEM_MOVEABLE: u32 = 0x0002;
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if handle.is_null() {
                return None;
            }
            let locked = GlobalLock(handle);
            if locked.is_null() {
                GlobalFree(handle);
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast(), bytes.len());
            GlobalUnlock(handle);
            let mut stream = std::ptr::null_mut();
            if CreateStreamOnHGlobal(handle, 1, &mut stream) != 0 || stream.is_null() {
                GlobalFree(handle);
                return None;
            }
            let mut image = std::ptr::null_mut();
            let loaded = GdipLoadImageFromStream(stream, &mut image);
            release_com(stream);
            if loaded != 0 || image.is_null() {
                return None;
            }
            let mut dest_bmp = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                dest_w as i32,
                dest_h as i32,
                (dest_w as i32) * 4,
                PIXEL_FORMAT_32BPP_ARGB,
                dest_pixels.as_mut_ptr().cast(),
                &mut dest_bmp,
            ) != 0
                || dest_bmp.is_null()
            {
                GdipDisposeImage(image);
                return None;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(dest_bmp, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(dest_bmp);
                GdipDisposeImage(image);
                return None;
            }
            GdipSetPageUnit(graphics, UNIT_PIXEL);
            GdipSetSmoothingMode(graphics, SMOOTHING_NONE);
            GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_NONE);
            GdipSetInterpolationMode(graphics, INTERPOLATION_NEAREST_NEIGHBOR);
            GdipSetCompositingMode(graphics, COMPOSITING_MODE_SOURCE_COPY);
            let status = GdipDrawImageRectI(graphics, image, 0, 0, dest_w as i32, dest_h as i32);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(dest_bmp);
            GdipDisposeImage(image);
            status == 0
        };
        if !ok {
            return None;
        }
        let mut out = Vec::with_capacity(dest_pixels.len() * 4);
        for px in dest_pixels {
            out.push(((px >> 16) & 0xff) as u8);
            out.push(((px >> 8) & 0xff) as u8);
            out.push((px & 0xff) as u8);
            out.push(((px >> 24) & 0xff) as u8);
        }
        Some(out)
    }

    const GMEM_MOVEABLE: u32 = 0x0002;
    const EMF_TYPE_EMF_PLUS_ONLY: i32 = 4;
    const MAX_METAFILE_BYTES: u32 = 16 * 1024 * 1024;

    /// 把调用方字节拷进可移动全局块，再做成只读流。失败时调用方不得继续使用返回值。
    unsafe fn stream_from_bytes(bytes: &[u8]) -> Option<*mut c_void> {
        if bytes.is_empty() {
            return None;
        }
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if handle.is_null() {
            return None;
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            GlobalFree(handle);
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast(), bytes.len());
        GlobalUnlock(handle);
        let mut stream = std::ptr::null_mut();
        if CreateStreamOnHGlobal(handle, 1, &mut stream) != 0 || stream.is_null() {
            GlobalFree(handle);
            return None;
        }
        Some(stream)
    }

    struct StreamImage {
        image: *mut c_void,
        stream: *mut c_void,
    }

    impl Drop for StreamImage {
        fn drop(&mut self) {
            // GDI+ 可以延迟读取。必须先释放图像，再释放它的输入流。
            unsafe {
                GdipDisposeImage(self.image);
                release_com(self.stream);
            }
        }
    }

    unsafe fn load_image_from_bytes(bytes: &[u8]) -> Option<StreamImage> {
        let stream = stream_from_bytes(bytes)?;
        let mut image = std::ptr::null_mut();
        let loaded = GdipLoadImageFromStream(stream, &mut image);
        if loaded != 0 || image.is_null() {
            if !image.is_null() {
                GdipDisposeImage(image);
            }
            release_com(stream);
            None
        } else {
            Some(StreamImage { image, stream })
        }
    }

    /// 从原始 WMF 在内存中生成 EMF+。不写中间文件，也不走 `SetWinMetaFileBits`。
    /// 完整性标志不作为成败依据。失败返回 `None`，由调用方回原路径。
    pub fn convert_wmf_to_emfplus(bytes: &[u8]) -> Option<Vec<u8>> {
        if bytes.is_empty() {
            return None;
        }
        gdiplus_token()?;
        unsafe {
            let image = load_image_from_bytes(bytes)?;
            let mut bitmap = std::ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                64,
                64,
                0,
                PIXEL_FORMAT_32BPP_ARGB,
                std::ptr::null_mut(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return None;
            }
            let mut graphics = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
                GdipDisposeImage(bitmap);
                return None;
            }
            if GdipSetPageUnit(graphics, UNIT_PIXEL) != 0
                || GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) != 0
                || GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) != 0
            {
                GdipDeleteGraphics(graphics);
                GdipDisposeImage(bitmap);
                return None;
            }
            let mut conversion_complete = 0;
            let mut result = std::ptr::null_mut();
            let status = GdipConvertToEmfPlus(
                graphics,
                image.image,
                &mut conversion_complete,
                EMF_TYPE_EMF_PLUS_ONLY,
                std::ptr::null(),
                &mut result,
            );
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap);
            if status != 0 || result.is_null() {
                if !result.is_null() {
                    GdipDisposeImage(result);
                }
                return None;
            }
            let mut hemf = std::ptr::null_mut();
            if GdipGetHemfFromMetafile(result, &mut hemf) != 0 || hemf.is_null() {
                GdipDisposeImage(result);
                return None;
            }
            let size = GetEnhMetaFileBits(hemf, 0, std::ptr::null_mut());
            if size < 88 || size > MAX_METAFILE_BYTES {
                DeleteEnhMetaFile(hemf);
                GdipDisposeImage(result);
                return None;
            }
            let mut out = Vec::new();
            if out.try_reserve_exact(size as usize).is_err() {
                DeleteEnhMetaFile(hemf);
                GdipDisposeImage(result);
                return None;
            }
            out.resize(size as usize, 0);
            let written = GetEnhMetaFileBits(hemf, size, out.as_mut_ptr());
            DeleteEnhMetaFile(hemf);
            GdipDisposeImage(result);
            if written != size {
                return None;
            }
            Some(out)
        }
    }

    /// 在已填好的 32 位目标上按 EMF+ 回放设置绘制。失败时调用方丢弃该缓冲。
    unsafe fn draw_emfplus_on_argb(
        bytes: &[u8],
        dest_pixels: &mut [u32],
        dest_w: u32,
        dest_h: u32,
    ) -> bool {
        let Some(image) = load_image_from_bytes(bytes) else {
            return false;
        };
        let mut dest_bmp = std::ptr::null_mut();
        if GdipCreateBitmapFromScan0(
            dest_w as i32,
            dest_h as i32,
            (dest_w as i32) * 4,
            PIXEL_FORMAT_32BPP_ARGB,
            dest_pixels.as_mut_ptr().cast(),
            &mut dest_bmp,
        ) != 0
            || dest_bmp.is_null()
        {
            return false;
        }
        let mut graphics = std::ptr::null_mut();
        if GdipGetImageGraphicsContext(dest_bmp, &mut graphics) != 0 || graphics.is_null() {
            GdipDisposeImage(dest_bmp);
            return false;
        }
        let ok = GdipSetPageUnit(graphics, UNIT_PIXEL) == 0
            && GdipSetSmoothingMode(graphics, SMOOTHING_ANTIALIAS) == 0
            && GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_HALF) == 0
            && GdipSetInterpolationMode(graphics, INTERPOLATION_NEAREST_NEIGHBOR) == 0
            && GdipSetCompositingMode(graphics, 0) == 0
            && GdipDrawImageRectI(graphics, image.image, 0, 0, dest_w as i32, dest_h as i32) == 0;
        GdipDeleteGraphics(graphics);
        GdipDisposeImage(dest_bmp);
        ok
    }

    /// 把 EMF+ 画进透明目标框，返回直通 RGBA。正式出图改走页底叠放，本函数留给夹具核对。
    #[cfg(test)]
    pub fn render_emfplus_rgba(bytes: &[u8], dest_w: u32, dest_h: u32) -> Option<Vec<u8>> {
        if bytes.is_empty() || dest_w == 0 || dest_h == 0 || dest_w > 4096 || dest_h > 4096 {
            return None;
        }
        gdiplus_token()?;
        let count = (dest_w as usize).checked_mul(dest_h as usize)?;
        let mut dest_pixels = Vec::new();
        if dest_pixels.try_reserve_exact(count).is_err() {
            return None;
        }
        dest_pixels.resize(count, 0);
        let ok = unsafe { draw_emfplus_on_argb(bytes, &mut dest_pixels, dest_w, dest_h) };
        if !ok {
            return None;
        }
        let mut out = Vec::new();
        if out
            .try_reserve_exact(dest_pixels.len().checked_mul(4)?)
            .is_err()
        {
            return None;
        }
        for px in dest_pixels {
            out.push(((px >> 16) & 0xff) as u8);
            out.push(((px >> 8) & 0xff) as u8);
            out.push((px & 0xff) as u8);
            out.push(((px >> 24) & 0xff) as u8);
        }
        Some(out)
    }

    /// 把 EMF+ 画到幻灯片目标窗的当前像素上。先把窗内 RGB 铺成不透明底，再按回放设置绘制。
    /// 这样抗锯齿边与已铺页底的回放一致，透明区域仍露出下方内容。失败时不改传入的 RGB。
    pub fn paint_emfplus_on_slide_rgb(
        bytes: &[u8],
        rgb: &mut [u8],
        page_w: u32,
        page_h: u32,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
    ) -> bool {
        if bytes.is_empty()
            || dest_w == 0
            || dest_h == 0
            || dest_w > 4096
            || dest_h > 4096
            || page_w == 0
            || page_h == 0
        {
            return false;
        }
        let Some(page_count) = (page_w as usize).checked_mul(page_h as usize) else {
            return false;
        };
        if page_count.checked_mul(3) != Some(rgb.len()) {
            return false;
        }
        let Some(count) = (dest_w as usize).checked_mul(dest_h as usize) else {
            return false;
        };
        if gdiplus_token().is_none() {
            return false;
        }
        let mut dest_pixels = Vec::new();
        if dest_pixels.try_reserve_exact(count).is_err() {
            return false;
        }
        for row in 0..dest_h {
            let Some(y) = dest_y.checked_add(row as i32) else {
                return false;
            };
            for col in 0..dest_w {
                let Some(x) = dest_x.checked_add(col as i32) else {
                    return false;
                };
                let px = if x >= 0 && y >= 0 && (x as u32) < page_w && (y as u32) < page_h {
                    let i = ((y as usize) * (page_w as usize) + x as usize) * 3;
                    0xFF00_0000
                        | (u32::from(rgb[i]) << 16)
                        | (u32::from(rgb[i + 1]) << 8)
                        | u32::from(rgb[i + 2])
                } else {
                    0
                };
                dest_pixels.push(px);
            }
        }
        let ok = unsafe { draw_emfplus_on_argb(bytes, &mut dest_pixels, dest_w, dest_h) };
        if !ok {
            return false;
        }
        for row in 0..dest_h {
            let Some(y) = dest_y.checked_add(row as i32) else {
                return false;
            };
            if y < 0 || (y as u32) >= page_h {
                continue;
            }
            for col in 0..dest_w {
                let Some(x) = dest_x.checked_add(col as i32) else {
                    return false;
                };
                if x < 0 || (x as u32) >= page_w {
                    continue;
                }
                let px = dest_pixels[(row as usize) * (dest_w as usize) + col as usize];
                let i = ((y as usize) * (page_w as usize) + x as usize) * 3;
                rgb[i] = ((px >> 16) & 0xff) as u8;
                rgb[i + 1] = ((px >> 8) & 0xff) as u8;
                rgb[i + 2] = (px & 0xff) as u8;
            }
        }
        true
    }

    #[repr(C)]
    struct IUnknownVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    unsafe fn release_com(ptr: *mut c_void) {
        if ptr.is_null() {
            return;
        }
        let vtbl = *ptr.cast::<*const IUnknownVtbl>();
        ((*vtbl).release)(ptr);
    }

    fn gdiplus_token() -> Option<usize> {
        static TOKEN: OnceLock<Option<usize>> = OnceLock::new();
        *TOKEN.get_or_init(|| unsafe {
            let input = GdiplusStartupInput {
                version: 1,
                callback: std::ptr::null_mut(),
                suppress_background: 0,
                suppress_codecs: 0,
            };
            let mut token = 0usize;
            let status = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
            (status == 0 && token != 0).then_some(token)
        })
    }

    fn identity() -> Mat2 {
        Mat2 {
            e_m11: Fixed { fract: 0, value: 1 },
            e_m12: Fixed { fract: 0, value: 0 },
            e_m21: Fixed { fract: 0, value: 0 },
            e_m22: Fixed { fract: 0, value: 1 },
        }
    }

    fn fixed_from_f64(v: f64) -> Fixed {
        let n = (v * 65536.0)
            .round()
            .clamp(i32::MIN as f64, i32::MAX as f64) as i32;
        Fixed {
            fract: n as u16,
            value: (n >> 16) as i16,
        }
    }

    fn scale_x_mat(scale_x: f64) -> Mat2 {
        Mat2 {
            e_m11: fixed_from_f64(scale_x),
            e_m12: Fixed { fract: 0, value: 0 },
            e_m21: Fixed { fract: 0, value: 0 },
            e_m22: Fixed { fract: 0, value: 1 },
        }
    }

    fn rotate_escapement(x: f64, y: f64, deg: f64) -> (f64, f64) {
        let rad = deg.to_radians();
        let (s, c) = (rad.sin(), rad.cos());
        (x * c + y * s, -x * s + y * c)
    }

    fn typo_aabb_after_escapement(w: f64, h: f64, deg: f64) -> (f32, f32, f32, f32) {
        let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for (x, y) in corners {
            let (rx, ry) = rotate_escapement(x, y, deg);
            min_x = min_x.min(rx);
            min_y = min_y.min(ry);
            max_x = max_x.max(rx);
            max_y = max_y.max(ry);
        }
        (min_x as f32, min_y as f32, max_x as f32, max_y as f32)
    }

    #[test]
    fn device_round_rect_straight_edges_are_opaque() {
        // 竖直直边中点应为完全覆盖；外接矩形外侧一列不应被涂成实心。
        let (x, y, w, h) = (384, 96, 192, 96);
        let mut mid_left = 0u8;
        let mut mid_right = 0u8;
        let mut outside_left = 0u8;
        let ok = fill_device_round_rect(x, y, w, h, 16.00032, |px, py, cov| {
            if px == x && py == y + h / 2 {
                mid_left = cov;
            }
            if px == x + w - 1 && py == y + h / 2 {
                mid_right = cov;
            }
            if px == x - 1 && py == y + h / 2 {
                outside_left = cov;
            }
        });
        assert!(ok, "本机应能走 GDI+");
        assert_eq!(mid_left, 255);
        assert_eq!(mid_right, 255);
        assert_eq!(outside_left, 0);
    }

    #[test]
    fn slide_legend_layout_is_wider_than_the_glyph_advance() {
        let face = Face::open(10.0 * 96.0 / 72.0, false).expect("本机应有图表字体");
        let advance = face.width("2025 年");
        let layout = face.layout_width("2025 年");
        assert!(
            layout > advance + 4.0,
            "排版宽度应比前进宽度多出留白 layout={layout} advance={advance}"
        );
    }

    #[test]
    fn chart_text_prefers_dengxian() {
        let face = Face::open(13.0, true).expect("本机应有图表字体");
        let name = face.text_face();
        if name == "等线" || name.eq_ignore_ascii_case("DengXian") {
            assert_eq!(face.width("1400"), 28.0);
            return;
        }
        // 没有等线时按名单退到雅黑或 Calibri。前进宽度随字体变，不再套等线的 28。
        assert!(
            name == "微软雅黑"
                || name.eq_ignore_ascii_case("Microsoft YaHei")
                || name.eq_ignore_ascii_case("Calibri"),
            "实际字体是 {name}"
        );
    }

    #[test]
    fn yahei_and_song_do_not_share_an_em_top() {
        let px = 36.0 * 96.0 / 72.0;
        let mut boxes = Vec::new();
        for (name, text) in [("Microsoft YaHei", "16.9"), ("宋体", "万")] {
            let face = Face::open_named(px, true, name).expect(name);
            let mut min_y = i32::MAX;
            let mut max_y = i32::MIN;
            face.draw(text, 8.0, 8.0, [0, 0, 0], |_, y, _, cov| {
                if cov > 30 {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            });
            boxes.push((face.line_height(), face.em_box(), min_y, max_y));
        }
        let (yahei_asc, _, yahei_top, yahei_bot) = boxes[0];
        let (song_asc, _, song_top, song_bot) = boxes[1];
        assert!(
            (yahei_asc - song_asc).abs() > 1.0,
            "两种字体的基线偏移应该不同 yahei={yahei_asc} song={song_asc}"
        );
        assert!(
            song_top < yahei_top,
            "字顶对齐时宋体墨迹应更高 song={song_top} yahei={yahei_top}"
        );
        assert!(
            (yahei_bot - song_bot).abs() > 4,
            "同一 top 下两种字体的字底应该分开"
        );
    }

    #[test]
    fn device_ellipse_edge_is_partial() {
        let mut solid = 0u8;
        let mut partial = 0;
        assert!(fill_device_ellipse(10, 20, 74, 74, |x, y, cov| {
            if (36..=48).contains(&x) && (46..=58).contains(&y) && cov == 255 {
                solid = cov;
            }
            if cov > 0 && cov < 255 {
                partial += 1;
            }
        }));
        assert_eq!(solid, 255);
        assert!(partial > 8, "边缘应有过渡，实际 {partial}");
    }

    #[test]
    fn slide_text_first_ink_follows_windows_cell() {
        // 布局近似：首墨 = tmAscent - GetGlyphOutline('A').originY。
        // 与 Office 16.0 金图相比，12/18/24 磅对齐，36/48/72 磅会低 1 像素。
        for pt in [12.0f32, 18.0, 24.0, 36.0, 48.0, 72.0] {
            let px = pt * 96.0 / 72.0;
            let face = Face::open_named(px, false, "Calibri").expect("本机应有 Calibri");
            let metrics = face.metrics('A').expect("A");
            let expected = (face.line_height() - f64::from(metrics.glyph_origin_y)).round() as i32;
            let mut first = None;
            face.draw_slide("A", 0.0, 0.0, [0, 0, 0], |_, y, _, cov| {
                if cov > 0 {
                    first = Some(first.map_or(y, |v: i32| v.min(y)));
                }
            });
            let got = first.expect("应画出墨迹");
            assert_eq!(
                got,
                expected,
                "pt={pt} first-ink={got} cell={expected} ascent={} originY={}",
                face.line_height(),
                metrics.glyph_origin_y
            );
        }
    }

    #[test]
    fn scale_device_rgba_matches_office_2x2_to_4x4() {
        let src = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        let got = scale_device_rgba(&src, 2, 2, 4, 4).expect("GDI+ should scale");
        let want: [[u8; 3]; 16] = [
            [0xFF, 0x00, 0x00],
            [0xCD, 0x40, 0x00],
            [0x34, 0xBD, 0x00],
            [0x00, 0xFF, 0x00],
            [0xBF, 0x00, 0x40],
            [0x9F, 0x40, 0x30],
            [0x61, 0xBD, 0x11],
            [0x40, 0xFF, 0x00],
            [0x42, 0x00, 0xBD],
            [0x61, 0x40, 0x8E],
            [0x9D, 0xBD, 0x31],
            [0xBD, 0xFF, 0x00],
            [0x00, 0x00, 0xFF],
            [0x32, 0x40, 0xD4],
            [0xCA, 0xBD, 0x49],
            [0xFF, 0xFF, 0x00],
        ];
        for (i, color) in want.iter().enumerate() {
            let o = i * 4;
            assert_eq!(
                [got[o], got[o + 1], got[o + 2], got[o + 3]],
                [color[0], color[1], color[2], 255],
                "pixel {i}"
            );
        }
    }

    #[test]
    fn scale_device_rgba_window_matches_office_center_crop() {
        // 4x4 独特色块，中心 2x2 放到 4x4，目标在 y=96，与 PowerPoint 16.0 差 0。
        let mut src = Vec::new();
        for (r, g, b) in [
            (0xFFu8, 0x00, 0x00),
            (0x00, 0xFF, 0x00),
            (0x00, 0x00, 0xFF),
            (0xFF, 0xFF, 0x00),
            (0xFF, 0x00, 0xFF),
            (0x00, 0xFF, 0xFF),
            (0x11, 0x22, 0x33),
            (0x44, 0x55, 0x66),
            (0x77, 0x88, 0x99),
            (0xAA, 0xBB, 0xCC),
            (0xDD, 0xEE, 0xFF),
            (0x01, 0x02, 0x03),
            (0x04, 0x05, 0x06),
            (0x07, 0x08, 0x09),
            (0x0A, 0x0B, 0x0C),
            (0x0D, 0x0E, 0x0F),
        ] {
            src.extend_from_slice(&[r, g, b, 255]);
        }
        let got = scale_device_rgba_window(&src, 4, 4, 1, 1, 2, 2, 192, 96, 4, 4)
            .expect("GDI+ should scale a source window");
        let want: [[u8; 3]; 16] = [
            [0x3E, 0xC9, 0xC0],
            [0x00, 0xCA, 0xA8],
            [0x00, 0x5A, 0x79],
            [0x21, 0x24, 0x58],
            [0x62, 0xCA, 0xFF],
            [0x3F, 0xDF, 0xE4],
            [0x46, 0x9B, 0x97],
            [0x49, 0x54, 0x5E],
            [0x8B, 0xBB, 0xE7],
            [0x9C, 0xE2, 0xF4],
            [0xAE, 0xD9, 0xDD],
            [0x89, 0x96, 0x9C],
            [0x79, 0x81, 0x8D],
            [0x9F, 0xA4, 0xB4],
            [0xB2, 0xBB, 0xC7],
            [0x85, 0x90, 0x99],
        ];
        for (i, color) in want.iter().enumerate() {
            let o = i * 4;
            assert_eq!(
                [got[o], got[o + 1], got[o + 2], got[o + 3]],
                [color[0], color[1], color[2], 255],
                "pixel {i}"
            );
        }
    }

    #[test]
    fn uncropped_scale_matches_at_dest_y_96() {
        let src = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        let at_origin = scale_device_rgba(&src, 2, 2, 4, 4).expect("GDI+ should scale");
        let at_dest = scale_device_rgba_window(&src, 2, 2, 0, 0, 2, 2, 192, 96, 4, 4)
            .expect("GDI+ should scale at dest_y");
        assert_eq!(at_origin, at_dest);
    }

    #[test]
    fn scale_device_pargb_keeps_premultiplied_channels() {
        // 半透明源缩放后，预乘通道不得超过 alpha；直通入口仍给出未预乘颜色。
        let src = [
            200, 40, 40, 128, 10, 20, 30, 64, 0, 0, 0, 0, 255, 255, 255, 255,
        ];
        let straight = scale_device_rgba(&src, 2, 2, 4, 4).expect("GDI+ should scale");
        let premul = scale_device_pargb(&src, 2, 2, 4, 4).expect("GDI+ should keep PARGB");
        assert_eq!(straight.len(), premul.len());
        let mut saw_partial = false;
        let mut saw_darker_premul = false;
        for (s, p) in straight
            .as_chunks::<4>()
            .0
            .iter()
            .zip(premul.as_chunks::<4>().0.iter())
        {
            assert_eq!(s[3], p[3], "alpha must stay aligned");
            if p[3] == 0 {
                assert_eq!(&p[..3], &[0, 0, 0]);
                continue;
            }
            if p[3] == 255 {
                assert_eq!(&p[..3], &s[..3]);
                continue;
            }
            saw_partial = true;
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
            if p[0] < s[0] || p[1] < s[1] || p[2] < s[2] {
                saw_darker_premul = true;
            }
        }
        assert!(saw_partial);
        assert!(
            saw_darker_premul,
            "PARGB dest must keep premultiplied RGB, not straight color"
        );
    }

    #[test]
    fn chart_text_antialiases() {
        let face = Face::open(13.0, false).expect("本机应有图表字体");
        let mut smooth = 0;
        face.draw("0", 4.0, 4.0, [0, 0, 0], |_, _, _, cov| {
            let gray8 = (0u16..=64).any(|sample| (sample * 255) / 64 == u16::from(cov));
            if cov > 0 && !gray8 {
                smooth += 1;
            }
        });
        assert!(smooth > 0, "应走 AntiAliasGridFit，而不是 Gray8");
    }

    #[test]
    fn name_table_reads_family_id_without_a_font_file() {
        let english = "Microsoft YaHei";
        let local = "微软雅黑";
        let mut strings = Vec::new();
        for unit in english.encode_utf16() {
            strings.extend(unit.to_be_bytes());
        }
        let english_len = strings.len();
        for unit in local.encode_utf16() {
            strings.extend(unit.to_be_bytes());
        }
        let string_offset = 6 + 24;
        let mut blob = vec![0u8; string_offset];
        blob[2..4].copy_from_slice(&2u16.to_be_bytes());
        blob[4..6].copy_from_slice(&(string_offset as u16).to_be_bytes());
        let records = [
            (3u16, 1u16, english_len as u16, 0u16),
            (
                3u16,
                1u16,
                (strings.len() - english_len) as u16,
                english_len as u16,
            ),
        ];
        for (index, (platform, name_id, length, offset)) in records.into_iter().enumerate() {
            let e = 6 + index * 12;
            blob[e..e + 2].copy_from_slice(&platform.to_be_bytes());
            blob[e + 6..e + 8].copy_from_slice(&name_id.to_be_bytes());
            blob[e + 8..e + 10].copy_from_slice(&length.to_be_bytes());
            blob[e + 10..e + 12].copy_from_slice(&offset.to_be_bytes());
        }
        blob.extend(strings);
        let names = name_table_family_names(&blob);
        assert!(names.iter().any(|name| name == "Microsoft YaHei"));
        assert!(names.iter().any(|name| name == "微软雅黑"));
        assert!(name_table_family_names(&blob[..5]).is_empty());
    }

    #[test]
    fn yahei_face_matches_english_and_localized_names() {
        let Some(face) = Face::open_named(32.0, false, "Microsoft YaHei") else {
            return;
        };
        let shown = face.text_face();
        if shown != "微软雅黑" && shown != "Microsoft YaHei" {
            return;
        }
        assert!(
            face.matches_requested_family("Microsoft YaHei"),
            "选中的是 {shown}"
        );
        assert!(
            face.matches_requested_family("微软雅黑"),
            "选中的是 {shown}"
        );
    }
}

#[cfg(windows)]
pub(crate) use win::device_hatch_tile;
#[cfg(all(windows, test))]
pub use win::render_emfplus_rgba;
#[cfg(windows)]
pub use win::{
    convert_wmf_to_emfplus, decode_device_raster, ensure_ms_mincho_cloud_font,
    fill_device_alternate_figures, fill_device_beziers, fill_device_ellipse, fill_device_line,
    fill_device_opaque_round_rect, fill_device_polyline, fill_device_rotated_rect,
    fill_device_round_rect, fill_device_stroked_rect, paint_emfplus_on_slide_rgb,
    render_metafile_rgba, scale_device_pargb, scale_device_pargb_window,
    scale_device_pargb_window_f, scale_device_rgba, scale_device_rgba_window,
    scale_device_rgba_window_f, stroke_device_closed_polygon, stroke_device_connector,
    stroke_logical_ink, stroke_ms4_default_grid, DeviceConnectorBrush, DeviceConnectorGrad,
    DeviceFillSeg,
};

#[cfg(not(windows))]
pub fn ensure_ms_mincho_cloud_font() -> bool {
    false
}

#[cfg(all(windows, not(test)))]
pub use win::Face;

#[cfg(any(not(windows), test))]
#[path = "face_soft.rs"]
mod face_soft;

#[cfg(not(windows))]
pub use face_soft::Face;

/// 单元测试里临时改走软件字体。正式 Windows 构建和集成测试仍走 GDI。
#[cfg(test)]
pub(crate) struct SoftFontGuard {
    _private: (),
}

#[cfg(test)]
impl Drop for SoftFontGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        FORCE_SOFT_FONTS.with(|flag| flag.set(false));
    }
}

#[cfg(test)]
pub(crate) fn force_soft_fonts() -> SoftFontGuard {
    #[cfg(windows)]
    FORCE_SOFT_FONTS.with(|flag| flag.set(true));
    SoftFontGuard { _private: () }
}

#[cfg(all(windows, test))]
thread_local! {
    static FORCE_SOFT_FONTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(all(windows, test))]
pub struct Face {
    inner: FaceInner,
}

#[cfg(all(windows, test))]
enum FaceInner {
    Gdi(win::Face),
    Soft(face_soft::Face),
}

#[cfg(all(windows, test))]
impl Face {
    fn from_gdi(face: win::Face) -> Self {
        Self {
            inner: FaceInner::Gdi(face),
        }
    }

    fn from_soft(face: face_soft::Face) -> Self {
        Self {
            inner: FaceInner::Soft(face),
        }
    }

    fn prefer_soft() -> bool {
        FORCE_SOFT_FONTS.with(|flag| flag.get())
    }

    pub fn open(px: f32, bold: bool) -> Option<Self> {
        if Self::prefer_soft() {
            return face_soft::Face::open(px, bold).map(Self::from_soft);
        }
        win::Face::open(px, bold).map(Self::from_gdi)
    }

    pub fn open_dpi(px: f32, bold: bool, dpi: f64) -> Option<Self> {
        if Self::prefer_soft() {
            return face_soft::Face::open_dpi(px, bold, dpi).map(Self::from_soft);
        }
        win::Face::open_dpi(px, bold, dpi).map(Self::from_gdi)
    }

    pub fn open_named(px: f32, bold: bool, name: &str) -> Option<Self> {
        if Self::prefer_soft() {
            return face_soft::Face::open_named(px, bold, name).map(Self::from_soft);
        }
        win::Face::open_named(px, bold, name).map(Self::from_gdi)
    }

    pub fn open_cell(px: f32, bold: bool, italic: bool, name: &str) -> Option<Self> {
        if Self::prefer_soft() {
            return face_soft::Face::open_cell(px, bold, italic, name).map(Self::from_soft);
        }
        win::Face::open_cell(px, bold, italic, name).map(Self::from_gdi)
    }

    pub fn open_cell_dpi(px: f32, bold: bool, italic: bool, name: &str, dpi: f64) -> Option<Self> {
        if Self::prefer_soft() {
            return face_soft::Face::open_cell_dpi(px, bold, italic, name, dpi)
                .map(Self::from_soft);
        }
        win::Face::open_cell_dpi(px, bold, italic, name, dpi).map(Self::from_gdi)
    }

    pub fn family_name(&self) -> &str {
        match &self.inner {
            FaceInner::Gdi(face) => face.family_name(),
            FaceInner::Soft(face) => face.family_name(),
        }
    }

    pub fn width(&self, text: &str) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.width(text),
            FaceInner::Soft(face) => face.width(text),
        }
    }

    pub fn layout_width(&self, text: &str) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.layout_width(text),
            FaceInner::Soft(face) => face.layout_width(text),
        }
    }

    pub fn typo_width(&self, text: &str) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_width(text),
            FaceInner::Soft(face) => face.typo_width(text),
        }
    }

    pub fn kern_pair_px(&self, a: char, b: char) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.kern_pair_px(a, b),
            FaceInner::Soft(face) => face.kern_pair_px(a, b),
        }
    }

    pub fn kern_adjust_px(&self, text: &str) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.kern_adjust_px(text),
            FaceInner::Soft(face) => face.kern_adjust_px(text),
        }
    }

    pub fn typo_width_kerned(&self, text: &str) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_width_kerned(text),
            FaceInner::Soft(face) => face.typo_width_kerned(text),
        }
    }

    pub fn typo_ascent_px(&self) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_ascent_px(),
            FaceInner::Soft(face) => face.typo_ascent_px(),
        }
    }

    pub fn typo_ink_vertical(&self, text: &str) -> (f64, f64) {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_ink_vertical(text),
            FaceInner::Soft(face) => face.typo_ink_vertical(text),
        }
    }

    pub fn typo_ink_bottom_from_baseline(&self, ch: char) -> Option<f64> {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_ink_bottom_from_baseline(ch),
            FaceInner::Soft(face) => face.typo_ink_bottom_from_baseline(ch),
        }
    }

    pub fn typo_ink_center_x(&self, ch: char) -> Option<f64> {
        match &self.inner {
            FaceInner::Gdi(face) => face.typo_ink_center_x(ch),
            FaceInner::Soft(face) => face.typo_ink_center_x(ch),
        }
    }

    pub fn cell_pad(&self) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.cell_pad(),
            FaceInner::Soft(face) => face.cell_pad(),
        }
    }

    pub fn line_height(&self) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.line_height(),
            FaceInner::Soft(face) => face.line_height(),
        }
    }

    pub fn descent(&self) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.descent(),
            FaceInner::Soft(face) => face.descent(),
        }
    }

    pub fn covers_glyph(&self, ch: char) -> bool {
        match &self.inner {
            FaceInner::Gdi(face) => face.covers_glyph(ch),
            FaceInner::Soft(face) => face.covers_glyph(ch),
        }
    }

    pub fn matches_requested_family(&self, requested: &str) -> bool {
        match &self.inner {
            FaceInner::Gdi(face) => face.matches_requested_family(requested),
            FaceInner::Soft(face) => face.matches_requested_family(requested),
        }
    }

    pub fn cell_height(&self) -> Option<f64> {
        match &self.inner {
            FaceInner::Gdi(face) => face.cell_height(),
            FaceInner::Soft(face) => face.cell_height(),
        }
    }

    pub fn cell_metrics(&self) -> Option<(f64, f64)> {
        match &self.inner {
            FaceInner::Gdi(face) => face.cell_metrics(),
            FaceInner::Soft(face) => face.cell_metrics(),
        }
    }

    pub fn em_box(&self) -> f64 {
        match &self.inner {
            FaceInner::Gdi(face) => face.em_box(),
            FaceInner::Soft(face) => face.em_box(),
        }
    }

    pub fn word_line_em_ratio(&self) -> Option<f64> {
        match &self.inner {
            FaceInner::Gdi(face) => face.word_line_em_ratio(),
            FaceInner::Soft(face) => face.word_line_em_ratio(),
        }
    }

    pub fn draw(
        &self,
        text: &str,
        x: f64,
        top: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => face.draw(text, x, top, color, blend),
            FaceInner::Soft(face) => face.draw(text, x, top, color, blend),
        }
    }

    pub fn draw_outline(
        &self,
        text: &str,
        x: f64,
        top: f64,
        color: [u8; 3],
        width_pt: f64,
        algn_inset: bool,
        cmpd_dbl: bool,
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => {
                face.draw_outline(text, x, top, color, width_pt, algn_inset, cmpd_dbl, blend)
            }
            FaceInner::Soft(face) => {
                face.draw_outline(text, x, top, color, width_pt, algn_inset, cmpd_dbl, blend)
            }
        }
    }

    pub fn draw_hscaled(
        &self,
        text: &str,
        x: f64,
        top: f64,
        scale_x: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => face.draw_hscaled(text, x, top, scale_x, color, blend),
            FaceInner::Soft(face) => face.draw_hscaled(text, x, top, scale_x, color, blend),
        }
    }

    pub fn draw_glyph(
        &self,
        gid: u16,
        x: f64,
        top: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => face.draw_glyph(gid, x, top, color, blend),
            FaceInner::Soft(face) => face.draw_glyph(gid, x, top, color, blend),
        }
    }

    pub fn draw_slide(
        &self,
        text: &str,
        x: f64,
        top: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => face.draw_slide(text, x, top, color, blend),
            FaceInner::Soft(face) => face.draw_slide(text, x, top, color, blend),
        }
    }

    pub fn draw_cells(
        &self,
        text: &str,
        x: f64,
        top: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => face.draw_cells(text, x, top, color, blend),
            FaceInner::Soft(face) => face.draw_cells(text, x, top, color, blend),
        }
    }

    pub fn draw_cells_rotated(
        &self,
        text: &str,
        origin_x: f64,
        origin_y: f64,
        deg: f64,
        color: [u8; 3],
        blend: impl FnMut(i32, i32, [u8; 3], u8),
    ) {
        match &self.inner {
            FaceInner::Gdi(face) => {
                face.draw_cells_rotated(text, origin_x, origin_y, deg, color, blend)
            }
            FaceInner::Soft(face) => {
                face.draw_cells_rotated(text, origin_x, origin_y, deg, color, blend)
            }
        }
    }
}

#[cfg(not(windows))]
pub fn fill_device_ellipse(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    blend: impl FnMut(i32, i32, u8),
) -> bool {
    super::soft_fill::fill_device_ellipse(x, y, w, h, blend)
}

#[cfg(not(windows))]
pub fn fill_device_round_rect(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f64,
    blend: impl FnMut(i32, i32, u8),
) -> bool {
    super::soft_fill::fill_device_round_rect(x, y, w, h, radius, blend)
}

#[cfg(not(windows))]
pub fn fill_device_opaque_round_rect(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f64,
    color: [u8; 3],
) -> bool {
    super::soft_fill::fill_device_opaque_round_rect(rgb, page_w, page_h, x, y, w, h, radius, color)
}

#[cfg(not(windows))]
pub fn fill_device_line(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    width_px: i32,
    blend: impl FnMut(i32, i32, u8),
) -> bool {
    super::soft_fill::fill_device_line(x0, y0, x1, y1, width_px, blend)
}

#[cfg(not(windows))]
pub fn fill_device_polyline(
    points: &[(f32, f32)],
    width_px: i32,
    blend: impl FnMut(i32, i32, u8),
) -> bool {
    super::soft_fill::fill_device_polyline(points, width_px, blend)
}

#[cfg(not(windows))]
pub fn fill_device_beziers(
    points: &[(f32, f32)],
    width_px: i32,
    blend: impl FnMut(i32, i32, u8),
) -> bool {
    super::soft_fill::fill_device_beziers(points, width_px, blend)
}

#[cfg(not(windows))]
pub fn fill_device_stroked_rect(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Option<[u8; 3]>,
    stroke: [u8; 3],
    width_px: i32,
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
) -> bool {
    super::soft_fill::fill_device_stroked_rect(
        x, y, w, h, fill, stroke, width_px, rgb, page_w, page_h,
    )
}

#[cfg(not(windows))]
pub fn fill_device_rotated_rect(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    deg: f32,
    color: [u8; 3],
) -> bool {
    super::soft_fill::fill_device_rotated_rect(rgb, page_w, page_h, x, y, w, h, deg, color)
}

#[cfg(not(windows))]
pub fn decode_device_raster(_: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    None
}

#[cfg(not(windows))]
pub fn render_metafile_rgba(_: &[u8], _: u32, _: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn scale_device_rgba(_: &[u8], _: u32, _: u32, _: u32, _: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn scale_device_rgba_window(
    _: &[u8],
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn scale_device_rgba_window_f(
    _: &[u8],
    _: u32,
    _: u32,
    _: f64,
    _: f64,
    _: f64,
    _: f64,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) -> Option<Vec<u8>> {
    None
}
