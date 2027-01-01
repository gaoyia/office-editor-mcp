use super::super::export::ExportedMedia;
use super::super::numbering;
use super::super::styles;
use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::render_dpi::RenderDpi;
use crate::xlsx::Face;
use crate::xml::{self, Element, Node};
use std::collections::HashMap;
use std::io::Cursor;

use super::*;

pub(super) const LINE_NUM: u64 = 550_000;
pub(super) const LINE_DEN: u64 = 2048;
pub(super) const MAX_PX: u64 = 4096;
pub(super) const DEFAULT_SZ: u32 = 22;
pub(super) const COMMENT_MARK_TWIP: i64 = 90;
pub(super) const COMMENT_GAP_TWIP: i64 = 80;
pub(super) const COMMENT_PAD_TWIP: i64 = 40;
pub(super) const COMMENT_AUTHOR_SZ: u32 = 18;
pub(super) const COMMENT_TEXT_SZ: u32 = 16;
pub(super) const WRAP_POLYGON_SPACE: i64 = 21600;

#[derive(Clone, Debug)]
pub(super) struct RunFonts {
    pub(super) ascii: String,
    pub(super) east_asia: String,
    /// rFonts/@cs; empty means official default Times New Roman when cs is on.
    pub(super) cs: String,
    /// w:cs on. Official uses the cs font slot and szCs (10 pt when szCs is missing).
    pub(super) cs_on: bool,
    /// 文档默认半磅字号。缺省 22。
    pub(super) sz: u32,
}

impl Default for RunFonts {
    fn default() -> Self {
        Self {
            ascii: "Calibri".into(),
            east_asia: "宋体".into(),
            cs: String::new(),
            cs_on: false,
            sz: DEFAULT_SZ,
        }
    }
}

pub(super) fn is_east_asia_char(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x1100..=0x11FF
            | 0x2E80..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE1F
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFFEF
            | 0x20000..=0x2FA1F
    )
}

/// Official autoSpaceDE / autoSpaceDN. Omitted equals on (ExportAsFixedFormat typo
/// of a plain 你好Hello / 你好123 matches explicit val=1, not val=0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AutoSpace {
    pub(super) de: bool,
    pub(super) dn: bool,
}

impl Default for AutoSpace {
    fn default() -> Self {
        Self { de: true, dn: true }
    }
}

pub(super) fn is_autospace_latin_letter(ch: char) -> bool {
    // Official typo was measured on ASCII A–Z / a–z only.
    ch.is_ascii_alphabetic()
}

pub(super) fn is_autospace_digit(ch: char) -> bool {
    ch.is_ascii_digit()
}

pub(super) fn autospace_gap_between(a: char, b: char, policy: AutoSpace) -> bool {
    let ea_a = is_east_asia_char(a);
    let ea_b = is_east_asia_char(b);
    if ea_a == ea_b {
        return false;
    }
    let other = if ea_a { b } else { a };
    if policy.de && is_autospace_latin_letter(other) {
        return true;
    }
    if policy.dn && is_autospace_digit(other) {
        return true;
    }
    false
}

/// Official gap is 0.25 em of the run size. Measured at 11 pt (55 twip / 2.75 pt)
/// and 16 pt (80 twip / 4 pt). A space already between the classes adds no gap.
pub(super) fn autospace_gap_twip(sz: u32) -> i64 {
    i64::from(sz) * 10 / 4
}

pub(super) fn autospace_gap_px(sz: u32, dpi: RenderDpi) -> f64 {
    dpi.get() * autospace_gap_twip(sz) as f64 / 1440.0
}

pub(super) fn autospace_extra_px(text: &str, sz: u32, dpi: RenderDpi, policy: AutoSpace) -> f64 {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return 0.0;
    }
    let gap = autospace_gap_px(sz, dpi);
    let mut extra = 0.0;
    for i in 1..chars.len() {
        if autospace_gap_between(chars[i - 1], chars[i], policy) {
            extra += gap;
        }
    }
    extra
}

pub(super) fn reject_theme_font(name: &str) -> Result<(), Error> {
    if name.is_empty() || name.starts_with('+') {
        return Err(unsupported());
    }
    Ok(())
}

/// Official w:cs with no szCs uses 10 pt (sz=20), not the Latin w:sz default.
pub(super) const DEFAULT_CS_SZ: u32 = 20;
pub(super) const DEFAULT_CS_FONT: &str = "Times New Roman";

pub(super) fn is_unmeasured_cs_char(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0700..=0x074F
            | 0x0750..=0x077F
            | 0x0780..=0x07BF
            | 0x07C0..=0x07FF
            | 0x0800..=0x083F
            | 0x0840..=0x085F
            | 0x08A0..=0x08FF
            | 0xFB1D..=0xFB4F
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
            | 0x10800..=0x10FFF
            | 0x1E800..=0x1E95F
    )
}

pub(super) fn reject_unmeasured_cs_text(fonts: &RunFonts, text: &str) -> Result<(), Error> {
    if fonts.cs_on && text.chars().any(is_unmeasured_cs_char) {
        return Err(unsupported());
    }
    Ok(())
}

#[allow(dead_code)]
pub fn export_page_image(bytes: &[u8], id: &str) -> Result<ExportedMedia, Error> {
    export_page_image_at(bytes, id, RenderDpi::DEFAULT)
}

pub fn export_page_image_at(
    bytes: &[u8],
    id: &str,
    dpi: RenderDpi,
) -> Result<ExportedMedia, Error> {
    let page = parse_page_id(id)?;
    let pkg = Package::open_bytes(bytes.to_vec())?;
    let doc_part = opc::office_document_part(&pkg)?;
    let doc = xml::parse(pkg.get(&doc_part)?)?;
    let layout = layout_of(&pkg, &doc_part, &doc.root, dpi)?;
    if page == 0 || page as usize > layout.pages.len() {
        return Err(Error::with_path(ErrorKind::PageNotFound { n: page }, "id"));
    }
    let png = paint_page(&layout, page)?;
    Ok(ExportedMedia {
        bytes: png,
        content_type: Some("image/png".to_string()),
    })
}

pub(super) struct Layout {
    pub(super) dpi: RenderDpi,
    /// 下标 0 = page:1。
    pub(super) pages: Vec<Page>,
    /// 与 `pages` 对齐：每页独立页眉（文字/图/表）。按 titlePg / evenAndOddHeaders 选 first / even / default 部件；缺部件则空白，不回退到 default。
    pub(super) headers: Vec<Page>,
    /// 与 `pages` 对齐：每页独立页脚（文字/图/表）。选择与缺省回退同页眉。
    pub(super) footers: Vec<Page>,
    /// 与 `pages` 对齐：每页像素宽高（各节 `w:pgSz` 按请求 DPI 换算）。
    pub(super) page_sizes: Vec<(u32, u32)>,
    /// 整页底。`None` 为白底。
    pub(super) page_bg: Option<PageBackground>,
}

/// 页面背景。纯色、线性渐变或拉伸图片。
#[derive(Clone, Debug)]
pub(super) enum PageBackground {
    Solid([u8; 3]),
    LinearGradient {
        stops: Vec<(u32, [u8; 3])>,
        ang: i64,
    },
    Picture {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

fn shift_page_x(page: &mut Page, dx: i64) {
    for line in &mut page.texts {
        line.left_twip = line.left_twip.saturating_add(dx);
    }
    for line in &mut page.rotated_texts {
        line.origin_left_twip = line.origin_left_twip.saturating_add(dx);
    }
    for img in &mut page.images {
        img.left_twip = img.left_twip.saturating_add(dx);
    }
    for table in &mut page.tables {
        table.left_twip = table.left_twip.saturating_add(dx);
    }
    for rule in page.rules.iter_mut().chain(page.fills.iter_mut()) {
        rule.left_twip = rule.left_twip.saturating_add(dx);
    }
    for fill in &mut page.pattern_fills {
        fill.left_twip = fill.left_twip.saturating_add(dx);
    }
    for math in &mut page.maths {
        math.left_twip = math.left_twip.saturating_add(dx);
    }
}

#[derive(Clone, Default)]
pub(super) struct Page {
    pub(super) texts: Vec<TextLine>,
    pub(super) rotated_texts: Vec<RotatedTextLine>,
    pub(super) images: Vec<ImageBlit>,
    pub(super) tables: Vec<TableBlit>,
    pub(super) rules: Vec<RuleBlit>,
    pub(super) maths: Vec<super::super::math_paint::MathBlit>,
    pub(super) note_refs: Vec<(super::super::para::NoteKind, String)>,
    pub(super) fills: Vec<RuleBlit>,
    /// Official ST_Shd stripe/cross (t597): painted with fills (behind text).
    pub(super) pattern_fills: Vec<PatternFillBlit>,
    pub(super) comment_anchors: Vec<(String, i64)>,
    /// Layout cursor after this page's body (empty line boxes included).
    pub(super) laid_bottom_twip: i64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RuleBlit {
    pub(super) left_twip: i64,
    pub(super) top_twip: i64,
    pub(super) width_twip: i64,
    pub(super) thickness_twip: i64,
    pub(super) color: [u8; 3],
}

/// Official ExportAsFixedFormat ST_Shd stripe/cross Pattern tile (t597).
#[derive(Clone, Copy, Debug)]
pub(super) struct PatternFillBlit {
    pub(super) left_twip: i64,
    pub(super) top_twip: i64,
    pub(super) width_twip: i64,
    pub(super) thickness_twip: i64,
    pub(super) mask: [u8; 8],
    pub(super) fg: [u8; 3],
    pub(super) bg: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VMerge {
    Restart,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AlignPara {
    Left,
    Center,
    Right,
    Both,
    Distribute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BorderEdge {
    pub(super) on: bool,
    pub(super) color: [u8; 3],
    /// Logical w:sz in twip (eighths-of-a-point * 20 / 8). Painted table
    /// strokes stay 1px; tcFitText uses this for the inner fit width.
    pub(super) sz_twip: i64,
    /// Official tblBorders/tcBorders: dash cycles on 1px (t574); compound
    /// double/triple/thinThick* use run-bdr band pads (t576). wave stay NI.
    pub(super) kind: super::wrap_indent::RunBorderKind,
    /// Official tblBorders shadow=1|true|on (t577): solid family only. Main
    /// inset left/top by sz; right/bottom grow by sz (L); extra left strip at
    /// the original left. 1-cell tcBorders solid shadow ≡ tbl (t579).
    pub(super) shadow: bool,
}

impl BorderEdge {
    pub(super) fn off() -> Self {
        Self {
            on: false,
            color: [0, 0, 0],
            sz_twip: 0,
            kind: super::wrap_indent::RunBorderKind::Solid,
            shadow: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BorderSet {
    pub(super) top: BorderEdge,
    pub(super) left: BorderEdge,
    pub(super) bottom: BorderEdge,
    pub(super) right: BorderEdge,
    pub(super) inside_h: BorderEdge,
    pub(super) inside_v: BorderEdge,
}

impl BorderSet {
    pub(super) fn all_off() -> Self {
        Self {
            top: BorderEdge::off(),
            left: BorderEdge::off(),
            bottom: BorderEdge::off(),
            right: BorderEdge::off(),
            inside_h: BorderEdge::off(),
            inside_v: BorderEdge::off(),
        }
    }
}

/// 格级 tcBorders 的正交四边与对角线。None 表示未点名，正交边继承表级对应边。
/// Official ExportAsFixedFormat (t575u): tcBorders tl2br|tr2bl paint; tblBorders
/// diagonals are zero-px ≡ omitted on measured Hello tables.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CellBorderSides {
    pub(super) top: Option<BorderEdge>,
    pub(super) left: Option<BorderEdge>,
    pub(super) bottom: Option<BorderEdge>,
    pub(super) right: Option<BorderEdge>,
    pub(super) tl2br: Option<BorderEdge>,
    pub(super) tr2bl: Option<BorderEdge>,
}

/// 合并区 [r0, r1) × [c0, c1)，origin 为左上 restart / 未合并格。
#[derive(Clone, Copy, Debug)]
pub(super) struct MergeRect {
    pub(super) r0: usize,
    pub(super) c0: usize,
    pub(super) r1: usize,
    pub(super) c1: usize,
}

#[derive(Clone)]
pub(super) struct TableBlit {
    pub(super) left_twip: i64,
    pub(super) top_twip: i64,
    pub(super) col_widths: Vec<i64>,
    pub(super) row_heights: Vec<i64>,
    /// (r0, c0, r1, c1, rgb)，右开区间。
    pub(super) fills: Vec<(usize, usize, usize, usize, [u8; 3])>,
    /// (r0, c0, r1, c1, mask, fg, bg) for tc shd stripe/cross. Right-open.
    pub(super) pattern_fills: Vec<(usize, usize, usize, usize, [u8; 8], [u8; 3], [u8; 3])>,
    pub(super) borders: BorderSet,
    pub(super) merges: Vec<MergeRect>,
    /// 仅合并锚格 / 未合并格有值；未点名的边为 None，继承表边。
    pub(super) cell_borders: Vec<Vec<Option<CellBorderSides>>>,
}

#[derive(Clone)]
pub(super) struct ImageBlit {
    pub(super) left_twip: i64,
    pub(super) top_twip: i64,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    /// RGBA，长度 width*height*4。不透明像素 alpha=255 时仍按原色 1:1 拷贝。
    pub(super) rgba: Vec<u8>,
    /// true：画在正文文字之上（wp:anchor/@behindDoc=0）。
    pub(super) front: bool,
    /// true：页眉/页脚 DrawingML 水印，先于正文表与正文文字绘制。
    pub(super) watermark: bool,
}

#[derive(Clone)]
pub(super) struct TextLine {
    pub(super) text: String,
    pub(super) sz: u32,
    pub(super) left_twip: i64,
    /// When >= 0, paint_text uses this px origin (keeps XPS fractional phase).
    /// -1 means derive from left_twip as before.
    pub(super) paint_origin_x: f64,
    pub(super) top_twip: i64,
    pub(super) body_w_twip: i64,
    pub(super) fonts: RunFonts,
    pub(super) color: [u8; 3],
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) super_script: bool,
    /// Body `w:vertAlign`; strike/underline script slots key off this + body size.
    pub(super) vert_align: VertAlign,
    /// Half-point size before script shrink (`line_sz` / body sz).
    pub(super) body_sz: u32,
    pub(super) char_spacing_twip: i64,
    /// Official w:kern in 1..=sz: GetKerningPairs pair advances.
    pub(super) pair_kern: bool,
    /// Official `w:w/@w:val` percent; 100 is unscaled typo advance.
    pub(super) w_scale_pct: u32,
    pub(super) underline: UnderlineKind,
    pub(super) underline_color: Option<[u8; 3]>,
    pub(super) strike: StrikeKind,
    /// Official w:outline: 0.14 pt unfilled glyph stroke in the run color.
    /// Official w14:textOutline: stroke in outline_color; fill stays `color`.
    pub(super) outline: bool,
    pub(super) outline_width_pt: f64,
    /// Stroke color for outline (classic uses run color; textOutline uses solidFill).
    pub(super) outline_color: [u8; 3],
    /// Official XPS: textOutline paints run/textFill under the stroke (gap in
    /// cmpd=dbl exposes fill). Classic w:outline stays hollow.
    pub(super) outline_fill_under: bool,
    /// Official w14:textOutline algn="in": inset stroke (GDI+ PenAlignmentInset).
    pub(super) outline_algn_inset: bool,
    /// Official w14:textOutline cmpd="dbl": double compound stroke.
    pub(super) outline_cmpd_dbl: bool,
    /// Official emboss: gray @ origin, black @ (-1.92,-1.92) pt, black @ (-0.96,-0.96) pt (filled, not bold).
    pub(super) emboss: bool,
    /// Official imprint: black @ (+1.92,+1.92) pt, gray @ origin, black @ (+0.96,+0.96) pt (filled, not bold).
    pub(super) imprint: bool,
    /// Official shadow: gray #C0C0C0 @ +(off,off) pt, black @ origin; off=round_half_even(sz*25/144)*0.12 pt.
    pub(super) shadow: bool,
    /// Official jc=both (non-last typo lines) expands inter-word spaces.
    /// jc=distribute expands every inter-character typo gap, including the last line.
    pub(super) justify: JustifyPaint,
    pub(super) justify_gap_twip: i64,
    pub(super) justify_rem: i64,
    pub(super) auto_space: AutoSpace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum JustifyPaint {
    #[default]
    None,
    Spaces,
    Chars,
}

#[derive(Clone)]
pub(super) struct RotatedTextLine {
    pub(super) text: String,
    pub(super) sz: u32,
    pub(super) origin_left_twip: i64,
    pub(super) origin_top_twip: i64,
    pub(super) body_w_twip: i64,
    pub(super) fonts: RunFonts,
    pub(super) color: [u8; 3],
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) escapement_deg: f64,
}

pub(super) fn layout_of(
    pkg: &Package,
    doc_part: &str,
    root: &Element,
    dpi: RenderDpi,
) -> Result<Layout, Error> {
    let mut body = None;
    let mut page_bg = None;
    for child in root.element_children() {
        match child.local_name() {
            "body" => {
                if body.is_some() {
                    return Err(unsupported());
                }
                body = Some(child);
            }
            "background" => {
                page_bg = accept_background_auto(pkg, doc_part, child)?;
            }
            _ => return Err(unsupported()),
        }
    }
    let body = body.ok_or_else(unsupported)?;
    let defaults = parse_plain_defaults(pkg, doc_part)?;

    let sections = body_sections(pkg, doc_part, body, dpi, &defaults)?;
    if sections.is_empty() {
        return Err(unsupported());
    }
    let last_sect = sections
        .last()
        .map(|(_, sect)| *sect)
        .ok_or_else(unsupported)?;
    let stories: Vec<&[StoryItem]> = sections.iter().map(|(story, _)| story.as_slice()).collect();
    let plan = build_note_plan_many(pkg, doc_part, last_sect, &stories, dpi, &defaults)?;
    let needs_fields = sections.iter().any(|(story, _)| story_has_fields(story));
    let bookmark_texts = collect_story_bookmark_texts(&sections);
    let mut num_pages = 1i64;
    let mut assembled = None;
    let mut prior_bookmark_pages = std::collections::HashMap::new();
    let mut bookmarks_ready = false;
    for _ in 0..8 {
        let mut bookmark_pages = prior_bookmark_pages.clone();
        assembled = Some(layout_document_sections(
            pkg,
            doc_part,
            &sections,
            dpi,
            &defaults,
            &plan,
            num_pages,
            &bookmark_texts,
            &mut bookmark_pages,
            bookmarks_ready,
        )?);
        prior_bookmark_pages = bookmark_pages;
        let n =
            i64::try_from(assembled.as_ref().unwrap().pages.len()).map_err(|_| unsupported())?;
        if !needs_fields || (bookmarks_ready && n == num_pages) {
            break;
        }
        bookmarks_ready = true;
        num_pages = n;
    }
    let mut assembled = assembled.ok_or_else(unsupported)?;
    assembled.page_bg = page_bg;
    Ok(assembled)
}

pub(super) struct SectGeom {
    pub(super) page_w: i64,
    pub(super) page_h: i64,
    /// pgMar/@footer (ECMA 17.6.11); default 708. Used by framePr
    /// yAlign=outside + vAnchor=page (typo_top = page_h - h - footer/2).
    pub(super) footer_dist: i64,
    pub(super) top: i64,
    pub(super) left: i64,
    /// 偶数页相对奇数页的水平平移。未开镜像或左右相等时为 0。
    pub(super) even_shift: i64,
    pub(super) body_w: i64,
    pub(super) body_h: i64,
    pub(super) n_cols: i64,
    pub(super) col_space: i64,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) page_start: i64,
    /// Official pgNumType/@fmt for PAGE / w:pgNum (default decimal).
    pub(super) page_num_fmt: String,
    pub(super) page_borders: Option<PageBorders>,
    /// Official docGrid type=lines + linePitch (twips). None = no line-grid snap.
    /// linesAndChars with the same pitch uses this snap on ASCII Calibri sz=22.
    pub(super) doc_grid_lines_pitch: Option<i64>,
    /// True when the pitch came from type=linesAndChars (≡ lines snap, t579).
    pub(super) doc_grid_lines_and_chars: bool,
    /// True when type=snapToChars (t603): same vertical snap as lines, plus a
    /// measured first-line left nudge on Latin Hello (~99 twip @ default sz).
    pub(super) doc_grid_snap_to_chars: bool,
    /// Official lnNumType countBy=1. None = no line numbers.
    pub(super) ln_num: Option<LnNumSpec>,
    /// Official sectPr vAlign. top|both keep body origin; center|bottom shift
    /// a single short page's content band (t551 Hello ink y).
    pub(super) v_align: VAlign,
}

/// Official countBy=1 line numbers (t476/t544).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LnNumSpec {
    /// Twips from left margin to the trailing space after the digits.
    /// Omitted distance behaves as 360.
    pub(super) distance_twip: i64,
    /// Number painted on the first body line.
    /// Official: omitted start -> 1; start=N -> N+1 (Word ExportAsFixedFormat).
    pub(super) first: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PageBorderSide {
    pub(super) color: [u8; 3],
    pub(super) space_twip: i64,
    pub(super) sz_twip: i64,
    /// Official border val family (same invent-free set as run w:bdr).
    pub(super) kind: super::wrap_indent::RunBorderKind,
    /// Official shadow=1|true|on (t577). pgBorders: inset main by sz on all
    /// sides (outer R/B fixed); pBdr: top+sz, right+sz, bottom+2*sz, left fixed.
    pub(super) shadow: bool,
}

#[derive(Clone, Copy)]
pub(super) struct PageBorders {
    pub(super) top: Option<PageBorderSide>,
    pub(super) left: Option<PageBorderSide>,
    pub(super) bottom: Option<PageBorderSide>,
    pub(super) right: Option<PageBorderSide>,
    /// Official ExportAsFixedFormat (t575u): offsetFrom=text places the outer
    /// edge at margin - space_eff - sz (space_eff = space_pt & 31). page keeps
    /// outer at space_eff from the page edge.
    pub(super) offset_from_text: bool,
    /// Official pgBorders/@display (t462u): firstPage paints only the first
    /// page of the section, notFirstPage paints every page except the first.
    pub(super) display: PageBorderDisplay,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PageBorderDisplay {
    All,
    FirstPage,
    NotFirstPage,
}

/// Official inner left/right inset besides `space` when a left or right
/// single pBdr is present. Independent of sz and font size (measured on
/// 11/14 pt, space=0/1/8, sz=4/12, left indent, firstLine, center, and
/// a later paragraph).
pub(super) const PBDR_LR_INSET_TWIP: i64 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ParaBorders {
    pub(super) top: Option<PageBorderSide>,
    pub(super) left: Option<PageBorderSide>,
    pub(super) bottom: Option<PageBorderSide>,
    pub(super) right: Option<PageBorderSide>,
    /// Official between on consecutive matching short left Latin paras.
    /// None means omitted, unmatched, or val=nil (a no-op).
    pub(super) between: Option<PageBorderSide>,
}

impl ParaBorders {
    pub(super) fn top_pad(self) -> i64 {
        // Official (t577) pBdr shadow: top_pad grows by sz so typo shifts +sz
        // while border_y0 stays; paint then places main at y0+sz.
        self.top
            .map(|s| {
                let pad = page_border_side_pad(s);
                if s.shadow {
                    pad.saturating_add(s.sz_twip.max(1))
                } else {
                    pad
                }
            })
            .unwrap_or(0)
    }

    pub(super) fn bottom_pad(self) -> i64 {
        // Official (t577): with top already shifting typo by sz, bottom_pad +sz
        // makes the outer bottom grow by 2*sz (main + L).
        self.bottom
            .map(|s| {
                let pad = page_border_side_pad(s);
                if s.shadow {
                    pad.saturating_add(s.sz_twip.max(1))
                } else {
                    pad
                }
            })
            .unwrap_or(0)
    }
}

/// Official pad outside content for one border side (matches run w:bdr).
pub(super) fn page_border_side_pad(side: PageBorderSide) -> i64 {
    use super::wrap_indent::RunBorderKind;
    let sz = side.sz_twip.max(1);
    match side.kind {
        RunBorderKind::Double => side.space_twip.saturating_add(sz.saturating_mul(3)),
        RunBorderKind::Triple => side.space_twip.saturating_add(sz.saturating_mul(5)),
        RunBorderKind::ThinThickSmallGap | RunBorderKind::ThickThinSmallGap => {
            side.space_twip.saturating_add(sz).saturating_add(30)
        }
        RunBorderKind::ThinThickThinSmallGap => {
            side.space_twip.saturating_add(sz).saturating_add(60)
        }
        RunBorderKind::ThinThickMediumGap | RunBorderKind::ThickThinMediumGap => {
            side.space_twip.saturating_add(sz.saturating_mul(2))
        }
        RunBorderKind::ThinThickThinMediumGap => {
            side.space_twip.saturating_add(sz.saturating_mul(3))
        }
        RunBorderKind::ThinThickLargeGap | RunBorderKind::ThickThinLargeGap => {
            side.space_twip.saturating_add(sz).saturating_add(45)
        }
        RunBorderKind::ThinThickThinLargeGap => side
            .space_twip
            .saturating_add(sz.saturating_mul(2))
            .saturating_add(60),
        // Official (t576): threeD* pad = space + sz + 2*max(15, sz/2).
        RunBorderKind::ThreeDEmboss | RunBorderKind::ThreeDEngrave => {
            let outer = (sz / 2).max(15);
            side.space_twip
                .saturating_add(sz)
                .saturating_add(outer.saturating_mul(2))
        }
        // Official (t599/t604): wave family art band beyond space (run pad).
        RunBorderKind::Wave | RunBorderKind::DashDotStroked => side.space_twip.saturating_add(60),
        RunBorderKind::DoubleWave => side.space_twip.saturating_add(105),
        _ => side.space_twip.saturating_add(sz),
    }
}

/// Official `w:framePr` wrap on a rectangular frame (around/auto/tight/through
/// are identical on the measured rectangle; notBeside is top-and-bottom;
/// none is out of flow with no wrap box).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameWrap {
    Around,
    NotBeside,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameHAnchor {
    Margin,
    Page,
    /// Official typo at the body origin (dropCap+around, and a measured
    /// rectangular wrap) is typo-identical to margin with the same x.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameVAnchor {
    Margin,
    Page,
    /// Official typo at the body origin is typo-identical to margin with the same y.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameXAlign {
    Offset,
    /// Official typo: typo_left = margin + (body_w - frame_w) / 2, hAnchor=margin.
    /// hAnchor=page uses typo_left = (page_w - frame_w) / 2; text at body origin
    /// is typo-identical to margin.
    Center,
    /// Official typo: typo_left = margin + body_w - frame_w, hAnchor=margin.
    /// hAnchor=page uses typo_left = page_w - frame_w.
    Right,
    /// Official typo: vAnchor/hAnchor=margin ≡ left; hAnchor=page uses typo_left=0
    /// (≡ left+page / x=0+page on first-page LTR).
    Inside,
    /// Official typo on the first (odd) default LTR page is typo-identical to right.
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameYAlign {
    Offset,
    /// Official typo: typo_top = margin + (body_h - frame_h) / 2, vAnchor=margin.
    /// vAnchor=page uses typo_top = (page_h - frame_h) / 2 (typo-identical on
    /// default equal-margin A4).
    Center,
    /// Official typo: typo_top = margin + body_h - frame_h, vAnchor=margin.
    Bottom,
    /// Official typo at the body origin is typo-identical to y=0.
    Inline,
    /// Official typo on the first default page is typo-identical to top.
    Inside,
    /// Official typo: vAnchor=margin ≡ bottom; vAnchor=page uses
    /// page_h - h - footer/2 (pgMar/@footer).
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ParaFrame {
    pub(super) wrap: FrameWrap,
    pub(super) w_twip: i64,
    pub(super) h_twip: i64,
    pub(super) h_space: i64,
    pub(super) v_space: i64,
    pub(super) x_twip: i64,
    pub(super) y_twip: i64,
    pub(super) x_align: FrameXAlign,
    pub(super) y_align: FrameYAlign,
    pub(super) h_anchor: FrameHAnchor,
    pub(super) v_anchor: FrameVAnchor,
    /// Official dropCap+around with no explicit w/h uses the typo width
    /// of the drop letter and one typo line of height. Not a lines*em box.
    pub(super) typo_extent: bool,
}

pub(super) struct PendingFramePaint {
    pub(super) page: usize,
    pub(super) typo_left: i64,
    pub(super) typo_top: i64,
    pub(super) frame_w: i64,
    /// Official dropCap typo-extent: paint content_w may include typo-rounding slack.
    pub(super) typo_extent: bool,
    pub(super) line: PendingText,
}

#[derive(Clone, Default)]
pub(super) struct StyleRunDefaults {
    pub(super) sz: Option<u32>,
    pub(super) bold: Option<bool>,
    pub(super) italic: Option<bool>,
    pub(super) color: Option<[u8; 3]>,
    pub(super) fonts: Option<RunFonts>,
    pub(super) shd_fill: Option<ShdPaint>,
}

/// Official (t603): snapToChars on short Latin Calibri Hello nudges first-line
/// left by ~99 twip (measured across A4/Letter margins @96). Independent of
/// linePitch. Residuals vs official AA remain.
fn apply_doc_grid_snap_to_chars_x(pages: &mut [Page]) -> Result<(), Error> {
    const SNAP_X_TWIP: i64 = 99;
    if pages.len() != 1 {
        return Err(unsupported());
    }
    let page = &mut pages[0];
    for line in &mut page.texts {
        line.left_twip = line
            .left_twip
            .checked_add(SNAP_X_TWIP)
            .ok_or_else(unsupported)?;
    }
    Ok(())
}

fn apply_doc_grid_lines_first_line(
    story: &[StoryItem],
    pages: &mut [Page],
    pitch: i64,
    lines_and_chars: bool,
) -> Result<(), Error> {
    // Official (t528/t543/t579): type=lines + linePitch on Calibri body text.
    // - sz22/28/56 single paragraph: first-line baseline += (snapped-natural)/2
    // - sz22 multi paragraph (t543 multi Line1/2/3): same first-line shift, then
    //   each next line is +snapped from the previous (gaps == snapped).
    // linesAndChars ≡ lines on Latin/CJK single+multi Hello/Line samples (t579).
    if pages.len() != 1 {
        return Err(unsupported());
    }
    if story.is_empty() {
        return Err(unsupported());
    }
    let mut sz = None;
    for item in story {
        if !item.floats.is_empty() {
            return Err(unsupported());
        }
        let StoryPara::Text(pending) = &item.para else {
            return Err(unsupported());
        };
        if pending.before_twip != 0
            || pending.after_twip != 0
            || !pending.fonts.ascii.eq_ignore_ascii_case("Calibri")
        {
            return Err(unsupported());
        }
        match pending.line {
            LineSpacing::Auto {
                two_hundred_fortieths: 240,
            } => {}
            _ => return Err(unsupported()),
        }
        let _ = lines_and_chars;
        match sz {
            None => sz = Some(pending.sz),
            Some(s) if s == pending.sz => {}
            _ => return Err(unsupported()),
        }
    }
    let sz = sz.ok_or_else(unsupported)?;
    // Larger sizes locked only on single-para official PDFs (t543 sz28/sz56).
    if sz != DEFAULT_SZ && story.len() != 1 {
        return Err(unsupported());
    }
    let page = &mut pages[0];
    if page.texts.len() != story.len()
        || !page.images.is_empty()
        || !page.tables.is_empty()
        || !page.maths.is_empty()
        || !page.rotated_texts.is_empty()
    {
        return Err(unsupported());
    }
    for line in &page.texts {
        if line.sz != sz || line.body_sz != sz {
            return Err(unsupported());
        }
    }
    let (shift, snapped) = doc_grid_shift_and_snapped(pitch, sz)?;
    // Stable top order: layout emits body lines in story order.
    let first_top = page.texts[0]
        .top_twip
        .checked_add(shift)
        .ok_or_else(unsupported)?;
    if first_top < 0 {
        return Err(unsupported());
    }
    for (i, line) in page.texts.iter_mut().enumerate() {
        let i64_i = i64::try_from(i).map_err(|_| unsupported())?;
        let top = first_top
            .checked_add(i64_i.checked_mul(snapped).ok_or_else(unsupported)?)
            .ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        line.top_twip = top;
    }
    Ok(())
}

/// Official docGrid type=lines + linePitch>0. charSpace and other types are not this snap.
pub(super) fn doc_grid_lines_pitch(sect: &Element) -> Result<Option<i64>, Error> {
    let Some(el) = sect.child_by_local("docGrid") else {
        return Ok(None);
    };
    if el.element_children().next().is_some() {
        return Ok(None);
    }
    let mut ty = None;
    let mut pitch = None;
    let mut saw_char_space = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "type" => ty = Some(value.as_str()),
            "linePitch" => {
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                pitch = Some(n);
            }
            "charSpace" => saw_char_space = true,
            _ => {}
        }
    }
    let char_space_zero_or_absent = if !saw_char_space {
        true
    } else {
        el.attr_local("charSpace") == Some("0")
    };
    // Official (t605): snapToChars keeps linePitch snap with nonzero charSpace
    // (short Latin Hello). lines / linesAndChars still require charSpace 0/absent.
    if !char_space_zero_or_absent && ty != Some("snapToChars") {
        return Ok(None);
    }
    // Official (t528/t476/t511): type=linesAndChars + linePitch on Latin Hello
    // matches type=lines + the same linePitch (same x, same first-line y).
    // charSpace=0 on that linesAndChars sample is also identical.
    // Official (t603/t605): snapToChars + linePitch>0 uses the same first-line
    // vertical snap as lines; +99twip x nudge; nonzero charSpace residuals noted.
    if matches!(
        ty,
        Some("lines") | Some("linesAndChars") | Some("snapToChars")
    ) {
        if saw_char_space && ty == Some("lines") {
            return Ok(None);
        }
        if let Some(n) = pitch {
            if n > 0 {
                return Ok(Some(n));
            }
        }
    }
    Ok(None)
}

fn doc_grid_is_lines_and_chars(sect: &Element) -> bool {
    let Some(el) = sect.child_by_local("docGrid") else {
        return false;
    };
    el.attr_local("type") == Some("linesAndChars")
}

fn doc_grid_is_snap_to_chars(sect: &Element) -> bool {
    let Some(el) = sect.child_by_local("docGrid") else {
        return false;
    };
    el.attr_local("type") == Some("snapToChars")
}

/// Official (t476/t544): lnNumType countBy=1.
/// Trailing space after the digits sits at leftMargin - distance.
/// Omitted distance = 360 twips. Digits are Calibri tabular (advance
/// 1038/2048 em each) and right-align to that space: left =
/// space_origin - n_digits * advance.
/// First line number: omitted start -> 1; start=N -> N+1 (Word Export).
/// Later single-line body paras increment by 1 on the same page.
fn ln_num_count_by_one(sect: &Element) -> Option<LnNumSpec> {
    let el = sect.child_by_local("lnNumType")?;
    if el.element_children().next().is_some() {
        return None;
    }
    let mut count_by = None;
    let mut distance = None;
    let mut start = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "countBy" => count_by = value.parse::<i64>().ok(),
            "distance" => distance = value.parse::<i64>().ok(),
            "start" => start = value.parse::<i64>().ok(),
            "restart" => match value.as_str() {
                "newPage" | "newSection" | "continuous" => {}
                _ => return None,
            },
            _ => return None,
        }
    }
    if count_by != Some(1) {
        return None;
    }
    if let Some(s) = start {
        if s < 0 {
            return None;
        }
    }
    let dist = distance.unwrap_or(360);
    if dist < 0 {
        return None;
    }
    // Official ExportAsFixedFormat: omitted start paints 1; start=N paints N+1.
    let first = start.unwrap_or(0).saturating_add(1);
    Some(LnNumSpec {
        distance_twip: dist,
        first,
    })
}

/// Calibri digits 0-9 share advance 1038/2048 em. em twips = sz(half-points) * 10.
fn calibri_digit_advance_twip(sz: u32) -> i64 {
    let num = 1038i64 * i64::from(sz) * 10;
    (num + 1024) / 2048
}

fn apply_ln_num_count_by_one(
    story: &[StoryItem],
    pages: &mut [Page],
    margin_left: i64,
    spec: LnNumSpec,
) -> Result<(), Error> {
    // Locked: one page, Calibri sz=22 ASCII body paras, one painted line each.
    // countBy=1; multi-digit and multi-line OK. Wrapped lines / other sz NI.
    if pages.len() != 1 || story.is_empty() {
        return Err(unsupported());
    }
    if story.len() > 64 {
        return Err(unsupported());
    }
    for item in story {
        if !item.floats.is_empty() {
            return Err(unsupported());
        }
        let StoryPara::Text(pending) = &item.para else {
            return Err(unsupported());
        };
        if pending.sz != DEFAULT_SZ
            || pending.indent_twip != 0
            || pending.before_twip != 0
            || pending.after_twip != 0
            || pending.bold
            || pending.italic
            || !pending.fonts.ascii.eq_ignore_ascii_case("Calibri")
            || !pending.text.is_ascii()
        {
            return Err(unsupported());
        }
    }
    let page = &mut pages[0];
    if page.texts.len() != story.len()
        || !page.images.is_empty()
        || !page.tables.is_empty()
        || !page.maths.is_empty()
        || !page.rotated_texts.is_empty()
    {
        return Err(unsupported());
    }
    let space_origin = margin_left
        .checked_sub(spec.distance_twip)
        .ok_or_else(unsupported)?;
    let mut extras = Vec::with_capacity(story.len());
    for (i, line) in page.texts.iter().enumerate() {
        if line.sz != DEFAULT_SZ || line.body_sz != DEFAULT_SZ || line.bold || line.italic {
            return Err(unsupported());
        }
        let n = spec.first.checked_add(i as i64).ok_or_else(unsupported)?;
        if n <= 0 {
            return Err(unsupported());
        }
        let label = n.to_string();
        if !label.bytes().all(|b| b.is_ascii_digit()) {
            return Err(unsupported());
        }
        let digits = label.len() as i64;
        let adv = calibri_digit_advance_twip(line.sz);
        let width = adv.checked_mul(digits).ok_or_else(unsupported)?;
        let left = space_origin.checked_sub(width).ok_or_else(unsupported)?;
        if left < 0 {
            return Err(unsupported());
        }
        let mut num = line.clone();
        num.text = label;
        num.left_twip = left;
        extras.push(num);
    }
    page.texts.extend(extras);
    Ok(())
}

/// Official Export (t528 sz22; t543 sz28/sz56 + multi sz22):
/// natural line = integer sz*25000/2048 twips (line_advance_twip).
/// snapped = ceil(natural / linePitch) * linePitch.
/// first baseline moves down by floor((snapped - natural) / 2);
/// later lines advance by snapped (multi sz22).
pub(super) fn doc_grid_first_line_shift_twip(pitch: i64, sz: u32) -> Result<i64, Error> {
    Ok(doc_grid_shift_and_snapped(pitch, sz)?.0)
}

fn doc_grid_shift_and_snapped(pitch: i64, sz: u32) -> Result<(i64, i64), Error> {
    // Official sizes only: sz22 (t528/t543), sz28/sz56 (t543 single-para).
    if pitch <= 0 || !matches!(sz, DEFAULT_SZ | 28 | 56) {
        return Err(unsupported());
    }
    let natural = line_advance_twip(sz)?;
    if natural <= 0 {
        return Err(unsupported());
    }
    let slots = natural.checked_add(pitch - 1).ok_or_else(unsupported)? / pitch;
    let snapped = slots.checked_mul(pitch).ok_or_else(unsupported)?;
    let extra = snapped.checked_sub(natural).ok_or_else(unsupported)?;
    if extra < 0 {
        return Err(unsupported());
    }
    Ok((extra / 2, snapped))
}

/// Official ExportAsFixedFormat (t551): sectPr vAlign top|both ≡ omitted;
/// center|bottom shift a one-page short Hello body band. Multi-page or
/// overflowing content stays NI until measured.
pub(super) fn parse_sect_v_align(sect: &Element) -> Result<VAlign, Error> {
    let Some(el) = sect.child_by_local("vAlign") else {
        return Ok(VAlign::Top);
    };
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" || val.is_some() {
            return Err(unsupported());
        }
        val = Some(value.as_str());
    }
    match val.unwrap_or("top") {
        "top" | "both" => Ok(VAlign::Top),
        "center" => Ok(VAlign::Center),
        "bottom" => Ok(VAlign::Bottom),
        _ => Err(unsupported()),
    }
}

fn page_content_y_span(page: &Page) -> Option<(i64, i64)> {
    let mut top = None;
    let mut bottom = None;
    let mut note = |t: i64, b: i64| {
        top = Some(top.map_or(t, |u: i64| u.min(t)));
        bottom = Some(bottom.map_or(b, |u: i64| u.max(b)));
    };
    for t in &page.texts {
        let h = line_advance_twip(t.sz).unwrap_or(240);
        note(t.top_twip, t.top_twip.saturating_add(h));
    }
    for t in &page.rotated_texts {
        let h = line_advance_twip(t.sz).unwrap_or(240);
        note(t.origin_top_twip, t.origin_top_twip.saturating_add(h));
    }
    for img in &page.images {
        // height_px at unknown dpi → use top only as span start; assume >=1 twip
        note(img.top_twip, img.top_twip.saturating_add(1));
    }
    for tbl in &page.tables {
        let h: i64 = tbl.row_heights.iter().copied().sum();
        note(tbl.top_twip, tbl.top_twip.saturating_add(h));
    }
    for r in &page.rules {
        note(
            r.top_twip,
            r.top_twip.saturating_add(r.thickness_twip.max(1)),
        );
    }
    for r in &page.fills {
        note(
            r.top_twip,
            r.top_twip.saturating_add(r.thickness_twip.max(1)),
        );
    }
    for m in &page.maths {
        note(
            m.top_twip,
            m.top_twip.saturating_add(m.layout.height_twip.max(1)),
        );
    }
    for (_, y) in &page.comment_anchors {
        note(*y, y.saturating_add(1));
    }
    match (top, bottom) {
        (Some(t), Some(b)) if b > t => Some((t, b)),
        _ => None,
    }
}

fn shift_page_y(page: &mut Page, dy: i64) {
    if dy == 0 {
        return;
    }
    for t in &mut page.texts {
        t.top_twip = t.top_twip.saturating_add(dy);
    }
    for t in &mut page.rotated_texts {
        t.origin_top_twip = t.origin_top_twip.saturating_add(dy);
    }
    for img in &mut page.images {
        img.top_twip = img.top_twip.saturating_add(dy);
    }
    for tbl in &mut page.tables {
        tbl.top_twip = tbl.top_twip.saturating_add(dy);
    }
    for r in &mut page.rules {
        r.top_twip = r.top_twip.saturating_add(dy);
    }
    for r in &mut page.fills {
        r.top_twip = r.top_twip.saturating_add(dy);
    }
    for m in &mut page.maths {
        m.top_twip = m.top_twip.saturating_add(dy);
    }
    for (_, y) in &mut page.comment_anchors {
        *y = y.saturating_add(dy);
    }
}

/// Official (t551/t553): each page's body band shifts for vAlign=center|bottom.
/// Short one-page Hello ink y matches. Multi-page: a page whose first ink is
/// below the body top (leading empty lines) uses margin_top as band top
/// (t553 page-break / two-page Hello). Full pages (content_h >= body_h) keep
/// layout. Content above the body top stays NI.
pub(super) fn apply_sect_v_align(
    pages: &mut [Page],
    v_align: VAlign,
    margin_top: i64,
    body_h: i64,
) -> Result<(), Error> {
    if matches!(v_align, VAlign::Top) {
        return Ok(());
    }
    for page in pages.iter_mut() {
        apply_page_v_align(page, v_align, margin_top, body_h)?;
    }
    Ok(())
}

fn apply_page_v_align(
    page: &mut Page,
    v_align: VAlign,
    margin_top: i64,
    body_h: i64,
) -> Result<(), Error> {
    let Some((span_top, span_bottom)) = page_content_y_span(page) else {
        return Ok(());
    };
    if span_top < margin_top.saturating_sub(20) {
        return Err(unsupported());
    }
    // Band uses layout cursor when empty line boxes extend past ink (t553).
    let band_bottom = span_bottom.max(page.laid_bottom_twip);
    let line = line_advance_twip(DEFAULT_SZ).unwrap_or(240);
    let band_top = if span_top > margin_top.saturating_add(line / 2) {
        margin_top
    } else {
        span_top
    };
    let content_h = band_bottom.saturating_sub(band_top);
    if content_h <= 0 {
        return Ok(());
    }
    if content_h >= body_h {
        // Official filled page keeps the laid origin (t553 two-page p1).
        return Ok(());
    }
    let room = body_h.saturating_sub(content_h);
    let dy = match v_align {
        VAlign::Center => room / 2,
        VAlign::Bottom => room,
        VAlign::Top => 0,
    };
    let target_top = margin_top.saturating_add(dy);
    let shift = target_top.saturating_sub(band_top);
    shift_page_y(page, shift);
    Ok(())
}

/// 装订线在上时，非零 gutter 改加到上边距。这条排法还没有金样，先报未实现。
fn settings_gutter_at_top(theme: Option<(&Package, &str)>) -> bool {
    let Some((pkg, doc_part)) = theme else {
        return false;
    };
    let Ok(Some(part)) = super::super::notes::settings_part_name(pkg, doc_part) else {
        return false;
    };
    let Ok(bytes) = pkg.get(&part) else {
        return false;
    };
    let Ok(doc) = xml::parse(bytes) else {
        return false;
    };
    super::super::hf::bool_prop(&doc.root, "gutterAtTop")
}

pub(super) fn parse_sect_geom(
    sect: &Element,
    dpi: RenderDpi,
    running_page_no: i64,
    theme: Option<(&Package, &str)>,
) -> Result<SectGeom, Error> {
    if !sect_is_plain(sect, true, theme) {
        return Err(unsupported());
    }
    let page_w = page_twip(sect, "w")?;
    let page_h = page_twip(sect, "h")?;
    let mut top = margin(sect, "top")?;
    let bottom = margin(sect, "bottom")?;
    let mut left = margin(sect, "left")?;
    let mut right = margin(sect, "right")?;
    let mirror_on = sect
        .child_by_local("mirrorMargins")
        .is_some_and(|el| parse_on_off(el, true).unwrap_or(false));
    let mut gutter = 0i64;
    if let Some(mar) = sect.child_by_local("pgMar") {
        if let Some(raw) = mar.attr_local("gutter") {
            gutter = parse_twip(raw)?;
        }
    }
    if gutter != 0 {
        if settings_gutter_at_top(theme) {
            top += gutter;
        } else {
            let rtl = sect
                .child_by_local("rtlGutter")
                .is_some_and(|el| parse_on_off(el, true).unwrap_or(false));
            if rtl {
                right += gutter;
            } else {
                left += gutter;
            }
        }
    }
    // 先按奇数页边距排版。偶数页若打开镜像，稍后再平移。
    let even_shift = if mirror_on { right - left } else { 0 };
    let body_h = page_h - top - bottom;
    let body_w = page_w - left - right;
    if body_h <= 0 || body_w <= 0 {
        return Err(unsupported());
    }
    // 画布像素只用于 PNG 分配和尺寸校验，分页仍用上面的 twip 几何。
    let width_px = twip_px(page_w, dpi)?;
    let height_px = twip_px(page_h, dpi)?;
    let (page_start_raw, page_num_fmt) = sect_page_start_and_fmt(sect, running_page_no)?;
    let page_start = adjust_page_start_for_break(page_start_raw, sect_break_type(sect)?)?;
    let (n_cols, col_space) = parse_sect_cols(sect)?;
    let _ = col_width_twip(body_w, n_cols, col_space)?;
    let page_borders = match sect.child_by_local("pgBorders") {
        Some(el) => parse_pg_borders(el, theme)?,
        None => None,
    };
    let footer_dist = footer_distance_twip(sect)?;
    Ok(SectGeom {
        page_w,
        page_h,
        footer_dist,
        top,
        left,
        even_shift,
        body_w,
        body_h,
        n_cols,
        col_space,
        width_px,
        height_px,
        page_start,
        page_num_fmt,
        page_borders,
        doc_grid_lines_pitch: doc_grid_lines_pitch(sect)?,
        doc_grid_lines_and_chars: doc_grid_is_lines_and_chars(sect),
        doc_grid_snap_to_chars: doc_grid_is_snap_to_chars(sect),
        ln_num: ln_num_count_by_one(sect),
        v_align: parse_sect_v_align(sect)?,
    })
}

pub(super) const DEFAULT_TWO_COL_SPACE_TWIP: i64 = 720;

pub(super) fn parse_sect_cols(sect: &Element) -> Result<(i64, i64), Error> {
    let Some(el) = sect.child_by_local("cols") else {
        return Ok((1, 0));
    };
    parse_sect_cols_child(el)
}

pub(super) fn parse_sect_cols_child(el: &Element) -> Result<(i64, i64), Error> {
    // Official ExportAsFixedFormat (t466u): num=1 with space and/or equalWidth
    // is zero-px vs omitted single-column Hello. Multi-col equalWidth stays NI.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    // Official ExportAsFixedFormat (t474): @sep 0|1 on num=1 and num=2 is
    // zero-px vs omitted sep (PDF draws no column rule). Accept as no-op.
    let mut num = None;
    let mut space_raw = None;
    let mut equal_width = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "num" => num = Some(value.as_str()),
            "space" => space_raw = Some(value.as_str()),
            "equalWidth" => equal_width = Some(value.as_str()),
            "sep" => match value.as_str() {
                "0" | "1" | "false" | "true" | "off" | "on" => {}
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        }
    }
    let n = match num.unwrap_or("1") {
        "1" => 1,
        "2" => 2,
        _ => return Err(unsupported()),
    };
    if n == 1 {
        if let Some(raw) = space_raw {
            let s = parse_twip(raw)?;
            if s < 0 {
                return Err(unsupported());
            }
        }
        if let Some(eq) = equal_width {
            match eq {
                "0" | "1" | "false" | "true" | "off" | "on" => {}
                _ => return Err(unsupported()),
            }
        }
        return Ok((1, 0));
    }
    if equal_width.is_some() {
        return Err(unsupported());
    }
    let space = match space_raw {
        None => DEFAULT_TWO_COL_SPACE_TWIP,
        Some(raw) => {
            let s = parse_twip(raw)?;
            if s != DEFAULT_TWO_COL_SPACE_TWIP {
                return Err(unsupported());
            }
            s
        }
    };
    Ok((n, space))
}

pub(super) fn col_width_twip(body_w: i64, n_cols: i64, col_space: i64) -> Result<i64, Error> {
    if n_cols <= 0 {
        return Err(unsupported());
    }
    if n_cols == 1 {
        if col_space != 0 {
            return Err(unsupported());
        }
        return Ok(body_w);
    }
    let gaps = n_cols.saturating_sub(1).saturating_mul(col_space);
    if body_w <= gaps {
        return Err(unsupported());
    }
    let remain = body_w - gaps;
    if remain % n_cols != 0 {
        return Err(unsupported());
    }
    let w = remain / n_cols;
    if w <= 0 {
        return Err(unsupported());
    }
    Ok(w)
}

pub(super) fn sect_break_type(sect: &Element) -> Result<&str, Error> {
    Ok(sect
        .child_by_local("type")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("nextPage"))
}

/// Official ExportAsFixedFormat starts evenPage, oddPage, and nextColumn
/// on a new page, typo-identical to nextPage. It does not emit a blank
/// filler page. nextColumn does not start mid-page in the next column.
pub(super) fn sect_break_starts_next_page(sect: &Element) -> Result<bool, Error> {
    match sect_break_type(sect)? {
        "nextPage" | "continuous" | "evenPage" | "oddPage" | "nextColumn" => Ok(true),
        _ => Err(unsupported()),
    }
}

/// Official printed PAGE numbers (footer, computed at export) start the
/// section on the required parity: evenPage bumps an odd nominal start by
/// one; oddPage bumps an even nominal start by one. Later exported pages
/// increment from that first printed number; no skipped numbers appear
/// in the export.
pub(super) fn adjust_page_start_for_break(start: i64, typ: &str) -> Result<i64, Error> {
    match typ {
        "evenPage" if start % 2 != 0 => Ok(start.saturating_add(1)),
        "oddPage" if start % 2 == 0 => Ok(start.saturating_add(1)),
        "nextPage" | "continuous" | "evenPage" | "oddPage" | "nextColumn" => Ok(start),
        _ => Err(unsupported()),
    }
}

pub(super) fn layout_document_sections(
    pkg: &Package,
    doc_part: &str,
    sections: &[(Vec<StoryItem>, &Element)],
    dpi: RenderDpi,
    defaults: &RunFonts,
    plan: &NotePlan,
    num_pages: i64,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmark_pages: &mut std::collections::HashMap<String, i64>,
    bookmarks_ready: bool,
) -> Result<Layout, Error> {
    let mut pages: Vec<Page> = Vec::new();
    let mut headers: Vec<Page> = Vec::new();
    let mut footers: Vec<Page> = Vec::new();
    let mut page_sizes: Vec<(u32, u32)> = Vec::new();
    let mut running_page_no = 1i64;
    let comments = super::super::comment_paint::load_comments(pkg, doc_part)?;
    let stories: Vec<&[StoryItem]> = sections.iter().map(|(s, _)| s.as_slice()).collect();
    for (index, (story, sect)) in sections.iter().enumerate() {
        if index > 0 {
            let prev = sections[index - 1].1;
            if !sect_break_starts_next_page(prev)? {
                return Err(unsupported());
            }
        }
        let geom = parse_sect_geom(sect, dpi, running_page_no, Some((pkg, doc_part)))?;
        let place_endnotes = index + 1 == sections.len();
        let mut sect_pages = layout_body_pages(
            story,
            geom.left,
            geom.top,
            geom.body_w,
            geom.body_h,
            geom.n_cols,
            geom.col_space,
            geom.page_w,
            geom.page_h,
            geom.footer_dist,
            dpi,
            geom.page_start,
            num_pages,
            &geom.page_num_fmt,
            bookmark_texts,
            bookmark_pages,
            bookmarks_ready,
            plan,
            place_endnotes,
            if place_endnotes {
                Some(stories.as_slice())
            } else {
                None
            },
        )?;
        if sect_pages.is_empty() {
            sect_pages = vec![Page::default()];
        }
        apply_sect_v_align(&mut sect_pages, geom.v_align, geom.top, geom.body_h)?;
        if let Some(pitch) = geom.doc_grid_lines_pitch {
            apply_doc_grid_lines_first_line(
                story,
                &mut sect_pages,
                pitch,
                geom.doc_grid_lines_and_chars,
            )?;
            if geom.doc_grid_snap_to_chars {
                apply_doc_grid_snap_to_chars_x(&mut sect_pages)?;
            }
        }
        if let Some(spec) = geom.ln_num {
            apply_ln_num_count_by_one(story, &mut sect_pages, geom.left, spec)?;
        }
        place_comment_balloons(
            &mut sect_pages,
            &comments,
            geom.left,
            geom.body_w,
            geom.page_w,
            geom.page_h,
            geom.top,
            dpi,
        )?;
        let sect_headers = layout_headers_for_pages(
            pkg,
            doc_part,
            sect,
            geom.left,
            geom.body_w,
            geom.page_h,
            dpi,
            defaults,
            sect_pages.len(),
            geom.page_start,
            num_pages,
            &geom.page_num_fmt,
        )?;
        let sect_footers = layout_footers_for_pages(
            pkg,
            doc_part,
            sect,
            geom.left,
            geom.body_w,
            geom.page_h,
            dpi,
            defaults,
            sect_pages.len(),
            geom.page_start,
            num_pages,
            &geom.page_num_fmt,
        )?;
        if sect_headers.len() != sect_pages.len() || sect_footers.len() != sect_pages.len() {
            return Err(unsupported());
        }
        if let Some(borders) = geom.page_borders {
            for (sect_page_index, page) in sect_pages.iter_mut().enumerate() {
                let show = match borders.display {
                    PageBorderDisplay::All => true,
                    PageBorderDisplay::FirstPage => sect_page_index == 0,
                    PageBorderDisplay::NotFirstPage => sect_page_index != 0,
                };
                if !show {
                    continue;
                }
                push_page_border_rules(
                    page,
                    geom.page_w,
                    geom.page_h,
                    geom.top,
                    geom.left,
                    geom.body_w,
                    geom.body_h,
                    borders,
                )?;
            }
        }
        running_page_no = geom
            .page_start
            .saturating_add(i64::try_from(sect_pages.len()).map_err(|_| unsupported())?);
        if geom.even_shift != 0 {
            for (i, page) in sect_pages.iter_mut().enumerate() {
                let page_no = geom.page_start.saturating_add(i as i64);
                if page_no % 2 == 0 {
                    shift_page_x(page, geom.even_shift);
                }
            }
        }
        for _ in 0..sect_pages.len() {
            page_sizes.push((geom.width_px, geom.height_px));
        }
        pages.append(&mut sect_pages);
        headers.extend(sect_headers);
        footers.extend(sect_footers);
    }
    if pages.is_empty() || page_sizes.len() != pages.len() {
        return Err(unsupported());
    }
    Ok(Layout {
        dpi,
        pages,
        headers,
        footers,
        page_sizes,
        page_bg: None,
    })
}

pub(super) fn header_distance_twip(sect: &Element) -> Result<i64, Error> {
    hf_distance_twip(sect, "header")
}

/// `w:pgMar/@w:footer`：页底到页脚内容底（ECMA 17.6.11）。缺省 708，不是正文 bottom 的 1440。
pub(super) fn footer_distance_twip(sect: &Element) -> Result<i64, Error> {
    hf_distance_twip(sect, "footer")
}

pub(super) fn hf_distance_twip(sect: &Element, local: &str) -> Result<i64, Error> {
    let Some(mar) = sect.child_by_local("pgMar") else {
        return Ok(708);
    };
    match mar.attr_local(local) {
        None => Ok(708),
        Some(raw) => {
            let n = parse_twip(raw)?;
            if n < 0 {
                return Err(unsupported());
            }
            Ok(n)
        }
    }
}

/// 解析并排版唯一的 default 页眉。无引用 → 空；有图/表/域/奇偶首页 → NI。
pub(super) fn sect_title_page(sect: &Element) -> bool {
    super::super::hf::on_off_opt(sect, "titlePg").unwrap_or(false)
}

pub(super) fn sect_page_start_or(sect: &Element, fallback: i64) -> Result<i64, Error> {
    Ok(sect_page_start_and_fmt(sect, fallback)?.0)
}

/// Parse pgNumType start + fmt. Official (t581/t583): without PAGE/pgNum every
/// measured fmt (incl. ordinal/cardinalText/russian*) is zero-px vs omitted.
/// With PAGE/pgNum, paint uses `page_num_fmt_canonical` (roman/letter/chicago/
/// decimal aliases plus ordinal/cardinalText/ordinalText/numberInDash/russian*).
pub(super) fn sect_page_start_and_fmt(
    sect: &Element,
    fallback: i64,
) -> Result<(i64, String), Error> {
    let Some(el) = sect.child_by_local("pgNumType") else {
        return Ok((fallback, "decimal".into()));
    };
    let mut start: Option<i64> = None;
    let mut fmt = "decimal".to_string();
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "start" => {
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                start = Some(n);
            }
            "fmt" => {
                if value.is_empty() {
                    // omit → decimal
                } else if note_fmt_is_supported(value) {
                    // Accept the same ST_NumberFormat set as empty-refs note
                    // numFmt. Paint subset is gated in format_page_number.
                    fmt = value.to_string();
                } else {
                    return Err(unsupported());
                }
            }
            // Official (t467u, Hello without PAGE): chapStyle is zero-px vs
            // omitted; accept non-neg int as no-op.
            "chapStyle" => {
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
            }
            // Official (t475): chapSep hyphen|period|colon|emDash|enDash are
            // zero-px vs omitted on Hello without PAGE. Accept as no-ops.
            "chapSep" => match value.as_str() {
                "hyphen" | "period" | "colon" | "emDash" | "enDash" | "endash" => {}
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        }
    }
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    Ok((start.unwrap_or(fallback), fmt))
}

pub(super) fn hf_type_for_page(
    title_pg: bool,
    even_and_odd: bool,
    page_index: usize,
    page_start: i64,
) -> super::super::hf::HfType {
    if title_pg && page_index == 0 {
        return super::super::hf::HfType::First;
    }
    let page_no = page_start.saturating_add(page_index as i64);
    if even_and_odd && page_no % 2 == 0 {
        super::super::hf::HfType::Even
    } else {
        super::super::hf::HfType::Default
    }
}

pub(super) fn layout_headers_for_pages(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    page_count: usize,
    page_start: i64,
    num_pages: i64,
    page_num_fmt: &str,
) -> Result<Vec<Page>, Error> {
    layout_hf_for_pages(
        pkg,
        doc_part,
        sect,
        super::super::hf::HfKind::Header,
        margin_left,
        body_w,
        page_h,
        dpi,
        defaults,
        page_count,
        page_start,
        num_pages,
        page_num_fmt,
        layout_header_part,
    )
}

pub(super) fn layout_footers_for_pages(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    page_count: usize,
    page_start: i64,
    num_pages: i64,
    page_num_fmt: &str,
) -> Result<Vec<Page>, Error> {
    layout_hf_for_pages(
        pkg,
        doc_part,
        sect,
        super::super::hf::HfKind::Footer,
        margin_left,
        body_w,
        page_h,
        dpi,
        defaults,
        page_count,
        page_start,
        num_pages,
        page_num_fmt,
        layout_footer_part,
    )
}

pub(super) fn layout_hf_for_pages(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    kind: super::super::hf::HfKind,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    page_count: usize,
    page_start: i64,
    num_pages: i64,
    page_num_fmt: &str,
    layout_part: fn(
        &Package,
        &str,
        &Element,
        i64,
        i64,
        i64,
        RenderDpi,
        &RunFonts,
        &FieldCtx,
    ) -> Result<Page, Error>,
) -> Result<Vec<Page>, Error> {
    let title_pg = sect_title_page(sect);
    let even_and_odd = super::super::hf::even_and_odd_headers(pkg, doc_part)?;
    let rels = crate::opc::Relationships::from_package(pkg, doc_part)?;
    let local = match kind {
        super::super::hf::HfKind::Header => "headerReference",
        super::super::hf::HfKind::Footer => "footerReference",
    };
    let map = super::super::hf::explicit_refs(sect, local, kind, doc_part, &rels)?;
    let num_section_pages = i64::try_from(page_count).map_err(|_| unsupported())?;
    let mut out = Vec::with_capacity(page_count);
    for i in 0..page_count {
        let typ = hf_type_for_page(title_pg, even_and_odd, i, page_start);
        let page = match map.get(&typ) {
            None => Page::default(),
            Some(part) => {
                let ctx = FieldCtx {
                    page_no: page_start.saturating_add(i as i64),
                    num_pages,
                    section_pages: num_section_pages,
                    page_num_fmt: page_num_fmt.to_string(),
                    bookmark_pages: std::collections::HashMap::new(),
                    bookmark_texts: std::collections::HashMap::new(),
                    bookmarks_ready: false,
                };
                layout_part(
                    pkg,
                    part,
                    sect,
                    margin_left,
                    body_w,
                    page_h,
                    dpi,
                    defaults,
                    &ctx,
                )?
            }
        };
        out.push(page);
    }
    Ok(out)
}

pub(super) fn layout_header_part(
    pkg: &Package,
    part: &str,
    sect: &Element,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    field_ctx: &FieldCtx,
) -> Result<Page, Error> {
    let header_top = header_distance_twip(sect)?;
    if header_top >= page_h {
        return Err(unsupported());
    }
    let bytes = pkg.get(part)?;
    let doc = xml::parse(bytes)?;
    if doc.root.local_name() != "hdr" {
        return Err(unsupported());
    }
    let items = hf_story(pkg, part, &doc.root, dpi, defaults, Some(field_ctx))?;
    if items.is_empty() {
        return Ok(Page::default());
    }
    // 页眉不跨页；可用高度为页高减去页眉顶距。
    let avail = page_h.saturating_sub(header_top);
    let page_w = margin_left
        .saturating_add(body_w)
        .saturating_add(margin_left);
    let pages = layout_story(
        &items,
        margin_left,
        header_top,
        body_w,
        avail,
        1,
        0,
        page_w,
        page_h,
        footer_distance_twip(sect)?,
        dpi,
        field_ctx.page_no,
        field_ctx.num_pages,
        &field_ctx.page_num_fmt,
        field_ctx.section_pages,
        &[],
        &NotePlan::default(),
        &field_ctx.bookmark_texts,
        &mut field_ctx.bookmark_pages.clone(),
        field_ctx.bookmarks_ready,
        false,
    )?;
    if pages.len() != 1 {
        return Err(unsupported());
    }
    pages.into_iter().next().ok_or_else(unsupported)
}

pub(super) fn layout_footer_part(
    pkg: &Package,
    part: &str,
    sect: &Element,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    field_ctx: &FieldCtx,
) -> Result<Page, Error> {
    let footer_dist = footer_distance_twip(sect)?;
    if footer_dist <= 0 || footer_dist >= page_h {
        return Err(unsupported());
    }
    let bytes = pkg.get(part)?;
    let doc = xml::parse(bytes)?;
    if doc.root.local_name() != "ftr" {
        return Err(unsupported());
    }
    let items = hf_story(pkg, part, &doc.root, dpi, defaults, Some(field_ctx))?;
    if items.is_empty() {
        return Ok(Page::default());
    }
    // 先在页顶排版量高度，再把内容底对齐到 page_h - @footer；向上长，不把正文原点上推。
    let page_w = margin_left
        .saturating_add(body_w)
        .saturating_add(margin_left);
    let pages = layout_story(
        &items,
        margin_left,
        0,
        body_w,
        page_h,
        1,
        0,
        page_w,
        page_h,
        footer_distance_twip(sect)?,
        dpi,
        field_ctx.page_no,
        field_ctx.num_pages,
        &field_ctx.page_num_fmt,
        field_ctx.section_pages,
        &[],
        &NotePlan::default(),
        &field_ctx.bookmark_texts,
        &mut field_ctx.bookmark_pages.clone(),
        field_ctx.bookmarks_ready,
        false,
    )?;
    if pages.len() != 1 {
        return Err(unsupported());
    }
    let mut page = pages.into_iter().next().ok_or_else(unsupported)?;
    if page_is_empty(&page) {
        return Ok(Page::default());
    }
    let content_bottom = page_content_bottom(&page, dpi)?;
    let target_bottom = page_h - footer_dist;
    let shift = target_bottom - content_bottom;
    shift_page(&mut page, shift)?;
    Ok(page)
}

pub(super) fn page_is_empty(page: &Page) -> bool {
    page.texts.is_empty()
        && page.images.is_empty()
        && page.tables.is_empty()
        && page.maths.is_empty()
        && page.fills.is_empty()
        && page.pattern_fills.is_empty()
}

pub(super) fn page_content_bottom(page: &Page, dpi: RenderDpi) -> Result<i64, Error> {
    let mut bottom = 0i64;
    for line in &page.texts {
        let b = line.top_twip.saturating_add(line_advance_twip(line.sz)?);
        if b > bottom {
            bottom = b;
        }
    }
    for img in &page.images {
        let h = (f64::from(img.height_px) * 1440.0 / dpi.get()).round() as i64;
        let b = img.top_twip.saturating_add(h.max(0));
        if b > bottom {
            bottom = b;
        }
    }
    for tbl in &page.tables {
        let h = tbl
            .row_heights
            .iter()
            .copied()
            .fold(0i64, i64::saturating_add);
        let b = tbl.top_twip.saturating_add(h);
        if b > bottom {
            bottom = b;
        }
    }
    for math in &page.maths {
        let b = math.top_twip.saturating_add(math.layout.height_twip.max(0));
        if b > bottom {
            bottom = b;
        }
    }
    for fill in &page.fills {
        let b = fill.top_twip.saturating_add(fill.thickness_twip.max(0));
        if b > bottom {
            bottom = b;
        }
    }
    for fill in &page.pattern_fills {
        let b = fill.top_twip.saturating_add(fill.thickness_twip.max(0));
        if b > bottom {
            bottom = b;
        }
    }
    Ok(bottom)
}

pub(super) fn shift_page(page: &mut Page, shift: i64) -> Result<(), Error> {
    for line in &mut page.texts {
        let top = line.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        line.top_twip = top;
    }
    for img in &mut page.images {
        let top = img.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        img.top_twip = top;
    }
    for tbl in &mut page.tables {
        let top = tbl.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        tbl.top_twip = top;
    }
    for math in &mut page.maths {
        let top = math.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        math.top_twip = top;
    }
    for fill in &mut page.fills {
        let top = fill.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        fill.top_twip = top;
    }
    for fill in &mut page.pattern_fills {
        let top = fill.top_twip.checked_add(shift).ok_or_else(unsupported)?;
        if top < 0 {
            return Err(unsupported());
        }
        fill.top_twip = top;
    }
    Ok(())
}

pub(super) fn hf_story(
    pkg: &Package,
    part: &str,
    root: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    field_ctx: Option<&FieldCtx>,
) -> Result<Vec<StoryItem>, Error> {
    let mut story = Vec::new();
    for child in root.element_children() {
        match child.local_name() {
            "p" => {
                let item = paragraph_kind(pkg, part, child, dpi, defaults, field_ctx, None)?;
                reject_mirror_indents_outside_body(&item)?;
                story.push(item);
            }
            "tbl" => {
                story.push(StoryItem {
                    para: StoryPara::Table(parse_plain_table(pkg, part, child, dpi, defaults, 0)?),
                    floats: Vec::new(),
                    bookmark_names: Vec::new(),
                    bookmark_texts: Vec::new(),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    let flagged = story.iter().any(|it| story_contextual_spacing(&it.para));
    reject_multi_item_contextual(flagged, story.len())?;
    Ok(story)
}

fn seal_laid_bottom(pages: &mut [Page], y: i64) {
    if let Some(page) = pages.last_mut() {
        if y > page.laid_bottom_twip {
            page.laid_bottom_twip = y;
        }
    }
}

pub(super) fn ensure_space(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    need: i64,
) -> Result<(), Error> {
    if need <= 0 {
        return Ok(());
    }
    if *y + need <= page_bottom {
        return Ok(());
    }
    if *at_page_top {
        return Err(unsupported());
    }
    seal_laid_bottom(pages, *y);
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
    if *y + need > page_bottom {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn start_new_page(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
) {
    if *at_page_top {
        return;
    }
    seal_laid_bottom(pages, *y);
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
}

/// Official leading type=page/column with following text, and a
/// pending type=column at the top of an empty page, still emit the
/// new page (the current page may be blank of typo and ink).
pub(super) fn force_new_page(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
) {
    seal_laid_bottom(pages, *y);
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
}

pub(super) fn force_new_page_in_story(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
    n_cols: i64,
) -> Result<(), Error> {
    if n_cols > 1 {
        return Err(unsupported());
    }
    force_new_page(pages, y, at_page_top, margin_top);
    Ok(())
}

pub(super) fn start_new_page_in_story(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
    n_cols: i64,
) -> Result<(), Error> {
    if n_cols > 1 {
        // Auto overflow from the bottom of a column, and a new page
        // inside a multi-column section, were not official-exported.
        return Err(unsupported());
    }
    start_new_page(pages, y, at_page_top, margin_top);
    Ok(())
}

pub(super) fn ensure_space_in_story(
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    need: i64,
    n_cols: i64,
) -> Result<(), Error> {
    let n = pages.len();
    ensure_space(pages, y, at_page_top, margin_top, page_bottom, need)?;
    if n_cols > 1 && pages.len() != n {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn para_page_break_before(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.page_break_before,
        StoryPara::Text(line) => line.page_break_before,
        StoryPara::Image(img) => img.page_break_before,
        StoryPara::Mixed(m) => m.page_break_before,
        StoryPara::Table(_) => false,
    }
}

pub(super) fn para_keep_next(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.keep_next,
        StoryPara::Text(line) => line.keep_next,
        StoryPara::Image(img) => img.keep_next,
        StoryPara::Mixed(m) => m.keep_next,
        StoryPara::Table(_) => false,
    }
}

fn para_first_need(
    para: &StoryPara,
    body_w: i64,
    dpi: RenderDpi,
    capacity: &StoryCapacity,
) -> Result<i64, Error> {
    match para {
        StoryPara::Empty(flow) => Ok(capacity
            .units(flow.before.max(0))
            .saturating_add(capacity.empty_advance(flow)?)),
        StoryPara::Text(line) => {
            if line.frame.is_some() {
                // Official framed paragraphs are out of typo flow.
                return Ok(0);
            }
            let _ = indent_boxes_of(line, 0, body_w)?;
            let top_pad = line.pbdr.map(ParaBorders::top_pad).unwrap_or(0);
            Ok(capacity
                .units(line.before_twip.max(0).saturating_add(top_pad))
                .saturating_add(capacity.text_advance(line)?))
        }
        StoryPara::Image(img) => Ok(img.before_twip.max(0).saturating_add(emu_twip(img.cy_emu)?)),
        StoryPara::Mixed(m) => {
            let content_w = body_w.saturating_sub(m.indent_twip.max(0));
            if content_w <= 0 {
                return Err(unsupported());
            }
            let lines = wrap_mixed_lines(m, 0, content_w, dpi)?;
            let first = lines.first().map(|l| l.height_twip).unwrap_or(0);
            Ok(m.before_twip.max(0).saturating_add(first))
        }
        StoryPara::Table(table) => {
            let row_heights = table_row_heights(table, dpi)?;
            let table_h: i64 = row_heights.iter().copied().sum();
            if table_h <= 0 {
                return Err(unsupported());
            }
            Ok(table_h)
        }
    }
}

// 高精度正文按下一段能够留下的最少行数预检，避免把前段单独留在页底。
fn para_keep_next_need(
    para: &StoryPara,
    body_w: i64,
    dpi: RenderDpi,
    capacity: &StoryCapacity,
) -> Result<i64, Error> {
    let first = para_first_need(para, body_w, dpi, capacity)?;
    if !capacity.precise {
        return Ok(first);
    }
    let StoryPara::Text(line) = para else {
        return Ok(first);
    };
    if !line.keep_lines && !line.widow_control {
        return Ok(first);
    }
    let (_, _, first_w, rest_w) = indent_boxes_of(line, 0, body_w)?;
    let rows = typo_rows_of_text(line, first_w, rest_w, dpi)?.len();
    let need = if line.keep_lines {
        rows
    } else {
        widow_minimum_start_rows(rows)
    };
    let extra = i64::try_from(need.saturating_sub(1)).map_err(|_| unsupported())?;
    Ok(first.saturating_add(capacity.text_advance(line)?.saturating_mul(extra)))
}

fn widow_minimum_start_rows(rows: usize) -> usize {
    // 短段拆不开两组至少两行的内容；较长段可在页底留下两行。
    if rows < 4 {
        rows
    } else {
        2
    }
}

pub(super) fn para_block_height(
    para: &StoryPara,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    para_block_height_with_capacity(para, body_w, dpi, &StoryCapacity::default())
}

fn para_block_height_with_capacity(
    para: &StoryPara,
    body_w: i64,
    dpi: RenderDpi,
    capacity: &StoryCapacity,
) -> Result<i64, Error> {
    match para {
        StoryPara::Empty(flow) => Ok(capacity
            .units(flow.before.max(0).saturating_add(flow.after.max(0)))
            .saturating_add(capacity.empty_advance(flow)?)),
        StoryPara::Text(line) => {
            if line.frame.is_some() {
                return Ok(0);
            }
            let (_, _, first_w, rest_w) = indent_boxes_of(line, 0, body_w)?;
            let section = first_section_text(&line.text);
            let rows = if capacity.precise {
                typo_rows_of_text(line, first_w, rest_w, dpi)?
            } else if section.contains('\t') {
                if section.contains('\n') {
                    return Err(unsupported());
                }
                vec![section.to_string()]
            } else {
                wrap_text_lines_var(
                    section,
                    line.sz,
                    first_w,
                    rest_w,
                    dpi,
                    &line.fonts,
                    line.bold,
                    line.italic,
                    line.word_wrap_off,
                )?
            };
            reject_bidi_wrap(line, &rows)?;
            if line.word_wrap_off && first_w != rest_w {
                // Official typo was measured on default indents only.
                return Err(unsupported());
            }
            let n = i64::try_from(rows.len()).map_err(|_| unsupported())?;
            if n <= 0 {
                return Err(unsupported());
            }
            let top_pad = line.pbdr.map(ParaBorders::top_pad).unwrap_or(0);
            let bottom_pad = line.pbdr.map(ParaBorders::bottom_pad).unwrap_or(0);
            Ok(capacity
                .units(
                    line.before_twip
                        .max(0)
                        .saturating_add(top_pad)
                        .saturating_add(bottom_pad)
                        .saturating_add(line.after_twip.max(0)),
                )
                .saturating_add(capacity.text_advance(line)?.saturating_mul(n)))
        }
        StoryPara::Image(img) => Ok(img
            .before_twip
            .max(0)
            .saturating_add(emu_twip(img.cy_emu)?)
            .saturating_add(img.after_twip.max(0))),
        StoryPara::Mixed(m) => {
            let content_w = body_w.saturating_sub(m.indent_twip.max(0));
            if content_w <= 0 {
                return Err(unsupported());
            }
            let lines = wrap_mixed_lines(m, 0, content_w, dpi)?;
            let mut h = m.before_twip.max(0);
            for line in &lines {
                h = h.saturating_add(line.height_twip);
            }
            Ok(h.saturating_add(m.after_twip.max(0)))
        }
        StoryPara::Table(table) => {
            let row_heights = table_row_heights(table, dpi)?;
            let table_h: i64 = row_heights.iter().copied().sum();
            if table_h <= 0 {
                return Err(unsupported());
            }
            Ok(table_h)
        }
    }
}

pub(super) fn lines_fitting_now(
    y: i64,
    first_lead: i64,
    adv: i64,
    n: usize,
    page_bottom: i64,
) -> usize {
    if n == 0 || adv <= 0 {
        return 0;
    }
    if y.saturating_add(first_lead).saturating_add(adv) > page_bottom {
        return 0;
    }
    let mut count = 1usize;
    let mut yy = y.saturating_add(first_lead).saturating_add(adv);
    while count < n && yy.saturating_add(adv) <= page_bottom {
        yy = yy.saturating_add(adv);
        count += 1;
    }
    count
}

/// 多段流式排版。缺省行距见 `line_advance_twip`（Calibri TTF 2500/2048）；
/// 显式 `line`/`lineRule` 走 `line_advance_spaced`。段前在段起始计入一次。
/// 同一栏普通正文在同页只补段前超出上一段段后的部分；纯文本整篇仍走原有逐对段距，不重复扣。
/// 空段占一行当前行距。分页：`pageBreakBefore` / `keepNext` / `keepLines` / 缺省开启的 `widowControl`。
pub(super) fn layout_body_pages(
    story: &[StoryItem],
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    n_cols: i64,
    col_space: i64,
    page_w: i64,
    page_h: i64,
    footer_dist: i64,
    dpi: RenderDpi,
    page_start: i64,
    num_pages: i64,
    page_num_fmt: &str,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmark_pages: &mut std::collections::HashMap<String, i64>,
    bookmarks_ready: bool,
    plan: &NotePlan,
    place_endnotes: bool,
    endnote_stories: Option<&[&[StoryItem]]>,
) -> Result<Vec<Page>, Error> {
    let has_fields = story_has_fields(story);
    let has_own_notes = !story_note_refs(story).is_empty();
    let has_endnotes = place_endnotes
        && endnote_stories.is_some_and(|stories| {
            stories.iter().any(|s| {
                story_note_refs(s)
                    .iter()
                    .any(|(k, _)| *k == super::super::para::NoteKind::Endnote)
            })
        });
    if n_cols > 1 && (has_fields || has_own_notes || has_endnotes) {
        return Err(unsupported());
    }
    if !has_fields && !has_own_notes && !has_endnotes {
        return layout_story(
            story,
            margin_left,
            margin_top,
            body_w,
            body_h,
            n_cols,
            col_space,
            page_w,
            page_h,
            footer_dist,
            dpi,
            page_start,
            num_pages,
            page_num_fmt,
            1,
            &[],
            plan,
            bookmark_texts,
            bookmark_pages,
            bookmarks_ready,
            true,
        );
    }
    let mut section_pages = 1i64;
    let mut reserves: Vec<i64> = vec![0];
    let mut pages;
    let page_bottom = quantized_page_bottom(margin_top, body_h)?;
    let usable = page_bottom.saturating_sub(margin_top);
    let min_body = line_advance_twip(DEFAULT_SZ)?;
    for _ in 0..8 {
        pages = layout_story(
            story,
            margin_left,
            margin_top,
            body_w,
            body_h,
            n_cols,
            col_space,
            page_w,
            page_h,
            footer_dist,
            dpi,
            page_start,
            num_pages,
            page_num_fmt,
            section_pages,
            &reserves,
            plan,
            bookmark_texts,
            bookmark_pages,
            bookmarks_ready,
            true,
        )?;
        let n = i64::try_from(pages.len()).map_err(|_| unsupported())?;
        let mut needed = Vec::with_capacity(pages.len());
        for page in &pages {
            let h = footnote_area_height(&page.note_refs, plan, body_w, dpi)?;
            if h > 0 && h.saturating_add(min_body) > usable {
                return Err(unsupported());
            }
            needed.push(h);
        }
        if n == section_pages && needed == reserves {
            apply_footnote_areas(
                &mut pages,
                plan,
                margin_left,
                margin_top,
                body_w,
                body_h,
                dpi,
            )?;
            if place_endnotes {
                let fallback = [story];
                let stories = endnote_stories.unwrap_or(&fallback);
                apply_endnotes(
                    &mut pages,
                    stories,
                    plan,
                    margin_left,
                    margin_top,
                    body_w,
                    body_h,
                    dpi,
                )?;
            }
            return Ok(pages);
        }
        section_pages = n;
        reserves = needed;
    }
    Err(unsupported())
}

fn place_story_mixed_line(
    page: &mut Page,
    line: &MixedLine,
    top_twip: i64,
    dpi: RenderDpi,
    share_line: bool,
) -> Result<(), Error> {
    if share_line {
        place_body_mixed_line(page, line, top_twip, dpi)
    } else {
        place_mixed_line(page, line, top_twip, dpi)
    }
}

// 只在验证过的正文流启用。绘制仍接收整数 twip，分页保留余量。
#[derive(Default)]
struct StoryCapacity {
    precise: bool,
    page_count: usize,
    remainder: i64,
}

impl StoryCapacity {
    fn new(story: &[StoryItem], plain_body: bool) -> Self {
        Self {
            precise: plain_body
                && story.iter().all(|item| {
                    item.floats.is_empty()
                        && match &item.para {
                            StoryPara::Empty(flow) => {
                                flow.line == LineSpacing::default()
                                    && !flow.bidi
                                    && flow.pbdr.is_none()
                                    && flow.empty_line_units.is_some()
                            }
                            StoryPara::Text(line) => Self::plain_text_advance(line).is_some(),
                            _ => false,
                        }
                }),
            ..Self::default()
        }
    }

    fn plain_text_advance(line: &PendingText) -> Option<i64> {
        if line.line != LineSpacing::default()
            || line.pbdr.is_some()
            || line.run_bdr.is_some()
            || line.frame.is_some()
            || line.list_marker.is_some()
            || line.mid_ptab_jc.is_some()
            || line.trailing_column_empty_adv.is_some()
            || line.bidi
            || line.mirror_indents
            || line.ea_vert
            || line.ea_combine
            || line.fonts.cs_on
            || line.em != EmKind::None
            || line.vert_align != VertAlign::Baseline
            || !line
                .text
                .bytes()
                .all(|b| b == b'\n' || (b' '..=b'~').contains(&b))
        {
            return None;
        }
        body_single_line_units(line.sz, &line.fonts.ascii, line.bold, line.italic)
    }

    fn units(&self, twip: i64) -> i64 {
        if self.precise {
            twip.saturating_mul(LINE_DEN as i64)
        } else {
            twip
        }
    }

    fn empty_advance(&self, flow: &ParaFlow) -> Result<i64, Error> {
        if self.precise {
            flow.empty_line_units.ok_or_else(unsupported)
        } else {
            line_advance_spaced(DEFAULT_SZ, flow.line)
        }
    }

    fn text_advance(&self, line: &PendingText) -> Result<i64, Error> {
        if self.precise {
            Self::plain_text_advance(line).ok_or_else(unsupported)
        } else {
            text_line_advance_twip(line)
        }
    }

    fn at(&self, y: i64, pages: &[Page]) -> i64 {
        self.units(y)
            .saturating_add(if self.page_count == pages.len() {
                self.remainder
            } else {
                0
            })
    }

    fn advance(&mut self, y: &mut i64, pages: &[Page], line: i64) {
        if self.precise {
            let pos = self.at(*y, pages).saturating_add(line);
            let unit = LINE_DEN as i64;
            *y = pos.saturating_add(unit / 2).div_euclid(unit);
            self.remainder = pos.saturating_sub(self.units(*y));
            self.page_count = pages.len();
        } else {
            *y = y.saturating_add(line);
        }
    }

    fn ensure_space(
        &self,
        pages: &mut Vec<Page>,
        y: &mut i64,
        at_page_top: &mut bool,
        margin_top: i64,
        limit: i64,
        need: i64,
        n_cols: i64,
    ) -> Result<(), Error> {
        if !self.precise {
            return ensure_space_in_story(pages, y, at_page_top, margin_top, limit, need, n_cols);
        }
        let limit = self.units(limit);
        if self.at(*y, pages).saturating_add(need) <= limit {
            return Ok(());
        }
        if *at_page_top || self.units(margin_top).saturating_add(need) > limit {
            return Err(unsupported());
        }
        start_new_page_in_story(pages, y, at_page_top, margin_top, n_cols)
    }
}

pub(super) fn layout_story(
    story: &[StoryItem],
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    n_cols: i64,
    col_space: i64,
    page_w: i64,
    page_h: i64,
    footer_dist: i64,
    dpi: RenderDpi,
    page_start: i64,
    num_pages: i64,
    page_num_fmt: &str,
    section_pages: i64,
    fn_reserves: &[i64],
    plan: &NotePlan,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmark_pages: &mut std::collections::HashMap<String, i64>,
    bookmarks_ready: bool,
    is_body: bool,
) -> Result<Vec<Page>, Error> {
    let mut capacity = StoryCapacity::new(story, is_body && n_cols == 1 && fn_reserves.is_empty());
    // 特殊文字流仍沿用旧页底；普通正文直接使用节的可用高度。
    let adv11 = line_advance_twip(DEFAULT_SZ)?;
    let lines_fit = (body_h as u64).saturating_mul(LINE_DEN) / LINE_NUM;
    let usable = if capacity.precise {
        body_h
    } else {
        (lines_fit as i64).saturating_mul(adv11).min(body_h)
    };
    let page_bottom = margin_top.saturating_add(usable);
    let mut pages: Vec<Page> = vec![Page::default()];
    let body_limit = |pages: &[Page]| -> i64 {
        let i = pages.len().saturating_sub(1);
        page_bottom.saturating_sub(*fn_reserves.get(i).unwrap_or(&0))
    };
    let paint_w = col_width_twip(body_w, n_cols, col_space)?;
    let mut col_i = 0i64;
    let mut col_left = margin_left;
    let mut y = margin_top;
    let mut at_page_top = true;
    let mut wrap_boxes: Vec<WrapBox> = Vec::new();
    let mut frame_paints: Vec<PendingFramePaint> = Vec::new();
    // Official: a trailing w:br type=page starts a new page only when a
    // following paragraph (or later content) in this section needs it.
    // Official Export does not emit a blank page when the trailing break
    // is last in the section or document.
    let mut pending_page_break = false;
    let mut pending_column_break = false;
    let mut pending_column_empty_adv = 0i64;
    // 上一段普通正文已经落下的段后。新页、跨栏、硬分页和特殊流都会清掉。
    let mut prev_body_after: Option<i64> = None;
    // 整篇都是文字段时走原有逐对段距。这里只判一次，避免每段再分配一遍。
    let pure_body_text = body_text_paras(story).is_some();
    let join_body_spacing = is_body && !pure_body_text;

    for (idx, item) in story.iter().enumerate() {
        if pending_page_break {
            start_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
            prev_body_after = None;
            pending_page_break = false;
        }
        if pending_column_break {
            // Official: trailing or only type=column starts a new
            // page even at the top of an empty page, then reserves
            // one typo line (no visible glyph) before later content.
            force_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
            y = y.saturating_add(pending_column_empty_adv);
            at_page_top = false;
            prev_body_after = None;
            pending_column_break = false;
            pending_column_empty_adv = 0;
        }
        if n_cols > 1 && col_i > 0 {
            // A later paragraph in column 2 was not official-exported.
            return Err(unsupported());
        }
        if n_cols > 1 && !item.floats.is_empty() {
            return Err(unsupported());
        }
        let mut resolved_store: Option<StoryPara> = None;
        let mut next_store: Option<StoryPara> = None;
        let bind = |pages: &[Page],
                    store: &mut Option<StoryPara>,
                    original: &StoryPara,
                    bookmark_pages: &std::collections::HashMap<String, i64>|
         -> Result<(), Error> {
            let ctx = field_ctx_at(
                pages,
                page_start,
                num_pages,
                section_pages,
                page_num_fmt,
                bookmark_pages,
                bookmark_texts,
                bookmarks_ready,
            )?;
            *store = resolve_para(original, &ctx)?;
            Ok(())
        };
        bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
        let para = resolved_store.as_ref().unwrap_or(&item.para);
        if !item.floats.is_empty() && matches!(para, StoryPara::Image(_) | StoryPara::Table(_)) {
            return Err(unsupported());
        }
        if para_page_break_before(para) {
            start_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
            prev_body_after = None;
            bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
        }
        let para = resolved_store.as_ref().unwrap_or(&item.para);
        if para_keep_next(para) {
            if let Some(next) = story.get(idx + 1) {
                bind(&pages, &mut next_store, &next.para, bookmark_pages)?;
                let next_para = next_store.as_ref().unwrap_or(&next.para);
                if !para_page_break_before(next_para) {
                    let this_h = para_block_height_with_capacity(
                        &resolve_notes_para(para, plan)?,
                        paint_w,
                        dpi,
                        &capacity,
                    )?;
                    let next_need = para_keep_next_need(
                        &resolve_notes_para(next_para, plan)?,
                        paint_w,
                        dpi,
                        &capacity,
                    )?;
                    let (group_here, group_fresh) = {
                        let mut here = this_h.saturating_add(next_need);
                        let mut fresh = here;
                        // 纯文本整篇的预估保持原样。环绕框、下一段硬分页或段内换页分栏时不折抵。
                        if join_body_spacing
                            && wrap_boxes.is_empty()
                            && !para_embeds_flow_break(next_para)
                        {
                            if let (Some((before, after)), Some((next_before, _))) =
                                (story_spacing_pair(para), story_spacing_pair(next_para))
                            {
                                let this_ok = story_body_gap_eligible(para, item.floats.is_empty());
                                let next_ok =
                                    story_body_gap_eligible(next_para, next.floats.is_empty());
                                if this_ok && !at_page_top {
                                    if let Some(prev) = prev_body_after {
                                        here = here.saturating_sub(
                                            capacity.units(body_gap_overlap(before, prev)),
                                        );
                                    }
                                }
                                if this_ok && next_ok {
                                    let overlap =
                                        capacity.units(body_gap_overlap(next_before, after));
                                    here = here.saturating_sub(overlap);
                                    fresh = fresh.saturating_sub(overlap);
                                }
                            }
                        }
                        (here, fresh)
                    };
                    let limit = capacity.units(body_limit(&pages));
                    if capacity.at(y, &pages).saturating_add(group_here) > limit
                        && !at_page_top
                        && capacity.units(margin_top).saturating_add(group_fresh) <= limit
                    {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        prev_body_after = None;
                        bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
                    }
                }
            }
        }
        let para = resolved_store.as_ref().unwrap_or(&item.para);
        let notes_owned = resolve_notes_para(para, plan)?;
        let para = &notes_owned;
        if n_cols > 1 {
            if para_page_break_before(para) {
                return Err(unsupported());
            }
            match para {
                StoryPara::Text(line) => {
                    if line.indent_right != 0 || line.text.contains('\t') {
                        return Err(unsupported());
                    }
                    match line.jc {
                        None | Some(AlignPara::Left) => {}
                        _ => return Err(unsupported()),
                    }
                }
                StoryPara::Empty(_) => {}
                _ => return Err(unsupported()),
            }
        }
        let note_page_at = pages.len();
        {
            let ctx = field_ctx_at(
                &pages,
                page_start,
                num_pages,
                section_pages,
                page_num_fmt,
                bookmark_pages,
                bookmark_texts,
                bookmarks_ready,
            )?;
            for name in &item.bookmark_names {
                bookmark_pages.insert(name.clone(), ctx.page_no);
            }
        }
        // 每个段只可借用紧邻上一段的段后。特殊流不记录段后，自然打断抵扣。
        let prior_body_after = prev_body_after.take();
        match para {
            StoryPara::Empty(flow) => {
                if flow.bidi {
                    // Official bidi on an empty paragraph was not measured.
                    return Err(unsupported());
                }
                if flow.pbdr.is_some() {
                    // Official empty-paragraph pBdr was not measured in this batch.
                    return Err(unsupported());
                }
                let adv = capacity.empty_advance(flow)?;
                let before_use = flow.before.max(0);
                let total = capacity.units(before_use).saturating_add(adv);
                if flow.keep_lines {
                    let limit = capacity.units(body_limit(&pages));
                    if capacity.at(y, &pages).saturating_add(total) > limit
                        && !at_page_top
                        && capacity.units(margin_top).saturating_add(total) <= limit
                    {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                    }
                }
                let fn_limit = body_limit(&pages);
                capacity.ensure_space(
                    &mut pages,
                    &mut y,
                    &mut at_page_top,
                    margin_top,
                    fn_limit,
                    total,
                    n_cols,
                )?;
                // 换页后段前仍计（文档首页/段起始与 Word COM 一致；见 first-before 探针）。
                y = y.saturating_add(before_use);
                let page_index = current_page(&pages);
                place_floats(
                    &item.floats,
                    y,
                    pages.last_mut().ok_or_else(unsupported)?,
                    page_index,
                    &mut wrap_boxes,
                    page_w,
                    page_h,
                    margin_left,
                    margin_top,
                    body_w,
                    body_h,
                    margin_left,
                    body_w,
                    dpi,
                    0,
                )?;
                capacity.advance(&mut y, &pages, adv);
                at_page_top = false;
                y = y.saturating_add(flow.after.max(0));
            }
            StoryPara::Image(img) => {
                let before_use = img.before_twip.max(0);
                let h_twip = emu_twip(img.cy_emu)?;
                let fn_limit = body_limit(&pages);
                ensure_space_in_story(
                    &mut pages,
                    &mut y,
                    &mut at_page_top,
                    margin_top,
                    fn_limit,
                    before_use.saturating_add(h_twip),
                    n_cols,
                )?;
                let before_use = img.before_twip.max(0);
                y = y.saturating_add(before_use);
                let left_twip = margin_left.saturating_add(img.indent_twip.max(0));
                if left_twip < 0 {
                    return Err(unsupported());
                }
                let w_twip = emu_twip(img.cx_emu)?;
                if w_twip > body_w.saturating_sub(img.indent_twip.max(0)) {
                    return Err(unsupported());
                }
                pages
                    .last_mut()
                    .ok_or_else(unsupported)?
                    .images
                    .push(ImageBlit {
                        left_twip,
                        top_twip: y,
                        width_px: img.width_px,
                        height_px: img.height_px,
                        rgba: img.rgba.clone(),
                        front: false,
                        watermark: false,
                    });
                y = y.saturating_add(h_twip);
                at_page_top = false;
                y = y.saturating_add(img.after_twip.max(0));
            }
            StoryPara::Table(table) => {
                let row_heights = table_row_heights(table, dpi)?;
                let table_h: i64 = row_heights.iter().copied().sum();
                if table_h <= 0 || table.col_widths.is_empty() || row_heights.is_empty() {
                    return Err(unsupported());
                }
                let fn_limit = body_limit(&pages);
                ensure_space_in_story(
                    &mut pages,
                    &mut y,
                    &mut at_page_top,
                    margin_top,
                    fn_limit,
                    table_h,
                    n_cols,
                )?;
                bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
                let para = resolved_store.as_ref().unwrap_or(&item.para);
                let notes_owned = resolve_notes_para(para, plan)?;
                let StoryPara::Table(table) = &notes_owned else {
                    return Err(unsupported());
                };
                let (left_twip, laid) = laid_out_table(table, margin_left, body_w)?;
                let row_heights = table_row_heights(&laid, dpi)?;
                let page = pages.last_mut().ok_or_else(unsupported)?;
                page.tables.push(TableBlit {
                    left_twip,
                    top_twip: y,
                    col_widths: laid.col_widths.clone(),
                    row_heights: row_heights.clone(),
                    fills: laid.fills.clone(),
                    pattern_fills: laid.pattern_fills.clone(),
                    borders: laid.borders,
                    merges: laid.merges.clone(),
                    cell_borders: laid.cell_borders.clone(),
                });
                place_table_cells(&laid, left_twip, y, &row_heights, dpi, page)?;
                y = y.saturating_add(table_h);
                at_page_top = false;
            }
            StoryPara::Mixed(mixed) => {
                let share_line = is_body
                    && matches!(
                        mixed.line,
                        LineSpacing::Auto {
                            two_hundred_fortieths: 240,
                        }
                    );
                if !item.floats.is_empty() || !wrap_boxes.is_empty() {
                    let fn_limit = body_limit(&pages);
                    layout_mixed_with_floats(
                        mixed,
                        &item.floats,
                        &mut wrap_boxes,
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        margin_left,
                        margin_top,
                        body_w,
                        body_h,
                        page_w,
                        page_h,
                        fn_limit,
                        dpi,
                        n_cols,
                    )?;
                    continue;
                }
                let content_w = body_w.saturating_sub(mixed.indent_twip.max(0));
                if content_w <= 0 {
                    return Err(unsupported());
                }
                let left_base = margin_left.saturating_add(mixed.indent_twip.max(0));
                if left_base < 0 {
                    return Err(unsupported());
                }
                let eligible = join_body_spacing && mixed_body_gap_eligible(mixed, true);
                let full_lead = mixed.before_twip.max(0);
                let mut first_lead = same_page_body_before(
                    mixed.before_twip,
                    at_page_top,
                    eligible,
                    prior_body_after,
                );
                let after_twip = mixed.after_twip.max(0);
                let keep_lines = mixed.keep_lines;
                let widow_control = mixed.widow_control;
                let mut lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                if lines.is_empty() {
                    return Err(unsupported());
                }
                let line_sum = lines.iter().map(|l| l.height_twip).sum::<i64>();
                let total_fresh = full_lead.saturating_add(line_sum);
                // keepLines：整段能放到下一整页就先换页。
                let fits_here = {
                    let mut yy = y.saturating_add(first_lead);
                    let mut ok = true;
                    for line in &lines {
                        if yy.saturating_add(line.height_twip) > body_limit(&pages) {
                            ok = false;
                            break;
                        }
                        yy = yy.saturating_add(line.height_twip);
                    }
                    ok
                };
                let mut moved = false;
                if keep_lines && !fits_here && !at_page_top {
                    if margin_top.saturating_add(total_fresh) <= body_limit(&pages) {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        first_lead = full_lead;
                        moved = true;
                    }
                } else if widow_control && lines.len() >= 2 && !fits_here {
                    // 按行高估算当前页还能放下几行。
                    let mut yy = y.saturating_add(first_lead);
                    let mut fit = 0usize;
                    for line in &lines {
                        if yy.saturating_add(line.height_twip) > body_limit(&pages) {
                            break;
                        }
                        yy = yy.saturating_add(line.height_twip);
                        fit += 1;
                    }
                    let n = lines.len();
                    if fit == 1
                        && !at_page_top
                        && margin_top.saturating_add(total_fresh) <= body_limit(&pages)
                    {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        first_lead = full_lead;
                        moved = true;
                    } else if fit == n - 1 {
                        let take_here = n - 2;
                        // 两行且当前页只容一行、整段又放不进新页时，take_here 为 0，实际先换页。
                        // 页顶时 start_new_page 不换页，段前保持进入分支前的值。
                        let was_top = at_page_top;
                        for (i, line) in lines.into_iter().enumerate() {
                            if i == take_here {
                                start_new_page_in_story(
                                    &mut pages,
                                    &mut y,
                                    &mut at_page_top,
                                    margin_top,
                                    n_cols,
                                )?;
                            }
                            let lead = if i == 0 && take_here == 0 && !was_top {
                                full_lead
                            } else if i == 0 {
                                first_lead
                            } else {
                                0
                            };
                            let fn_limit = body_limit(&pages);
                            ensure_space_in_story(
                                &mut pages,
                                &mut y,
                                &mut at_page_top,
                                margin_top,
                                fn_limit,
                                lead.saturating_add(line.height_twip),
                                n_cols,
                            )?;
                            y = y.saturating_add(lead);
                            place_story_mixed_line(
                                pages.last_mut().ok_or_else(unsupported)?,
                                &line,
                                y,
                                dpi,
                                share_line,
                            )?;
                            y = y.saturating_add(line.height_twip);
                            at_page_top = false;
                        }
                        y = y.saturating_add(after_twip);
                        prev_body_after = if eligible { Some(after_twip) } else { None };
                        continue;
                    }
                }
                // 整段因首行放不下而换页时，先换页再按落地页重算 PAGE / NUMPAGES。
                // 新页用完整段前，不沿用上一页的段后。
                if !moved && !at_page_top {
                    let need_here = first_lead.saturating_add(lines[0].height_twip);
                    let need_fresh = full_lead.saturating_add(lines[0].height_twip);
                    if y.saturating_add(need_here) > body_limit(&pages) {
                        first_lead = full_lead;
                        if margin_top.saturating_add(need_fresh) <= body_limit(&pages) {
                            start_new_page_in_story(
                                &mut pages,
                                &mut y,
                                &mut at_page_top,
                                margin_top,
                                n_cols,
                            )?;
                            moved = true;
                        }
                    }
                }
                if moved {
                    bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
                    let para = resolved_store.as_ref().unwrap_or(&item.para);
                    let notes_owned = resolve_notes_para(para, plan)?;
                    let StoryPara::Mixed(mixed) = &notes_owned else {
                        return Err(unsupported());
                    };
                    lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                    if lines.is_empty() {
                        return Err(unsupported());
                    }
                }
                for (i, line) in lines.into_iter().enumerate() {
                    let lead = if i == 0 { first_lead } else { 0 };
                    let fn_limit = body_limit(&pages);
                    ensure_space_in_story(
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        margin_top,
                        fn_limit,
                        lead.saturating_add(line.height_twip),
                        n_cols,
                    )?;
                    y = y.saturating_add(lead);
                    place_story_mixed_line(
                        pages.last_mut().ok_or_else(unsupported)?,
                        &line,
                        y,
                        dpi,
                        share_line,
                    )?;
                    y = y.saturating_add(line.height_twip);
                    at_page_top = false;
                }
                y = y.saturating_add(after_twip);
                prev_body_after = if eligible { Some(after_twip) } else { None };
            }
            StoryPara::Text(line) => {
                reject_unmeasured_pbdr_stacks(line)?;
                if line.frame.is_some() {
                    if !item.floats.is_empty() || n_cols > 1 {
                        return Err(unsupported());
                    }
                    stash_frame_para(
                        line,
                        &mut wrap_boxes,
                        &mut frame_paints,
                        current_page(&pages),
                        margin_left,
                        margin_top,
                        body_w,
                        body_h,
                        page_w,
                        page_h,
                        footer_dist,
                        y,
                        at_page_top,
                        dpi,
                    )?;
                    continue;
                }
                if line.pbdr.is_some() && (!item.floats.is_empty() || !wrap_boxes.is_empty()) {
                    return Err(unsupported());
                }
                if !item.floats.is_empty() || !wrap_boxes.is_empty() {
                    let fn_limit = body_limit(&pages);
                    layout_text_with_floats(
                        line,
                        &item.floats,
                        &mut wrap_boxes,
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        margin_left,
                        margin_top,
                        body_w,
                        body_h,
                        page_w,
                        page_h,
                        fn_limit,
                        dpi,
                        n_cols,
                    )?;
                    continue;
                }
                reject_unmeasured_bidi(line)?;
                let page_index = pages.len().saturating_sub(1);
                let (first_left, rest_left, first_w, rest_w) =
                    indent_boxes_of_on_page(line, col_left, paint_w, page_index)?;
                let content_right = first_left.saturating_add(first_w);
                if line.text.contains('\u{0c}') || line.text.contains('\u{0e}') {
                    if line.pbdr.is_some() {
                        return Err(unsupported());
                    }
                    if line.text.contains('\u{0c}') && line.text.contains('\u{0e}') {
                        return Err(unsupported());
                    }
                    if n_cols > 1 {
                        if line.text.contains('\u{0c}') {
                            // type=page plus a multi-column section was not official-exported.
                            return Err(unsupported());
                        }
                        layout_column_break_text(
                            line,
                            &mut col_i,
                            n_cols,
                            margin_left,
                            paint_w,
                            col_space,
                            &mut col_left,
                            margin_top,
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            &body_limit,
                            dpi,
                        )?;
                        continue;
                    }
                    // In a single-column section official Export paints
                    // a same-paragraph continued type=column like type=page.
                    // A trailing type=column is not typo-identical: the
                    // next paragraph starts on the second typo line of
                    // the new page after one reserved typo line.
                    // A leading type=column with following text is
                    // typo-identical to a leading type=page.
                    if line.text == "\u{0e}" {
                        layout_only_column_break(
                            line,
                            &mut pending_column_break,
                            &mut pending_column_empty_adv,
                        )?;
                        continue;
                    }
                    if line.text.starts_with('\u{0e}') {
                        if line.text.ends_with('\u{0e}') {
                            // Leading plus trailing type=column in the
                            // same paragraph was not official-exported.
                            return Err(unsupported());
                        }
                        let mut mapped_line = line.clone();
                        mapped_line.text = line.text.replace('\u{0e}', "\u{0c}");
                        layout_leading_page_break_text(
                            &mapped_line,
                            first_left,
                            first_w,
                            rest_w,
                            content_right,
                            col_left,
                            margin_top,
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            &body_limit,
                            dpi,
                        )?;
                        continue;
                    }
                    if line.text.contains('\u{0e}') && line.text.ends_with('\u{0e}') {
                        layout_trailing_column_break_text(
                            line,
                            first_left,
                            rest_left,
                            first_w,
                            rest_w,
                            content_right,
                            col_left,
                            margin_top,
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            &mut pending_column_break,
                            &mut pending_column_empty_adv,
                            &body_limit,
                            dpi,
                        )?;
                        continue;
                    }
                    if line.text == "\u{0c}" {
                        layout_only_page_break(
                            line,
                            margin_top,
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            &mut pending_page_break,
                            &body_limit,
                        )?;
                        continue;
                    }
                    if line.text.starts_with('\u{0c}') {
                        if line.text.ends_with('\u{0c}') {
                            // Leading plus trailing type=page in the
                            // same paragraph was not official-exported.
                            return Err(unsupported());
                        }
                        layout_leading_page_break_text(
                            line,
                            first_left,
                            first_w,
                            rest_w,
                            content_right,
                            col_left,
                            margin_top,
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            &body_limit,
                            dpi,
                        )?;
                        continue;
                    }
                    let mapped = line.text.replace('\u{0e}', "\u{0c}");
                    let mut mapped_line = line.clone();
                    mapped_line.text = mapped;
                    layout_page_break_text(
                        &mapped_line,
                        first_left,
                        rest_left,
                        first_w,
                        rest_w,
                        content_right,
                        col_left,
                        margin_top,
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        &mut pending_page_break,
                        &body_limit,
                        dpi,
                    )?;
                    continue;
                }
                let rows = typo_rows_of_text(line, first_w, rest_w, dpi)?;
                let n = rows.len();
                if n == 0 {
                    return Err(unsupported());
                }
                reject_unmeasured_mirror_indents(line, pages.len().saturating_sub(1), n)?;
                if n_cols > 1 && (line.vert_align != VertAlign::Baseline || line.pbdr.is_some()) {
                    // Official t474: a two-column paragraph wraps inside the
                    // column width and continues on the next line of the same
                    // column. vertAlign or pBdr plus columns stays NI.
                    return Err(unsupported());
                }
                if n_cols > 1 && line.pbdr.is_some() {
                    return Err(unsupported());
                }
                let adv = capacity.text_advance(line)?;
                let merge_prev = official_pbdr_merged_with_prev(line, story, idx, n)?;
                let merge_next = official_pbdr_merged_with_next(line, story, idx, n)?;
                let top_pad = if merge_prev {
                    0
                } else {
                    line.pbdr.map(ParaBorders::top_pad).unwrap_or(0)
                };
                let bottom_pad = if merge_next {
                    0
                } else {
                    line.pbdr.map(ParaBorders::bottom_pad).unwrap_or(0)
                };
                let gap_eligible = join_body_spacing
                    && wrap_boxes.is_empty()
                    && text_body_gap_eligible(line, item.floats.is_empty());
                // 普通正文才改最小行距撑大后的绘制顶。分栏、绕排、边框和其它文字故事保持旧绘制。
                let plain_body_baseline = is_body
                    && n_cols == 1
                    && wrap_boxes.is_empty()
                    && item.floats.is_empty()
                    && line.pbdr.is_none();
                let full_lead = line.before_twip.max(0).saturating_add(top_pad);
                let mut first_lead = if pure_body_text {
                    first_lead_for_two_body_text(line, story, idx, at_page_top, top_pad)
                } else {
                    same_page_body_before(
                        line.before_twip,
                        at_page_top,
                        gap_eligible,
                        prior_body_after,
                    )
                    .saturating_add(top_pad)
                };
                let n_i64 = i64::try_from(n).map_err(|_| unsupported())?;
                let total_here = capacity
                    .units(first_lead.saturating_add(bottom_pad))
                    .saturating_add(adv.saturating_mul(n_i64));
                // 纯文本整篇的换页高度保持原算法。其它正文换到新页时改用完整段前。
                let total_fresh = if gap_eligible {
                    capacity
                        .units(full_lead.saturating_add(bottom_pad))
                        .saturating_add(adv.saturating_mul(n_i64))
                } else {
                    total_here
                };
                let limit = capacity.units(body_limit(&pages));
                let fit = lines_fitting_now(
                    capacity.at(y, &pages),
                    capacity.units(first_lead),
                    adv,
                    n,
                    limit,
                );
                if line.keep_lines && fit < n && !at_page_top {
                    if capacity.units(margin_top).saturating_add(total_fresh) <= limit {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        if gap_eligible {
                            first_lead = full_lead;
                        }
                    }
                } else if line.widow_control && n >= 2 && fit < n {
                    if line.pbdr.is_some() {
                        // Mid-paragraph page splits of a pBdr box were not official-exported.
                        return Err(unsupported());
                    }
                    let minimum = if capacity.precise {
                        widow_minimum_start_rows(n)
                    } else {
                        2
                    };
                    if fit > 0
                        && fit < minimum
                        && !at_page_top
                        && capacity.units(margin_top).saturating_add(total_fresh) <= limit
                    {
                        // 短段无法同时满足页底和下页的最少行数时整段换页。
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        if gap_eligible {
                            first_lead = full_lead;
                        }
                    } else if fit == n - 1 {
                        // 寡行：最后一行不能单独落到下页；先放下 n-2 行再分页。
                        // 两行时 n-2 为 0，循环一开始就换页，不能沿用同页折抵后的段前。
                        let take_here = n - 2;
                        let was_top = at_page_top;
                        for (i, row) in rows.into_iter().enumerate() {
                            if i == take_here {
                                start_new_page_in_story(
                                    &mut pages,
                                    &mut y,
                                    &mut at_page_top,
                                    margin_top,
                                    n_cols,
                                )?;
                            }
                            let lead = if i == 0 && take_here == 0 && !was_top && gap_eligible {
                                full_lead
                            } else if i == 0 {
                                first_lead
                            } else {
                                0
                            };
                            let fn_limit = body_limit(&pages);
                            capacity.ensure_space(
                                &mut pages,
                                &mut y,
                                &mut at_page_top,
                                margin_top,
                                fn_limit,
                                capacity.units(lead).saturating_add(adv),
                                n_cols,
                            )?;
                            y = y.saturating_add(lead);
                            let (base_left, content_w) = if i == 0 {
                                (first_left, first_w)
                            } else {
                                (rest_left, rest_w)
                            };
                            place_text_row(
                                pages.last_mut().ok_or_else(unsupported)?,
                                line,
                                &row,
                                base_left,
                                content_w,
                                margin_left,
                                content_right,
                                y,
                                dpi,
                                i == 0,
                                i + 1 == n,
                                plain_body_baseline,
                            )?;
                            capacity.advance(&mut y, &pages, adv);
                            at_page_top = false;
                        }
                        y = y.saturating_add(trailing_two_body_text_spacing(line, story, idx));
                        prev_body_after = gap_eligible.then_some(line.after_twip.max(0));
                        apply_trailing_column_pending(
                            line,
                            n_cols,
                            &mut pending_column_break,
                            &mut pending_column_empty_adv,
                        )?;
                        continue;
                    }
                }
                for (i, row) in rows.into_iter().enumerate() {
                    let lead = if i > 0 {
                        0
                    } else if gap_eligible
                        && capacity
                            .at(y, &pages)
                            .saturating_add(capacity.units(first_lead))
                            .saturating_add(adv)
                            > capacity.units(body_limit(&pages))
                    {
                        // 首行放不下，`ensure_space_in_story` 将以完整段前换页。
                        full_lead
                    } else {
                        first_lead
                    };
                    let fn_limit = body_limit(&pages);
                    capacity.ensure_space(
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        margin_top,
                        fn_limit,
                        capacity.units(lead).saturating_add(adv),
                        n_cols,
                    )?;
                    y = y.saturating_add(lead);
                    let (base_left, content_w) = if i == 0 {
                        (first_left, first_w)
                    } else {
                        (rest_left, rest_w)
                    };
                    place_text_row(
                        pages.last_mut().ok_or_else(unsupported)?,
                        line,
                        &row,
                        base_left,
                        content_w,
                        margin_left,
                        content_right,
                        y,
                        dpi,
                        i == 0,
                        i + 1 == n,
                        plain_body_baseline,
                    )?;
                    capacity.advance(&mut y, &pages, adv);
                    at_page_top = false;
                }
                if let Some(borders) = line.pbdr {
                    let typo_box_bottom = y;
                    let typo_box_top = typo_box_bottom.saturating_sub(adv.saturating_mul(n_i64));
                    let border_y0 = typo_box_top.saturating_sub(top_pad);
                    let v_extend = if merge_next {
                        official_between_rule(line, story, idx, n)?
                            .map(|side| page_border_side_pad(side).saturating_add(side.space_twip))
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    // rest_left already includes matching left indent from
                    // indent_boxes_of; box/between right stays on content_right.
                    push_para_border_rules(
                        pages.last_mut().ok_or_else(unsupported)?,
                        rest_left,
                        content_right,
                        border_y0,
                        typo_box_bottom,
                        borders,
                        !merge_prev,
                        !merge_next,
                        v_extend,
                    );
                }
                y = y.saturating_add(bottom_pad);
                if let Some(side) = official_between_rule(line, story, idx, n)? {
                    y = y.saturating_add(side.space_twip);
                    let left = rest_left.saturating_sub(PBDR_LR_INSET_TWIP);
                    let right = content_right.saturating_add(PBDR_LR_INSET_TWIP);
                    if right <= left
                        || y.saturating_add(side.sz_twip)
                            .saturating_add(side.space_twip)
                            > body_limit(&pages)
                    {
                        // Between packing across a page split was not official-exported.
                        return Err(unsupported());
                    }
                    push_border_rule(
                        pages.last_mut().ok_or_else(unsupported)?,
                        left,
                        y,
                        right.saturating_sub(left),
                        side.sz_twip,
                        side.color,
                    );
                    y = y
                        .saturating_add(side.sz_twip)
                        .saturating_add(side.space_twip);
                }
                y = y.saturating_add(trailing_two_body_text_spacing(line, story, idx));
                prev_body_after = gap_eligible.then_some(line.after_twip.max(0));
                apply_trailing_column_pending(
                    line,
                    n_cols,
                    &mut pending_column_break,
                    &mut pending_column_empty_adv,
                )?;
            }
        }
        let refs = para_note_refs(&item.para);
        if !refs.is_empty() {
            if pages.len() != note_page_at {
                // 含注引用的段若在段中跨页，不猜测注归属哪一页。
                return Err(unsupported());
            }
            pages
                .last_mut()
                .ok_or_else(unsupported)?
                .note_refs
                .extend(refs);
        }
    }
    // Official: a trailing type=column at the end of a section or
    // document still emits the reserved new page (blank of visible
    // ink). Unlike trailing type=page, do not drop it.
    if pending_column_break {
        force_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
    }
    paint_stashed_frames(&mut pages, &frame_paints, dpi)?;
    seal_laid_bottom(&mut pages, y);
    Ok(pages)
}
