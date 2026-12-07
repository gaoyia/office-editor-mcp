//! 把 docx 里没有可见内容的一页，或单节/多节、单段（可换行）的正文（拉丁或东亚文字，系统字体），画成 PNG。
//! 宽高按节的 `w:pgSz`，按请求 DPI 将 twip×dpi/1440 四舍五入。省略或 96 时与历史 `twip×96/1440` 像素一致。
//! 磅与 EMU 也按请求 DPI 原生换算（磅×dpi/72；嵌入图 extent 为 EMU×dpi/914400 截断，与历史 96 dpi 截断一致）。
//! 不要套用 Excel 先按 96 量化再放大的行高规则。只影响本次 PNG，不改源包，也不改系统 DPI。
//! 单节或多节（nextPage / evenPage / oddPage / nextColumn 分节）拉丁或东亚文字多段（可空段、段前段后、左缩进、首行/悬挂/右缩进；空格换行，东亚按字换行）已画；字形灰度仍暂缓。
//! 不透明 `wp:inline` PNG（按 extent 缩放；extent 像素仍按 EMU×dpi/914400 截断）与表（填色 + single/nil 边、tblGrid/tblInd/trHeight、默认单元格边距、表内拉丁或东亚文字）已画。
//! default / first / even 页眉/页脚拉丁或东亚文字（按 pgMar/@header 顶距、@footer 底距到内容底，正文不位移；titlePg 首页用 first，evenAndOddHeaders 偶数页用 even，其余用 default；缺部件则空白、不回退到 default）已画。页眉页脚内图（复用正文已覆盖的 inline 缩放/整像素裁剪/8 位透明与 `a:alphaModFix` 0..=100000 比例乘 alpha（四舍五入）再 src-over，以及浮动绕排子集）与表（含文字、合并与已覆盖的表样式子集）已画。表内 inline 文图混排（复用正文已覆盖的混排、缩放、整像素裁剪与 8 位透明，行高按文字与图共同撑开；正文表与页眉页脚表共用）已画；嵌套表（最多 10 层，复用已覆盖的表能力，正文与页眉页脚表共用；11 层及以上仍 NI）已画；单元格内浮动图仍 NI。页眉 DrawingML 文字水印与图片水印（页面对齐、可按 a:xfrm/@rot 旋转，画在正文表与文字之下）已画；页眉 VML（w:pict）文字路径水印（position:absolute，按样式宽高放在页边距左上与页眉顶距，按 textpath 字号勾边，宽度超出时压进形状宽度；不发明页心居中、旋转或冲蚀填充）已画；其它 VML pict 仍 NI。正文引用标记与页面底部的脚注区（含默认分隔线）、文档末尾的尾注已画（十进制、大小写罗马数字、大小写字母与芝加哥编号按节 footnotePr/endnotePr 的 numFmt 画出；仅写在 settings 上的 numFmt 官方仍画十进制，不按 settings 发明。脚注跟引用同页，超出一页则不拆条、整页 NI）。其它编号格式、beneathText、节末尾注、跨页续排与自定义标记仍 NI。正文与表单元格内常见 Office Math（上下标、分式、根式、求和/积分、函数名、默认括号、矩阵、普通数学斜体、重音、横条、极限、方程阵列、前置上下标、斜线分式、无杠分式、幻影、边框、自定义括号、公式 box 与 groupChr）已画；其它 OMML 结构仍 NI。官方 Word 16 把省略 pos 的 m:bar 画成未移动基础字下方的下横线（与显式 pos=bot 相同）；显式 pos=top 画上横线。不把缺省画成上横线。官方 Word 16 把 limLow 画成未移动基础字下方居中的脚本级极限，把 limUpp 画成基础字上方居中的脚本级极限。不发明括号。官方 Word 16 把 eqArr 画成基础字号的多行堆叠，各行在最宽行的字框宽度上水平居中。不发明括号或对齐标记排法。官方 Word 16 把 sPre 的脚本级上下标画在未移动基础字左侧，按较宽脚本的字框右对齐并紧贴基础框；竖直位移与后置上下标相同。不发明括号。官方 Word 16 把 noBar 分式画成与有杠分式相同的上下堆叠并水平居中，但没有分数线，也不加横线左右留白；lin 分式把分子、分数斜线 U+2044 与分母排在同一基线上；skw 分式用同一斜线，分子上移、分母下移，并与斜线有少量重叠。不发明自定义括号。官方 Word 16 把缺省幻影画成可见的内部公式并保留字框；show=0 时保留字框但不画内容；zeroWid 把占用宽度视为 0。官方 Word 16 把 borderBox 画成紧贴内容墨迹、线粗与分式横线相同的四边框，隐藏的边不加线也不留那一侧的留白。自定义括号按官方排法画出：官方 Word 16 把省略 begChr/endChr 的括号画成圆括号，把省略 sepChr 的分隔符画成竖线且后面不加空格；显式逗号或分号分隔符后面跟一个空格。官方缺省 m:box 按内部公式画出，不加框。官方 Word 16 把缺省或 pos=bot 的 groupChr 画在与未移动基础字同一字框基线上，并把分组符在基础字框上居中；选用字框宽度不超过基础字的最大 Cambria Math MATH 横向上下标尺寸变体，若所有变体都更宽则保留缺省字形。pos=top 把脚本级基础字画在基础字号上括号下方，竖直位移为 MATH StretchStackBottomShiftDown。不发明比尺寸变体更大的字形拼接，也不发明 8 磅脚本字号。官方 Word 16 把缺省重音画在未移动的基础字上方（省略 chr 时用组合音调 U+0302，显式 m:chr 用该字符）；组合音调原点在整个基础框右沿，间距型音调在基础框上居中。不发明宽基础上的拉伸音调变体。官方显示的矩阵无自带括号，不发明括号。正文与表单元格内常见注音（基础字上方注音，遵循 hps/hpsRaise/hpsBaseText 与 center/left/right/distributeSpace/distributeLetter；rightVertical 把注音放在基础字右侧的字号列宽里，按字形宽度向下推进并相对基础字竖直居中，字母按顺时针 90°／GDI escapement -90 画出）已画；复杂多 run 与注音内嵌对象仍 NI。正文与表单元格内常见批注（引用标记与页边气泡中的作者、批注纯文本）已画；墨迹批注、批注内图/表/域、页眉页脚或文本框内批注、非 CommentReference/CommentText 的标记样式仍 NI。正文与表单元格内常见内容控件（纯文本/富文本/日期/下拉/组合框的已填或占位文本，以及复选框勾选状态；行内控件带浅框）已画；行内图片内容控件按已覆盖的 inline 图画出，不发明控件边框；重复节、组合、公式控件，以及旧式表单域与 ActiveX 仍 NI。块级控件展开其内容段落来画，不另画整块边框。多节文档按 nextPage 与 continuous 分节出图（各节自己的页面尺寸、边距、页眉页脚含首页/奇偶页，以及 pgNumType 页码起始值；官方 ExportAsFixedFormat 对 continuous 另起一页，不发明同一页中途改栏或改边距的排法）已画；evenPage / oddPage / nextColumn 分节按与 nextPage 相同的 typo 打包画出（不插入空白填页，也不在同一页下一栏起排；PAGE 页码在 evenPage 且名义起始为奇数时从下一偶数起，在 oddPage 且名义起始为偶数时从下一奇数起）；节末尾注仍 NI。正文与页眉页脚（含表单元格）内 PAGE、NUMPAGES 与 SECTIONPAGES 按印刷页码、文档总页数与本节页数计算；常见日期或文档属性域使用包内已保存的域结果，不现场计算“今天”。正文 PAGEREF / REF 按书签印刷页码或书签范围内文字计算（h 开关不发明超链接蓝字或下划线；缺书签或其它开关仍 NI）。正文与页眉页脚内 TOC 按包内已保存的短未换行域结果画出（默认 o/h/z/u 开关为 typo 无操作；不现场重算目录；制表符前导符、跨段结果、其它开关、表单元格内 TOC，以及 IF/TOA 等其它复杂域仍 NI）；域上非 Arabic/MERGEFORMAT 的数字格式开关仍 NI。
//! 显式行距（line/lineRule auto/exact/atLeast）与分页控制（pageBreakBefore/keepNext/keepLines/widowControl）已画。首行/悬挂/右缩进已按官方 Export 画出：首行起点为 left+firstLine 或 left-hanging（可进入页左边距，但不得为负），其余行在 left，可排宽度同时减去 right；与浮动图绕排同时出现已画；用在混排/图/表段上还不画。正文段落对齐已按官方 Export 画出 left/start/center/right：每条 typo 行在其可排宽度内独立对齐（居中为多余宽度的一半，右对齐为全部多余宽度；可与已覆盖的左/首行/悬挂/右缩进叠用）。与浮动图绕排同时出现已画。both/distribute 等仍不画。正文 run 斜体（w:i / 匹配的 iCs）已按官方 Export 用斜体字形量宽并绘制，可与加粗叠用；显式 val=0 仍为正体，i 与 iCs 冲突还不画。正文手动换行（w:br，省略 type 或 textWrapping）已按官方 Export 画出：在同一段内强制开始下一条 typo 行，行距与自动换行相同；首 typo 行仍走首行框，换行后的行走其余框，并可与已覆盖的左/右缩进和 left/start/center/right 对齐叠用。与浮动图绕排同时出现还不画。w:cr 已按与省略 type 的 w:br 相同排法画出。w:br type=page 已按官方 Export 另起一页，续行走其余框（首行缩进只作用于段内第一条 typo 行），可与已覆盖的左/首行/悬挂缩进叠用；段末 type=page 后的同节下一段从新页顶按该段自己的首 typo 行起排（不走前一段的其余框）；官方 Export 在段末分页已是本节或文档最后内容时不插入空白页；与居中/右对齐或浮动绕排同时出现还不画。w:br type=column 在单栏节（省略 cols 或 num=1）且同一段内有续行时已按与 type=page 相同排法画出。段末 type=column 后再排同节下一段，已按官方 Export 画出：另起一页，先占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span；保留行用分栏符 run 的字号，该 run 无 rPr 时为缺省 11 磅，不用前一 28 磅 run 的行距），下一段按自己的首 typo 行走该页第二条 typo 行。官方在段末 type=column 已是本节或文档最后内容时仍保留这一页（与段末 type=page 不插入空白页不同）。段首 type=page，以及单栏节中段首 type=column 且同一段内还有后续文字，已按官方 Export 画出：即使在文档开头也强制另起一页（前一页可无 typo、无墨迹），后续文字按新页第一条 typo 行、走首行缩进框，而不是段中续行的其余框。整段只有 type=page 时，先在当前页占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span），同节后续内容走下一页顶；该分页已是本节或文档最后内容时官方不另出一页。单栏节中整段只有 type=column 时，另起一页并先占一行 typo 再排后续（与段末 type=column 相同），且在已是本节或文档最后内容时仍保留这一页。等宽两栏（w:cols num=2，省略 space 或 space=720）已按官方 Export 画出：栏宽为（内容区宽 − 栏距）/ 2，栏距默认 720 twip；无分栏符时短段留在第一栏；type=column 把续行走同一页第二栏顶（续行走其余框），可与已覆盖的左/首行/悬挂缩进叠用。三栏及以上、不等宽、栏线、栏底自动流入下一栏、最后一栏的 type=column、栏内自动换行超出、与居中/右对齐或浮动绕排同时出现，还不画。正文默认制表位（w:tab）已按官方 Export 画出：省略 defaultTabStop 时以内容区左缘起每 420 twip 一档，显式 defaultTabStop 按其值分档；tab 跳到严格大于当前 typo 终点的下一档，可与已覆盖的左/首行/悬挂缩进叠用。与居中/右对齐、右缩进、自动换行超出、浮动绕排、自定义 w:tabs，或与手动换行/分页同时出现，还不画。缩放图已按 extent 绘制。段内 inline 文图混排（图占位，文字按剩余行宽换行）已画。wp:anchor 浮动图（square / topAndBottom；无多边形的 tight/through 按 square；wrapNone 按 behindDoc）已画。positionH relativeFrom=character 已按官方 Export 以锚定点排出：左/偏移落在前文最后一个字符的字框原点（无前文则在行首），中/右把图的中/右缘对齐该点。前文先按正文宽度自排（不含本浮动图绕排），再取最后一行最后一个字符的字框原点，然后把图放到该点；文字再绕图，不迭代原点。无缩进的默认 Latin 已画；仅 left 缩进（无 firstLine/hanging/右缩进）的 character 锚定已按官方把图与正文一起平移；非左对齐、wordWrap=off、firstLine/hanging、右缩进、非缺省字号、以及 positionV relativeFrom=line 落到第二行及以后，还不画。positionV relativeFrom=line 已按官方 typo 行高在前文能落入首行时画出顶/中/底（square 等绕排不把图送到段首之上，wrapNone 允许）；锚定落到第二行及以后还不画。带绕排多边形的 tight/through 已按官方 21600 坐标系画出：多边形缩放到图框，按 typo 行带取轮廓后再与图框并集并加上 dist（多边形不能把排斥区收到图框以内；21600 满框矩形与 square 相同）。已测凸包与 L 形上 tight 与 through 画法相同，不发明二者差异。坐标超出 0..21600 仍不画。positionV 相对段落的居中/底对齐已按官方 Export 与顶对齐同位置画出，不发明按段高下移。水平/垂直合并（gridSpan/vMerge/hMerge）与表样式中可落地的常见部分（wholeTable 与 first/last 行或列、行列 banding 对单色填充、single 边框与文字加粗/字号/颜色的影响）已画；hMerge（restart/continue，省略 val 视为 continue）已按官方 Export 画出：继续格不单独占列（若某列全是 continue 则去掉该列宽），锚格填色与文字铺满合并框，继续格的填色与文字不画。显式格级 tcBorders 的 single/nil 正交四边（sz 2/4/8）已按官方画出：未点名的边继承表边，共享边在任一侧为开时画，格上 nil 只关掉自己那一侧，不能单独打掉邻居或表内框仍开的线。带 themeColor 的表样式、非 single 边框、表样式条件单元格边框仍不画。表内 layoutInCell 的 square 浮动图（相对 margin 左上对齐，按单元格内已覆盖的 inline 图位置画出，行高计入图高与原空段行框，不发明页边距定位或格子里文字绕排）已画；其它表内浮动图仍 NI。
//! 文字走已有 `Face`：Windows 上按系统字体名打开 GDI+ `AntiAliasGridFit`；非 Windows 先找系统字体，找不到再回退江城黑体子集。
//! 字形灰度按 C25 第 0 段暂缓，不把灰阶差算成整页通过，也不借用幻灯片文字的布局近似许可。
use std::collections::HashMap;
use std::io::Cursor;

use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::render_dpi::RenderDpi;
use crate::xlsx::Face;
use crate::xml::{self, Element, Node};

use super::export::ExportedMedia;
use super::numbering;
use super::styles;

/// Calibri 单倍行距倍数：本机 calibri.ttf 的 hhea / OS/2 typo / win 行框之和均为 **2500**，
/// unitsPerEm = **2048**（字体指标，非样本拟合）。
/// 半磅字号 sz 下行高 twip = sz * 20/2 * 2500 / 2048 = sz * 25000 / 2048。
/// LINE_NUM = 默认 11 磅（sz=22）空段分页分子：22 * 25000。
const LINE_NUM: u64 = 550_000;
const LINE_DEN: u64 = 2048;
const MAX_PX: u64 = 4096;
const DEFAULT_SZ: u32 = 22;
const COMMENT_MARK_TWIP: i64 = 90;
const COMMENT_GAP_TWIP: i64 = 80;
const COMMENT_PAD_TWIP: i64 = 40;
const COMMENT_AUTHOR_SZ: u32 = 18;
const COMMENT_TEXT_SZ: u32 = 16;
const CONTROL_PAD_TWIP: i64 = 30;
const CONTROL_BORDER_TWIP: i64 = 15;
const CONTROL_MIN_W_TWIP: i64 = 240;
const WRAP_POLYGON_SPACE: i64 = 21600;

#[derive(Clone, Debug)]
struct RunFonts {
    ascii: String,
    east_asia: String,
    /// rFonts/@cs; empty means official default Times New Roman when cs is on.
    cs: String,
    /// w:cs on. Official uses the cs font slot and szCs (10 pt when szCs is missing).
    cs_on: bool,
}

impl Default for RunFonts {
    fn default() -> Self {
        Self {
            ascii: "Calibri".into(),
            east_asia: "宋体".into(),
            cs: String::new(),
            cs_on: false,
        }
    }
}

fn is_east_asia_char(ch: char) -> bool {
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
struct AutoSpace {
    de: bool,
    dn: bool,
}

impl Default for AutoSpace {
    fn default() -> Self {
        Self { de: true, dn: true }
    }
}

fn is_autospace_latin_letter(ch: char) -> bool {
    // Official typo was measured on ASCII A–Z / a–z only.
    ch.is_ascii_alphabetic()
}

fn is_autospace_digit(ch: char) -> bool {
    ch.is_ascii_digit()
}

fn autospace_gap_between(a: char, b: char, policy: AutoSpace) -> bool {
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
fn autospace_gap_twip(sz: u32) -> i64 {
    i64::from(sz) * 10 / 4
}

fn autospace_gap_px(sz: u32, dpi: RenderDpi) -> f64 {
    dpi.get() * autospace_gap_twip(sz) as f64 / 1440.0
}

fn autospace_extra_px(text: &str, sz: u32, dpi: RenderDpi, policy: AutoSpace) -> f64 {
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

fn reject_theme_font(name: &str) -> Result<(), Error> {
    if name.is_empty() || name.starts_with('+') {
        return Err(unsupported());
    }
    Ok(())
}

/// Official w:cs with no szCs uses 10 pt (sz=20), not the Latin w:sz default.
const DEFAULT_CS_SZ: u32 = 20;
const DEFAULT_CS_FONT: &str = "Times New Roman";

fn is_unmeasured_cs_char(ch: char) -> bool {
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

fn reject_unmeasured_cs_text(fonts: &RunFonts, text: &str) -> Result<(), Error> {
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

struct Layout {
    dpi: RenderDpi,
    /// 下标 0 = page:1。
    pages: Vec<Page>,
    /// 与 `pages` 对齐：每页独立页眉（文字/图/表）。按 titlePg / evenAndOddHeaders 选 first / even / default 部件；缺部件则空白，不回退到 default。
    headers: Vec<Page>,
    /// 与 `pages` 对齐：每页独立页脚（文字/图/表）。选择与缺省回退同页眉。
    footers: Vec<Page>,
    /// 与 `pages` 对齐：每页像素宽高（各节 `w:pgSz` 按请求 DPI 换算）。
    page_sizes: Vec<(u32, u32)>,
}

#[derive(Clone, Default)]
struct Page {
    texts: Vec<TextLine>,
    rotated_texts: Vec<RotatedTextLine>,
    images: Vec<ImageBlit>,
    tables: Vec<TableBlit>,
    rules: Vec<RuleBlit>,
    maths: Vec<super::math_paint::MathBlit>,
    note_refs: Vec<(super::para::NoteKind, String)>,
    fills: Vec<RuleBlit>,
    comment_anchors: Vec<(String, i64)>,
}

#[derive(Clone, Copy, Debug)]
struct RuleBlit {
    left_twip: i64,
    top_twip: i64,
    width_twip: i64,
    thickness_twip: i64,
    color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VMerge {
    Restart,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AlignPara {
    Left,
    Center,
    Right,
    Both,
    Distribute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BorderEdge {
    on: bool,
    color: [u8; 3],
}

impl BorderEdge {
    fn off() -> Self {
        Self {
            on: false,
            color: [0, 0, 0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BorderSet {
    top: BorderEdge,
    left: BorderEdge,
    bottom: BorderEdge,
    right: BorderEdge,
    inside_h: BorderEdge,
    inside_v: BorderEdge,
}

impl BorderSet {
    fn all_off() -> Self {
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

/// 格级 tcBorders 的正交四边。None 表示未点名，继承表级对应边。
#[derive(Clone, Copy, Debug, Default)]
struct CellBorderSides {
    top: Option<BorderEdge>,
    left: Option<BorderEdge>,
    bottom: Option<BorderEdge>,
    right: Option<BorderEdge>,
}

/// 合并区 [r0, r1) × [c0, c1)，origin 为左上 restart / 未合并格。
#[derive(Clone, Copy, Debug)]
struct MergeRect {
    r0: usize,
    c0: usize,
    r1: usize,
    c1: usize,
}

#[derive(Clone)]
struct TableBlit {
    left_twip: i64,
    top_twip: i64,
    col_widths: Vec<i64>,
    row_heights: Vec<i64>,
    /// (r0, c0, r1, c1, rgb)，右开区间。
    fills: Vec<(usize, usize, usize, usize, [u8; 3])>,
    borders: BorderSet,
    merges: Vec<MergeRect>,
    /// 仅合并锚格 / 未合并格有值；未点名的边为 None，继承表边。
    cell_borders: Vec<Vec<Option<CellBorderSides>>>,
}

#[derive(Clone)]
struct ImageBlit {
    left_twip: i64,
    top_twip: i64,
    width_px: u32,
    height_px: u32,
    /// RGBA，长度 width*height*4。不透明像素 alpha=255 时仍按原色 1:1 拷贝。
    rgba: Vec<u8>,
    /// true：画在正文文字之上（wp:anchor/@behindDoc=0）。
    front: bool,
    /// true：页眉/页脚 DrawingML 水印，先于正文表与正文文字绘制。
    watermark: bool,
}

#[derive(Clone)]
struct TextLine {
    text: String,
    sz: u32,
    left_twip: i64,
    top_twip: i64,
    body_w_twip: i64,
    fonts: RunFonts,
    color: [u8; 3],
    bold: bool,
    italic: bool,
    super_script: bool,
    char_spacing_twip: i64,
    /// Official `w:w/@w:val` percent; 100 is unscaled typo advance.
    w_scale_pct: u32,
    underline: UnderlineKind,
    strike: StrikeKind,
    /// Official w:outline: 0.14 pt unfilled glyph stroke in the run color.
    outline: bool,
    /// Official jc=both (non-last typo lines) expands inter-word spaces.
    /// jc=distribute expands every inter-character typo gap, including the last line.
    justify: JustifyPaint,
    justify_gap_twip: i64,
    justify_rem: i64,
    auto_space: AutoSpace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum JustifyPaint {
    #[default]
    None,
    Spaces,
    Chars,
}

#[derive(Clone)]
struct RotatedTextLine {
    text: String,
    sz: u32,
    origin_left_twip: i64,
    origin_top_twip: i64,
    body_w_twip: i64,
    fonts: RunFonts,
    color: [u8; 3],
    bold: bool,
    italic: bool,
    escapement_deg: f64,
}

fn layout_of(
    pkg: &Package,
    doc_part: &str,
    root: &Element,
    dpi: RenderDpi,
) -> Result<Layout, Error> {
    let mut body = None;
    for child in root.element_children() {
        match child.local_name() {
            "body" => {
                if body.is_some() {
                    return Err(unsupported());
                }
                body = Some(child);
            }
            "background" => accept_background_auto(child)?,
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
    let assembled = assembled.ok_or_else(unsupported)?;
    Ok(assembled)
}

struct SectGeom {
    page_w: i64,
    page_h: i64,
    top: i64,
    left: i64,
    body_w: i64,
    body_h: i64,
    n_cols: i64,
    col_space: i64,
    width_px: u32,
    height_px: u32,
    page_start: i64,
    page_borders: Option<PageBorders>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PageBorderSide {
    color: [u8; 3],
    space_twip: i64,
    sz_twip: i64,
}

#[derive(Clone, Copy)]
struct PageBorders {
    top: Option<PageBorderSide>,
    left: Option<PageBorderSide>,
    bottom: Option<PageBorderSide>,
    right: Option<PageBorderSide>,
}

/// Official inner left/right inset besides `space` when a left or right
/// single pBdr is present. Independent of sz and font size (measured on
/// 11/14 pt, space=0/1/8, sz=4/12, left indent, firstLine, center, and
/// a later paragraph).
const PBDR_LR_INSET_TWIP: i64 = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParaBorders {
    top: Option<PageBorderSide>,
    left: Option<PageBorderSide>,
    bottom: Option<PageBorderSide>,
    right: Option<PageBorderSide>,
    /// Official between on consecutive matching short left Latin paras.
    /// None means omitted, unmatched, or val=nil (a no-op).
    between: Option<PageBorderSide>,
}

impl ParaBorders {
    fn top_pad(self) -> i64 {
        self.top
            .map(|s| s.space_twip.saturating_add(s.sz_twip))
            .unwrap_or(0)
    }

    fn bottom_pad(self) -> i64 {
        self.bottom
            .map(|s| s.space_twip.saturating_add(s.sz_twip))
            .unwrap_or(0)
    }
}

/// Official `w:framePr` wrap on a rectangular frame (around/auto/tight/through
/// are identical on the measured rectangle; notBeside is top-and-bottom;
/// none is out of flow with no wrap box).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameWrap {
    Around,
    NotBeside,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameHAnchor {
    Margin,
    Page,
    /// Official typo at the body origin (dropCap+around, and a measured
    /// rectangular wrap) is typo-identical to margin with the same x.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameVAnchor {
    Margin,
    Page,
    /// Official typo at the body origin is typo-identical to margin with the same y.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameXAlign {
    Offset,
    /// Official typo: typo_left = margin + (body_w - frame_w) / 2, hAnchor=margin.
    /// hAnchor=page uses typo_left = (page_w - frame_w) / 2; text at body origin
    /// is typo-identical to margin.
    Center,
    /// Official typo: typo_left = margin + body_w - frame_w, hAnchor=margin.
    /// hAnchor=page uses typo_left = page_w - frame_w.
    Right,
    /// Official typo on the first (odd) default LTR page is typo-identical to left.
    Inside,
    /// Official typo on the first (odd) default LTR page is typo-identical to right.
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameYAlign {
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
    /// Official typo on the first default page is typo-identical to bottom.
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParaFrame {
    wrap: FrameWrap,
    w_twip: i64,
    h_twip: i64,
    h_space: i64,
    v_space: i64,
    x_twip: i64,
    y_twip: i64,
    x_align: FrameXAlign,
    y_align: FrameYAlign,
    h_anchor: FrameHAnchor,
    v_anchor: FrameVAnchor,
    /// Official dropCap+around with no explicit w/h uses the typo width
    /// of the drop letter and one typo line of height. Not a lines*em box.
    typo_extent: bool,
}

struct PendingFramePaint {
    page: usize,
    typo_left: i64,
    typo_top: i64,
    frame_w: i64,
    /// Official dropCap typo-extent: paint content_w may include typo-rounding slack.
    typo_extent: bool,
    line: PendingText,
}

#[derive(Clone, Default)]
struct StyleRunDefaults {
    sz: Option<u32>,
    bold: Option<bool>,
    italic: Option<bool>,
    color: Option<[u8; 3]>,
    fonts: Option<RunFonts>,
    shd_fill: Option<[u8; 3]>,
}

fn parse_sect_geom(
    sect: &Element,
    dpi: RenderDpi,
    running_page_no: i64,
) -> Result<SectGeom, Error> {
    if !sect_is_plain(sect, true) {
        return Err(unsupported());
    }
    let page_w = page_twip(sect, "w")?;
    let page_h = page_twip(sect, "h")?;
    let top = margin(sect, "top")?;
    let bottom = margin(sect, "bottom")?;
    let left = margin(sect, "left")?;
    let right = margin(sect, "right")?;
    let body_h = page_h - top - bottom;
    let body_w = page_w - left - right;
    if body_h <= 0 || body_w <= 0 {
        return Err(unsupported());
    }
    if let Some(mar) = sect.child_by_local("pgMar") {
        if let Some(gutter) = mar.attr_local("gutter") {
            if parse_twip(gutter)? != 0 {
                return Err(unsupported());
            }
        }
    }
    let width_px = twip_px(page_w, dpi)?;
    let height_px = twip_px(page_h, dpi)?;
    let page_start = adjust_page_start_for_break(
        sect_page_start_or(sect, running_page_no)?,
        sect_break_type(sect)?,
    )?;
    let (n_cols, col_space) = parse_sect_cols(sect)?;
    let _ = col_width_twip(body_w, n_cols, col_space)?;
    let page_borders = match sect.child_by_local("pgBorders") {
        Some(el) => parse_pg_borders(el)?,
        None => None,
    };
    Ok(SectGeom {
        page_w,
        page_h,
        top,
        left,
        body_w,
        body_h,
        n_cols,
        col_space,
        width_px,
        height_px,
        page_start,
        page_borders,
    })
}

const DEFAULT_TWO_COL_SPACE_TWIP: i64 = 720;

fn parse_sect_cols(sect: &Element) -> Result<(i64, i64), Error> {
    let Some(el) = sect.child_by_local("cols") else {
        return Ok((1, 0));
    };
    parse_sect_cols_child(el)
}

fn parse_sect_cols_child(el: &Element) -> Result<(i64, i64), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    if el
        .attrs
        .iter()
        .any(|(name, _)| local_of(name) != "num" && local_of(name) != "space")
    {
        return Err(unsupported());
    }
    let n = match el.attr_local("num").unwrap_or("1") {
        "1" => 1,
        "2" => 2,
        _ => return Err(unsupported()),
    };
    let space = match el.attr_local("space") {
        None if n == 1 => 0,
        None => DEFAULT_TWO_COL_SPACE_TWIP,
        Some(raw) if n == 2 => {
            let s = parse_twip(raw)?;
            if s != DEFAULT_TWO_COL_SPACE_TWIP {
                return Err(unsupported());
            }
            s
        }
        _ => return Err(unsupported()),
    };
    Ok((n, space))
}

fn col_width_twip(body_w: i64, n_cols: i64, col_space: i64) -> Result<i64, Error> {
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

fn sect_break_type(sect: &Element) -> Result<&str, Error> {
    Ok(sect
        .child_by_local("type")
        .and_then(|el| el.attr_local("val"))
        .unwrap_or("nextPage"))
}

/// Official ExportAsFixedFormat starts evenPage, oddPage, and nextColumn
/// on a new page, typo-identical to nextPage. It does not emit a blank
/// filler page. nextColumn does not start mid-page in the next column.
fn sect_break_starts_next_page(sect: &Element) -> Result<bool, Error> {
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
fn adjust_page_start_for_break(start: i64, typ: &str) -> Result<i64, Error> {
    match typ {
        "evenPage" if start % 2 != 0 => Ok(start.saturating_add(1)),
        "oddPage" if start % 2 == 0 => Ok(start.saturating_add(1)),
        "nextPage" | "continuous" | "evenPage" | "oddPage" | "nextColumn" => Ok(start),
        _ => Err(unsupported()),
    }
}

fn layout_document_sections(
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
    let comments = super::comment_paint::load_comments(pkg, doc_part)?;
    let stories: Vec<&[StoryItem]> = sections.iter().map(|(s, _)| s.as_slice()).collect();
    for (index, (story, sect)) in sections.iter().enumerate() {
        if index > 0 {
            let prev = sections[index - 1].1;
            if !sect_break_starts_next_page(prev)? {
                return Err(unsupported());
            }
        }
        let geom = parse_sect_geom(sect, dpi, running_page_no)?;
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
            dpi,
            geom.page_start,
            num_pages,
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
        )?;
        if sect_headers.len() != sect_pages.len() || sect_footers.len() != sect_pages.len() {
            return Err(unsupported());
        }
        if let Some(borders) = geom.page_borders {
            for page in &mut sect_pages {
                push_page_border_rules(page, geom.page_w, geom.page_h, borders);
            }
        }
        running_page_no = geom
            .page_start
            .saturating_add(i64::try_from(sect_pages.len()).map_err(|_| unsupported())?);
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
    })
}

fn header_distance_twip(sect: &Element) -> Result<i64, Error> {
    hf_distance_twip(sect, "header")
}

/// `w:pgMar/@w:footer`：页底到页脚内容底（ECMA 17.6.11）。缺省 708，不是正文 bottom 的 1440。
fn footer_distance_twip(sect: &Element) -> Result<i64, Error> {
    hf_distance_twip(sect, "footer")
}

fn hf_distance_twip(sect: &Element, local: &str) -> Result<i64, Error> {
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
fn sect_title_page(sect: &Element) -> bool {
    super::hf::on_off_opt(sect, "titlePg").unwrap_or(false)
}

fn sect_page_start_or(sect: &Element, fallback: i64) -> Result<i64, Error> {
    let Some(el) = sect.child_by_local("pgNumType") else {
        return Ok(fallback);
    };
    let mut start: Option<i64> = None;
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
                if !value.is_empty() && !value.eq_ignore_ascii_case("decimal") {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    Ok(start.unwrap_or(fallback))
}

fn hf_type_for_page(
    title_pg: bool,
    even_and_odd: bool,
    page_index: usize,
    page_start: i64,
) -> super::hf::HfType {
    if title_pg && page_index == 0 {
        return super::hf::HfType::First;
    }
    let page_no = page_start.saturating_add(page_index as i64);
    if even_and_odd && page_no % 2 == 0 {
        super::hf::HfType::Even
    } else {
        super::hf::HfType::Default
    }
}

fn layout_headers_for_pages(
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
) -> Result<Vec<Page>, Error> {
    layout_hf_for_pages(
        pkg,
        doc_part,
        sect,
        super::hf::HfKind::Header,
        margin_left,
        body_w,
        page_h,
        dpi,
        defaults,
        page_count,
        page_start,
        num_pages,
        layout_header_part,
    )
}

fn layout_footers_for_pages(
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
) -> Result<Vec<Page>, Error> {
    layout_hf_for_pages(
        pkg,
        doc_part,
        sect,
        super::hf::HfKind::Footer,
        margin_left,
        body_w,
        page_h,
        dpi,
        defaults,
        page_count,
        page_start,
        num_pages,
        layout_footer_part,
    )
}

fn layout_hf_for_pages(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    kind: super::hf::HfKind,
    margin_left: i64,
    body_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    defaults: &RunFonts,
    page_count: usize,
    page_start: i64,
    num_pages: i64,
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
    let even_and_odd = super::hf::even_and_odd_headers(pkg, doc_part)?;
    let rels = crate::opc::Relationships::from_package(pkg, doc_part)?;
    let local = match kind {
        super::hf::HfKind::Header => "headerReference",
        super::hf::HfKind::Footer => "footerReference",
    };
    let map = super::hf::explicit_refs(sect, local, kind, doc_part, &rels)?;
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

fn layout_header_part(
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
        dpi,
        field_ctx.page_no,
        field_ctx.num_pages,
        field_ctx.section_pages,
        &[],
        &NotePlan::default(),
        &field_ctx.bookmark_texts,
        &mut field_ctx.bookmark_pages.clone(),
        field_ctx.bookmarks_ready,
    )?;
    if pages.len() != 1 {
        return Err(unsupported());
    }
    pages.into_iter().next().ok_or_else(unsupported)
}

fn layout_footer_part(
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
        dpi,
        field_ctx.page_no,
        field_ctx.num_pages,
        field_ctx.section_pages,
        &[],
        &NotePlan::default(),
        &field_ctx.bookmark_texts,
        &mut field_ctx.bookmark_pages.clone(),
        field_ctx.bookmarks_ready,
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

fn page_is_empty(page: &Page) -> bool {
    page.texts.is_empty()
        && page.images.is_empty()
        && page.tables.is_empty()
        && page.maths.is_empty()
        && page.fills.is_empty()
}

fn page_content_bottom(page: &Page, dpi: RenderDpi) -> Result<i64, Error> {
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
    Ok(bottom)
}

fn shift_page(page: &mut Page, shift: i64) -> Result<(), Error> {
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
    Ok(())
}

fn hf_story(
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

fn ensure_space(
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
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
    if *y + need > page_bottom {
        return Err(unsupported());
    }
    Ok(())
}

fn start_new_page(pages: &mut Vec<Page>, y: &mut i64, at_page_top: &mut bool, margin_top: i64) {
    if *at_page_top {
        return;
    }
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
}

/// Official leading type=page/column with following text, and a
/// pending type=column at the top of an empty page, still emit the
/// new page (the current page may be blank of typo and ink).
fn force_new_page(pages: &mut Vec<Page>, y: &mut i64, at_page_top: &mut bool, margin_top: i64) {
    pages.push(Page::default());
    *y = margin_top;
    *at_page_top = true;
}

fn force_new_page_in_story(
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

fn start_new_page_in_story(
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

fn ensure_space_in_story(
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

fn para_page_break_before(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.page_break_before,
        StoryPara::Text(line) => line.page_break_before,
        StoryPara::Image(img) => img.page_break_before,
        StoryPara::Mixed(m) => m.page_break_before,
        StoryPara::Table(_) => false,
    }
}

fn para_keep_next(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.keep_next,
        StoryPara::Text(line) => line.keep_next,
        StoryPara::Image(img) => img.keep_next,
        StoryPara::Mixed(m) => m.keep_next,
        StoryPara::Table(_) => false,
    }
}

fn para_first_need(para: &StoryPara, body_w: i64, dpi: RenderDpi) -> Result<i64, Error> {
    match para {
        StoryPara::Empty(flow) => Ok(flow
            .before
            .max(0)
            .saturating_add(line_advance_spaced(DEFAULT_SZ, flow.line)?)),
        StoryPara::Text(line) => {
            if line.frame.is_some() {
                // Official framed paragraphs are out of typo flow.
                return Ok(0);
            }
            let _ = indent_boxes_of(line, 0, body_w)?;
            let top_pad = line.pbdr.map(ParaBorders::top_pad).unwrap_or(0);
            Ok(line
                .before_twip
                .max(0)
                .saturating_add(top_pad)
                .saturating_add(text_line_advance_twip(line)?))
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

fn para_block_height(para: &StoryPara, body_w: i64, dpi: RenderDpi) -> Result<i64, Error> {
    match para {
        StoryPara::Empty(flow) => Ok(flow
            .before
            .max(0)
            .saturating_add(line_advance_spaced(DEFAULT_SZ, flow.line)?)
            .saturating_add(flow.after.max(0))),
        StoryPara::Text(line) => {
            if line.frame.is_some() {
                return Ok(0);
            }
            let (_, _, first_w, rest_w) = indent_boxes_of(line, 0, body_w)?;
            let section = first_section_text(&line.text);
            let rows = if section.contains('\t') {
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
            Ok(line
                .before_twip
                .max(0)
                .saturating_add(top_pad)
                .saturating_add(text_line_advance_twip(line)?.saturating_mul(n))
                .saturating_add(bottom_pad)
                .saturating_add(line.after_twip.max(0)))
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

fn lines_fitting_now(y: i64, first_lead: i64, adv: i64, n: usize, page_bottom: i64) -> usize {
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
/// 空段占一行当前行距。分页：`pageBreakBefore` / `keepNext` / `keepLines` / 缺省开启的 `widowControl`。
fn layout_body_pages(
    story: &[StoryItem],
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    n_cols: i64,
    col_space: i64,
    page_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    page_start: i64,
    num_pages: i64,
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
                    .any(|(k, _)| *k == super::para::NoteKind::Endnote)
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
            dpi,
            page_start,
            num_pages,
            1,
            &[],
            plan,
            bookmark_texts,
            bookmark_pages,
            bookmarks_ready,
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
            dpi,
            page_start,
            num_pages,
            section_pages,
            &reserves,
            plan,
            bookmark_texts,
            bookmark_pages,
            bookmarks_ready,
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

fn layout_story(
    story: &[StoryItem],
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    n_cols: i64,
    col_space: i64,
    page_w: i64,
    page_h: i64,
    dpi: RenderDpi,
    page_start: i64,
    num_pages: i64,
    section_pages: i64,
    fn_reserves: &[i64],
    plan: &NotePlan,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmark_pages: &mut std::collections::HashMap<String, i64>,
    bookmarks_ready: bool,
) -> Result<Vec<Page>, Error> {
    // 页底仍按 11 磅单倍行整数条数量化，避免 52 空段分页测试漂移。
    let adv11 = line_advance_twip(DEFAULT_SZ)?;
    let lines_fit = (body_h as u64).saturating_mul(LINE_DEN) / LINE_NUM;
    let usable = (lines_fit as i64).saturating_mul(adv11).min(body_h);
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

    for (idx, item) in story.iter().enumerate() {
        if pending_page_break {
            start_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
            pending_page_break = false;
        }
        if pending_column_break {
            // Official: trailing or only type=column starts a new
            // page even at the top of an empty page, then reserves
            // one typo line (no visible glyph) before later content.
            force_new_page_in_story(&mut pages, &mut y, &mut at_page_top, margin_top, n_cols)?;
            y = y.saturating_add(pending_column_empty_adv);
            at_page_top = false;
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
            bind(&pages, &mut resolved_store, &item.para, bookmark_pages)?;
        }
        let para = resolved_store.as_ref().unwrap_or(&item.para);
        if para_keep_next(para) {
            if let Some(next) = story.get(idx + 1) {
                bind(&pages, &mut next_store, &next.para, bookmark_pages)?;
                let next_para = next_store.as_ref().unwrap_or(&next.para);
                if !para_page_break_before(next_para) {
                    let this_h = para_block_height(&resolve_notes_para(para, plan)?, paint_w, dpi)?;
                    let next_first =
                        para_first_need(&resolve_notes_para(next_para, plan)?, paint_w, dpi)?;
                    let group = this_h.saturating_add(next_first);
                    if y.saturating_add(group) > body_limit(&pages)
                        && !at_page_top
                        && margin_top.saturating_add(group) <= body_limit(&pages)
                    {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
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
                bookmark_pages,
                bookmark_texts,
                bookmarks_ready,
            )?;
            for name in &item.bookmark_names {
                bookmark_pages.insert(name.clone(), ctx.page_no);
            }
        }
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
                let adv = line_advance_spaced(DEFAULT_SZ, flow.line)?;
                let before_use = flow.before.max(0);
                if flow.keep_lines {
                    let total = before_use.saturating_add(adv);
                    if y.saturating_add(total) > body_limit(&pages)
                        && !at_page_top
                        && margin_top.saturating_add(total) <= body_limit(&pages)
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
                ensure_space_in_story(
                    &mut pages,
                    &mut y,
                    &mut at_page_top,
                    margin_top,
                    fn_limit,
                    before_use.saturating_add(adv),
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
                y = y.saturating_add(adv);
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
                    borders: laid.borders,
                    merges: laid.merges.clone(),
                    cell_borders: laid.cell_borders.clone(),
                });
                place_table_cells(&laid, left_twip, y, &row_heights, dpi, page)?;
                y = y.saturating_add(table_h);
                at_page_top = false;
            }
            StoryPara::Mixed(mixed) => {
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
                let first_lead = mixed.before_twip.max(0);
                let after_twip = mixed.after_twip.max(0);
                let keep_lines = mixed.keep_lines;
                let widow_control = mixed.widow_control;
                let mut lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                if lines.is_empty() {
                    return Err(unsupported());
                }
                let total =
                    first_lead.saturating_add(lines.iter().map(|l| l.height_twip).sum::<i64>());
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
                    if margin_top.saturating_add(total) <= body_limit(&pages) {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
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
                        && margin_top.saturating_add(total) <= body_limit(&pages)
                    {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                        moved = true;
                    } else if fit == n - 1 {
                        let take_here = n - 2;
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
                            place_mixed_line(
                                pages.last_mut().ok_or_else(unsupported)?,
                                &line,
                                y,
                                dpi,
                            )?;
                            y = y.saturating_add(line.height_twip);
                            at_page_top = false;
                        }
                        y = y.saturating_add(after_twip);
                        continue;
                    }
                }
                // 整段因首行放不下而换页时，先换页再按落地页重算 PAGE / NUMPAGES。
                if !moved && !at_page_top {
                    let need = first_lead.saturating_add(lines[0].height_twip);
                    if y.saturating_add(need) > body_limit(&pages)
                        && margin_top.saturating_add(need) <= body_limit(&pages)
                    {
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
                    place_mixed_line(pages.last_mut().ok_or_else(unsupported)?, &line, y, dpi)?;
                    y = y.saturating_add(line.height_twip);
                    at_page_top = false;
                }
                y = y.saturating_add(after_twip);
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
                if n_cols > 1
                    && (n > 1 || line.vert_align != VertAlign::Baseline || line.pbdr.is_some())
                {
                    // Wrap overflow inside a column, or vertAlign plus columns, was not official-exported.
                    return Err(unsupported());
                }
                if n_cols > 1 && line.pbdr.is_some() {
                    return Err(unsupported());
                }
                let adv = text_line_advance_twip(line)?;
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
                let first_lead =
                    first_lead_for_two_body_text(line, story, idx, at_page_top, top_pad);
                let n_i64 = i64::try_from(n).map_err(|_| unsupported())?;
                let total = first_lead
                    .saturating_add(adv.saturating_mul(n_i64))
                    .saturating_add(bottom_pad);
                let fit = lines_fitting_now(y, first_lead, adv, n, body_limit(&pages));
                if line.keep_lines && fit < n && !at_page_top {
                    if margin_top.saturating_add(total) <= body_limit(&pages) {
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                    }
                } else if line.widow_control && n >= 2 && fit < n {
                    if line.pbdr.is_some() {
                        // Mid-paragraph page splits of a pBdr box were not official-exported.
                        return Err(unsupported());
                    }
                    if fit == 1
                        && !at_page_top
                        && margin_top.saturating_add(total) <= body_limit(&pages)
                    {
                        // 孤行：第一行不能单独留在页底。
                        start_new_page_in_story(
                            &mut pages,
                            &mut y,
                            &mut at_page_top,
                            margin_top,
                            n_cols,
                        )?;
                    } else if fit == n - 1 {
                        // 寡行：最后一行不能单独落到下页；先放下 n-2 行再分页。
                        let take_here = n - 2;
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
                            let lead = if i == 0 { first_lead } else { 0 };
                            let fn_limit = body_limit(&pages);
                            ensure_space_in_story(
                                &mut pages,
                                &mut y,
                                &mut at_page_top,
                                margin_top,
                                fn_limit,
                                lead.saturating_add(adv),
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
                            )?;
                            y = y.saturating_add(adv);
                            at_page_top = false;
                        }
                        y = y.saturating_add(trailing_two_body_text_spacing(line, story, idx));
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
                    let lead = if i == 0 { first_lead } else { 0 };
                    let fn_limit = body_limit(&pages);
                    ensure_space_in_story(
                        &mut pages,
                        &mut y,
                        &mut at_page_top,
                        margin_top,
                        fn_limit,
                        lead.saturating_add(adv),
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
                    )?;
                    y = y.saturating_add(adv);
                    at_page_top = false;
                }
                if let Some(borders) = line.pbdr {
                    let typo_box_bottom = y;
                    let typo_box_top = typo_box_bottom.saturating_sub(adv.saturating_mul(n_i64));
                    let border_y0 = typo_box_top.saturating_sub(top_pad);
                    let v_extend = if merge_next {
                        official_between_rule(line, story, idx, n)?
                            .map(|side| {
                                side.space_twip
                                    .saturating_add(side.sz_twip)
                                    .saturating_add(side.space_twip)
                            })
                            .unwrap_or(0)
                    } else {
                        0
                    };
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
    Ok(pages)
}

fn parse_para_frame(el: &Element) -> Result<Option<ParaFrame>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut wrap = None;
    let mut w_twip = None;
    let mut h_twip = None;
    let mut h_space = None;
    let mut v_space = None;
    let mut x_twip = None;
    let mut y_twip = None;
    let mut h_anchor = None;
    let mut v_anchor = None;
    let mut x_align = None;
    let mut y_align = None;
    let mut anchor_lock = None;
    let mut h_rule = None;
    let mut drop_cap = None;
    let mut lines = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "dropCap" => {
                if drop_cap.is_some() {
                    return Err(unsupported());
                }
                drop_cap = Some(match value.as_str() {
                    "none" | "drop" | "margin" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "lines" => {
                if lines.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                lines = Some(n);
            }
            "wrap" => {
                if wrap.is_some() {
                    return Err(unsupported());
                }
                wrap = Some(match value.as_str() {
                    "around" | "auto" | "tight" | "through" => FrameWrap::Around,
                    "notBeside" => FrameWrap::NotBeside,
                    "none" => FrameWrap::None,
                    _ => return Err(unsupported()),
                });
            }
            "w" => {
                if w_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                w_twip = Some(n);
            }
            "h" => {
                if h_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                h_twip = Some(n);
            }
            "hSpace" => {
                if h_space.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                h_space = Some(n);
            }
            "vSpace" => {
                if v_space.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                if n < 0 {
                    return Err(unsupported());
                }
                v_space = Some(n);
            }
            "x" => {
                if x_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                x_twip = Some(n);
            }
            "y" => {
                if y_twip.is_some() {
                    return Err(unsupported());
                }
                let n: i64 = value.parse().map_err(|_| unsupported())?;
                y_twip = Some(n);
            }
            "hAnchor" => {
                if h_anchor.is_some() {
                    return Err(unsupported());
                }
                h_anchor = Some(match value.as_str() {
                    "margin" => FrameHAnchor::Margin,
                    "page" => FrameHAnchor::Page,
                    "text" => FrameHAnchor::Text,
                    _ => return Err(unsupported()),
                });
            }
            "vAnchor" => {
                if v_anchor.is_some() {
                    return Err(unsupported());
                }
                v_anchor = Some(match value.as_str() {
                    "margin" => FrameVAnchor::Margin,
                    "page" => FrameVAnchor::Page,
                    "text" => FrameVAnchor::Text,
                    _ => return Err(unsupported()),
                });
            }
            "xAlign" => {
                if x_align.is_some() {
                    return Err(unsupported());
                }
                x_align = Some(match value.as_str() {
                    "left" | "center" | "right" | "inside" | "outside" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "yAlign" => {
                if y_align.is_some() {
                    return Err(unsupported());
                }
                y_align = Some(match value.as_str() {
                    "top" | "center" | "bottom" | "inline" | "inside" | "outside" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            "anchorLock" => {
                if anchor_lock.is_some() {
                    return Err(unsupported());
                }
                // Official typo of true on the measured rectangle is a no-op.
                match value.as_str() {
                    "true" | "false" | "1" | "0" | "on" | "off" => {
                        anchor_lock = Some(value.as_str())
                    }
                    _ => return Err(unsupported()),
                }
            }
            "hRule" => {
                if h_rule.is_some() {
                    return Err(unsupported());
                }
                h_rule = Some(match value.as_str() {
                    "exact" | "auto" | "atLeast" => value.as_str(),
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    // Official typo does not use lines for letter size or wrap height.
    let _ = lines;
    let has_geom = wrap.is_some()
        || w_twip.is_some()
        || h_twip.is_some()
        || h_space.is_some()
        || v_space.is_some()
        || x_twip.is_some()
        || y_twip.is_some()
        || h_anchor.is_some()
        || v_anchor.is_some()
        || x_align.is_some()
        || y_align.is_some()
        || anchor_lock.is_some()
        || h_rule.is_some();
    // Official dropCap=none, and official drop/margin with only optional
    // lines, are typo-identical to omitted when no wrap or geometry is set.
    if !has_geom {
        match drop_cap {
            Some("none") | Some("drop") | Some("margin") => return Ok(None),
            None if lines.is_none() => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    let is_drop = matches!(drop_cap, Some("drop") | Some("margin"));
    if is_drop && w_twip.is_none() && h_twip.is_none() {
        // Official drop/margin + wrap=around + hSpace, no explicit w/h:
        // typo-width of the letter, one typo line tall. lines is ignored.
        // drop vs margin, omitted anchors, margin 0,0, and text anchors
        // are typo-identical on a first short Latin letter at the body origin.
        let Some(FrameWrap::Around) = wrap else {
            return Err(unsupported());
        };
        let Some(h_space) = h_space else {
            return Err(unsupported());
        };
        if v_space.unwrap_or(0) != 0 {
            return Err(unsupported());
        }
        let (h_anchor, v_anchor, x_twip, y_twip) = match (h_anchor, v_anchor, x_twip, y_twip) {
            (None, None, None, None) => (FrameHAnchor::Margin, FrameVAnchor::Margin, 0, 0),
            (Some(FrameHAnchor::Margin), Some(FrameVAnchor::Margin), x, y) => (
                FrameHAnchor::Margin,
                FrameVAnchor::Margin,
                x.unwrap_or(0),
                y.unwrap_or(0),
            ),
            (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), None, None)
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), Some(0), None)
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), None, Some(0))
            | (Some(FrameHAnchor::Text), Some(FrameVAnchor::Text), Some(0), Some(0)) => {
                (FrameHAnchor::Margin, FrameVAnchor::Margin, 0, 0)
            }
            _ => return Err(unsupported()),
        };
        if x_align.is_some() || y_align.is_some() || anchor_lock.is_some() || h_rule.is_some() {
            // Official drop typo-extent did not measure these attrs.
            return Err(unsupported());
        }
        return Ok(Some(ParaFrame {
            wrap: FrameWrap::Around,
            w_twip: 0,
            h_twip: 0,
            h_space,
            v_space: 0,
            x_twip,
            y_twip,
            x_align: FrameXAlign::Offset,
            y_align: FrameYAlign::Offset,
            h_anchor,
            v_anchor,
            typo_extent: true,
        }));
    }
    if is_drop {
        // Official dropCap with explicit w/h or other unmeasured stacks.
        return Err(unsupported());
    }
    let (Some(wrap), Some(w_twip), Some(h_twip), Some(h_anchor), Some(v_anchor)) =
        (wrap, w_twip, h_twip, h_anchor, v_anchor)
    else {
        return Err(unsupported());
    };
    // Official typo of hRule=exact / atLeast / auto when h is set is a no-op.
    // auto without h is official-hash-identical to h=1440 on the short follow
    // packing, but the height would not show if follow only needs one
    // beside-line; do not invent auto height (h remains required).
    match h_rule {
        None | Some("exact") | Some("atLeast") | Some("auto") => {}
        _ => return Err(unsupported()),
    }
    let (x_twip, x_align) = match (x_twip, x_align) {
        // Official typo: when both x and xAlign are set, typo follows x.
        (Some(x), None) | (Some(x), Some(_)) => (x, FrameXAlign::Offset),
        (None, Some("left")) => (0, FrameXAlign::Offset),
        (None, Some("inside")) => (0, FrameXAlign::Inside),
        (None, Some("center")) => (0, FrameXAlign::Center),
        (None, Some("right")) => (0, FrameXAlign::Right),
        (None, Some("outside")) => (0, FrameXAlign::Outside),
        _ => return Err(unsupported()),
    };
    match (x_align, h_anchor) {
        (FrameXAlign::Offset, _)
        | (FrameXAlign::Center, FrameHAnchor::Margin | FrameHAnchor::Text | FrameHAnchor::Page)
        | (FrameXAlign::Right, FrameHAnchor::Margin | FrameHAnchor::Page | FrameHAnchor::Text)
        | (FrameXAlign::Inside | FrameXAlign::Outside, FrameHAnchor::Margin) => {}
        // Official typo of xAlign=outside + hAnchor=text was not measured.
        _ => return Err(unsupported()),
    }
    let (y_twip, y_align) = match (y_twip, y_align) {
        (Some(y), None) => (y, FrameYAlign::Offset),
        // Official typo of y=0 + yAlign=top is typo-identical to y.
        (Some(y), Some("top")) => (y, FrameYAlign::Offset),
        // Official typo: when both y and yAlign=center are set, typo follows y
        // (same precedence as x over xAlign). Do not invent y + bottom/outside.
        (Some(y), Some("center")) => (y, FrameYAlign::Offset),
        (None, Some("top")) => (0, FrameYAlign::Offset),
        (None, Some("inline")) => (0, FrameYAlign::Inline),
        (None, Some("inside")) => (0, FrameYAlign::Inside),
        (None, Some("center")) => (0, FrameYAlign::Center),
        (None, Some("bottom")) => (0, FrameYAlign::Bottom),
        (None, Some("outside")) => (0, FrameYAlign::Outside),
        _ => return Err(unsupported()),
    };
    if matches!(y_align, FrameYAlign::Center)
        && !matches!(v_anchor, FrameVAnchor::Margin | FrameVAnchor::Page)
    {
        // Official typo of yAlign=center + vAnchor=page on default equal-margin
        // A4 is typo-identical to vAnchor=margin center. Do not invent
        // bottom/outside + page, or center + text.
        return Err(unsupported());
    }
    if matches!(y_align, FrameYAlign::Bottom | FrameYAlign::Outside)
        && !matches!(v_anchor, FrameVAnchor::Margin)
    {
        // Official typo of vertical bottom/outside was measured only with vAnchor=margin.
        return Err(unsupported());
    }
    let _ = anchor_lock;
    Ok(Some(ParaFrame {
        wrap,
        w_twip,
        h_twip,
        h_space: h_space.unwrap_or(0),
        v_space: v_space.unwrap_or(0),
        x_twip,
        y_twip,
        x_align,
        y_align,
        h_anchor,
        v_anchor,
        typo_extent: false,
    }))
}

fn stash_frame_para(
    line: &PendingText,
    wrap_boxes: &mut Vec<WrapBox>,
    frame_paints: &mut Vec<PendingFramePaint>,
    page_index: usize,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    story_y: i64,
    at_page_top: bool,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let frame = line.frame.ok_or_else(unsupported)?;
    if line.page_break_before
        || line.keep_next
        || line.keep_lines
        || line.list_marker.is_some()
        || line.pbdr.is_some()
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.em != EmKind::None
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.vert_align != VertAlign::Baseline
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.super_script
        || line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.before_twip != 0
        || line.after_twip != 0
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
    {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if (matches!(frame.h_anchor, FrameHAnchor::Text)
        || matches!(frame.v_anchor, FrameVAnchor::Text))
        && (!at_page_top || story_y != margin_top)
    {
        // Official text-anchor typo was measured only at the body origin.
        return Err(unsupported());
    }
    let (frame_w, frame_h) = if frame.typo_extent {
        official_dropcap_typo_extent(line, dpi)?
    } else {
        (frame.w_twip, frame.h_twip)
    };
    if matches!(frame.x_align, FrameXAlign::Inside | FrameXAlign::Outside)
        || matches!(frame.y_align, FrameYAlign::Inside | FrameYAlign::Outside)
    {
        // Official inside/outside typo was measured only on the first page.
        if page_index != 0 {
            return Err(unsupported());
        }
    }
    if matches!(frame.y_align, FrameYAlign::Inline) && (!at_page_top || story_y != margin_top) {
        // Official yAlign=inline typo was measured only at the body origin.
        return Err(unsupported());
    }
    let typo_left = match (frame.h_anchor, frame.x_align) {
        (FrameHAnchor::Margin | FrameHAnchor::Text, FrameXAlign::Offset | FrameXAlign::Inside) => {
            margin_left.saturating_add(frame.x_twip)
        }
        (FrameHAnchor::Page, FrameXAlign::Offset) => frame.x_twip,
        (FrameHAnchor::Margin | FrameHAnchor::Text, FrameXAlign::Center) => {
            if frame_w > body_w {
                return Err(unsupported());
            }
            margin_left.saturating_add((body_w.saturating_sub(frame_w)) / 2)
        }
        (FrameHAnchor::Page, FrameXAlign::Center) => {
            if frame_w > page_w {
                return Err(unsupported());
            }
            (page_w.saturating_sub(frame_w)) / 2
        }
        (FrameHAnchor::Margin, FrameXAlign::Right | FrameXAlign::Outside)
        | (FrameHAnchor::Text, FrameXAlign::Right) => {
            // Official typo of xAlign=right + hAnchor=text at the body origin
            // is typo-identical to hAnchor=margin right. Do not invent
            // outside + text, or text anchors off the body origin.
            if frame_w > body_w {
                return Err(unsupported());
            }
            margin_left.saturating_add(body_w.saturating_sub(frame_w))
        }
        (FrameHAnchor::Page, FrameXAlign::Right) => {
            if frame_w > page_w {
                return Err(unsupported());
            }
            page_w.saturating_sub(frame_w)
        }
        _ => return Err(unsupported()),
    };
    let typo_top = match (frame.v_anchor, frame.y_align) {
        (
            FrameVAnchor::Margin | FrameVAnchor::Text,
            FrameYAlign::Offset | FrameYAlign::Inline | FrameYAlign::Inside,
        ) => margin_top.saturating_add(frame.y_twip),
        (FrameVAnchor::Page, FrameYAlign::Offset) => frame.y_twip,
        (FrameVAnchor::Margin, FrameYAlign::Center) => {
            if frame_h > body_h {
                return Err(unsupported());
            }
            margin_top.saturating_add((body_h.saturating_sub(frame_h)) / 2)
        }
        (FrameVAnchor::Page, FrameYAlign::Center) => {
            // Official typo on default equal-margin A4 is typo-identical to
            // vAnchor=margin center; (page_h-h)/2 matches that packing there
            // and is the same formula already landed for xAlign=center+page.
            if frame_h > page_h {
                return Err(unsupported());
            }
            (page_h.saturating_sub(frame_h)) / 2
        }
        (FrameVAnchor::Margin, FrameYAlign::Bottom | FrameYAlign::Outside) => {
            if frame_h > body_h {
                return Err(unsupported());
            }
            margin_top.saturating_add(body_h.saturating_sub(frame_h))
        }
        _ => return Err(unsupported()),
    };
    if typo_left < 0 || typo_top < 0 {
        return Err(unsupported());
    }
    let right = typo_left.saturating_add(frame_w);
    let bottom = typo_top.saturating_add(frame_h);
    if right > page_w || bottom > page_h {
        return Err(unsupported());
    }
    let row_w = if frame.typo_extent {
        // typo_width_run and wrap_text_lines_var can differ by a twip;
        // official drop packing uses typo width only for the wrap box.
        frame_w.saturating_add(200)
    } else {
        frame_w
    };
    let rows = typo_rows_of_text(line, row_w, row_w, dpi)?;
    if rows.len() != 1 {
        // Official wrap was measured on a short unwrapped frame body only.
        return Err(unsupported());
    }
    let typo_w = typo_width_run(
        rows[0].trim_end_matches(' '),
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.w_scale_pct,
        line.char_spacing_twip,
    )?;
    if typo_w > frame_w {
        return Err(unsupported());
    }
    if frame.wrap != FrameWrap::None {
        wrap_boxes.push(WrapBox {
            page: page_index,
            left: typo_left,
            top: typo_top,
            right,
            bottom,
            dist_t: frame.v_space,
            dist_b: frame.v_space,
            dist_l: frame.h_space,
            dist_r: frame.h_space,
            mode: match frame.wrap {
                FrameWrap::Around => FloatWrap::Square,
                FrameWrap::NotBeside => FloatWrap::TopAndBottom,
                FrameWrap::None => FloatWrap::None,
            },
            side: WrapSide::Both,
            polygon: None,
        });
    }
    frame_paints.push(PendingFramePaint {
        page: page_index,
        typo_left,
        typo_top,
        frame_w,
        typo_extent: frame.typo_extent,
        line: line.clone(),
    });
    Ok(())
}

fn official_dropcap_typo_extent(line: &PendingText, dpi: RenderDpi) -> Result<(i64, i64), Error> {
    // Official Export of drop/margin + wrap=around + hSpace on a short
    // default 11 pt Latin letter does not enlarge the letter, does not
    // honor lines as wrap height, and uses the typo width of the letter
    // (trailing paragraph-mark space excluded) plus one typo line.
    if line.sz != DEFAULT_SZ
        || !matches!(
            line.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        )
    {
        return Err(unsupported());
    }
    let visible = line.text.trim_end_matches(' ');
    let mut chars = visible.chars();
    let Some(ch) = chars.next() else {
        return Err(unsupported());
    };
    if chars.next().is_some() || !ch.is_ascii_alphabetic() {
        return Err(unsupported());
    }
    let typo_w = typo_width_run(
        visible,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.w_scale_pct,
        line.char_spacing_twip,
    )?;
    if typo_w <= 0 {
        return Err(unsupported());
    }
    let typo_h = line_advance_spaced(line.sz, line.line)?;
    Ok((typo_w, typo_h))
}

fn paint_stashed_frames(
    pages: &mut [Page],
    paints: &[PendingFramePaint],
    dpi: RenderDpi,
) -> Result<(), Error> {
    for paint in paints {
        let page = pages.get_mut(paint.page).ok_or_else(unsupported)?;
        let row_w = if paint.typo_extent {
            // typo_width_run and wrap_text_lines_var can differ by a twip.
            paint.frame_w.saturating_add(200)
        } else {
            paint.frame_w
        };
        let rows = typo_rows_of_text(&paint.line, row_w, row_w, dpi)?;
        if rows.len() != 1 {
            return Err(unsupported());
        }
        let content_right = paint.typo_left.saturating_add(paint.frame_w);
        // typo_width_twip rounds px to twip; paint_text compares typo px
        // to twip_px_round(body_w). A tight typo-width body box can then
        // NI on a one-letter dropCap. Slack is paint-only; wrap stays typo_w.
        let content_w = if paint.typo_extent {
            paint.frame_w.saturating_add(200)
        } else {
            paint.frame_w
        };
        place_text_row(
            page,
            &paint.line,
            &rows[0],
            paint.typo_left,
            content_w,
            paint.typo_left,
            content_right,
            paint.typo_top,
            dpi,
            true,
            true,
        )?;
    }
    Ok(())
}

fn line_advance_twip(sz: u32) -> Result<i64, Error> {
    line_offset_twip(1, sz)
}

fn line_advance_spaced(sz: u32, line: LineSpacing) -> Result<i64, Error> {
    let single = line_advance_twip(sz)?;
    match line {
        LineSpacing::Auto {
            two_hundred_fortieths,
        } => {
            if two_hundred_fortieths == 0 {
                return Err(unsupported());
            }
            if two_hundred_fortieths == 240 {
                return Ok(single);
            }
            Ok(single.saturating_mul(i64::from(two_hundred_fortieths)) / 240)
        }
        LineSpacing::Exact(twips) => {
            if twips <= 0 {
                return Err(unsupported());
            }
            Ok(twips)
        }
        LineSpacing::AtLeast(twips) => {
            if twips <= 0 {
                return Err(unsupported());
            }
            Ok(single.max(twips))
        }
    }
}

fn cell_line_box_spaced(sz: u32, line: LineSpacing) -> Result<i64, Error> {
    let adv = line_advance_spaced(sz, line)?;
    if sz == DEFAULT_SZ {
        if matches!(
            line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        ) {
            empty_auto_row_twip()
        } else {
            let extra = empty_auto_row_twip()? - line_advance_twip(DEFAULT_SZ)?;
            Ok(adv.saturating_add(extra.max(0)))
        }
    } else {
        Ok(adv)
    }
}

/// Calibri 单倍：`sz` 半磅 × 25000 / 2048 twip（见文件头 Calibri TTF 2500/2048）。
fn line_offset_twip(line_index: u64, sz: u32) -> Result<i64, Error> {
    // DEFAULT_SZ 走 LINE_NUM，与历史空段分页同一整数除法路径。
    let n = if sz == DEFAULT_SZ {
        line_index.saturating_mul(LINE_NUM) / LINE_DEN
    } else {
        line_index
            .saturating_mul(u64::from(sz))
            .saturating_mul(25_000)
            / LINE_DEN
    };
    i64::try_from(n).map_err(|_| unsupported())
}

struct MixedLine {
    height_twip: i64,
    segs: Vec<MixedSeg>,
    shd_fill: Option<[u8; 3]>,
    shd_left_twip: i64,
    shd_width_twip: i64,
    auto_space: AutoSpace,
}

enum MixedSeg {
    Text {
        text: String,
        sz: u32,
        fonts: RunFonts,
        left_twip: i64,
        body_w_twip: i64,
        color: [u8; 3],
        bold: bool,
        italic: bool,
        super_script: bool,
        line_sz: u32,
        vert_align: VertAlign,
        char_spacing_twip: i64,
        w_scale_pct: u32,
        highlight: Option<[u8; 3]>,
        underline: UnderlineKind,
        strike: StrikeKind,
    },
    Image {
        left_twip: i64,
        height_twip: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Math {
        left_twip: i64,
        layout: super::math_paint::MathLayout,
    },
    Ruby {
        left_twip: i64,
        layout: super::ruby_paint::RubyLayout,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    CommentStart {
        #[allow(dead_code)]
        id: String,
    },
    CommentEnd {
        #[allow(dead_code)]
        id: String,
    },
    CommentRef {
        left_twip: i64,
        id: String,
    },
    Control {
        left_twip: i64,
        width_twip: i64,
        height_twip: i64,
        text: String,
        text_w_twip: i64,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
}

const OMITTED_DEFAULT_TAB_TWIP: i64 = 420;

fn parse_default_tab_stop(pkg: &Package, doc_part: &str) -> Result<i64, Error> {
    let Some(part) = super::notes::settings_part_name(pkg, doc_part)? else {
        return Ok(OMITTED_DEFAULT_TAB_TWIP);
    };
    let doc = xml::parse(pkg.get(&part)?)?;
    let Some(el) = doc.root.child_by_local("defaultTabStop") else {
        return Ok(OMITTED_DEFAULT_TAB_TWIP);
    };
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    let n = parse_twip(raw)?;
    if n <= 0 {
        return Err(unsupported());
    }
    Ok(n)
}

fn next_tab_stop_twip(pos: i64, origin: i64, stop: i64) -> Result<i64, Error> {
    if stop <= 0 || pos < origin {
        return Err(unsupported());
    }
    let rel = pos - origin;
    Ok(origin.saturating_add((rel / stop + 1).saturating_mul(stop)))
}

fn tab_segments(
    text: &str,
    typo_left: i64,
    origin_left: i64,
    content_right: i64,
    stop: i64,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<Vec<(i64, String)>, Error> {
    if text.starts_with('\t')
        || text.ends_with('\t')
        || text.contains('\n')
        || text.contains('\u{0c}')
        || text.contains('\u{0e}')
    {
        return Err(unsupported());
    }
    let mut out = Vec::new();
    let mut x = typo_left;
    for (i, seg) in text.split('\t').enumerate() {
        if i > 0 {
            x = next_tab_stop_twip(x, origin_left, stop)?;
            if x >= content_right {
                return Err(unsupported());
            }
        }
        if seg.is_empty() {
            // Consecutive / leading / trailing tabs were not official-exported.
            return Err(unsupported());
        }
        let w = typo_width_twip(seg, sz, fonts, dpi, bold, italic)?;
        if x.saturating_add(w) > content_right {
            return Err(unsupported());
        }
        out.push((x, seg.to_string()));
        x = x.saturating_add(w);
    }
    if out.is_empty() {
        return Err(unsupported());
    }
    Ok(out)
}

/// Official typo line advance for measured em marks grows by 4/13 of the
/// run em (11 pt wrap: second typo line 16.82 pt vs default 13.43 pt),
/// including comma and circle whose marks sit above the letters.
fn em_dot_extra_twip(sz: u32, em: EmKind) -> i64 {
    match em {
        EmKind::Dot | EmKind::UnderDot | EmKind::Comma | EmKind::Circle => {
            i64::from(sz) * 10 * 4 / 13
        }
        EmKind::None => 0,
    }
}

fn text_line_advance_twip(line: &PendingText) -> Result<i64, Error> {
    Ok(
        line_advance_spaced(line.sz, line.line)?
            .saturating_add(em_dot_extra_twip(line.sz, line.em)),
    )
}

fn typo_rows_of_text(
    line: &PendingText,
    first_w: i64,
    rest_w: i64,
    dpi: RenderDpi,
) -> Result<Vec<String>, Error> {
    if line.text.contains('\u{0c}') || line.text.contains('\u{0e}') {
        return Err(unsupported());
    }
    if line.text.contains('\t') {
        if line.text.contains('\n') {
            return Err(unsupported());
        }
        if line.char_spacing_twip != 0
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
            || line.em != EmKind::None
        {
            return Err(unsupported());
        }
        return Ok(vec![line.text.clone()]);
    }
    if line.char_spacing_twip != 0
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.vert_align != VertAlign::Baseline
        || line.w_scale_pct != 100
    {
        let w = if line.w_scale_pct != 100 {
            typo_width_twip_scaled(
                &line.text,
                line.sz,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
                line.w_scale_pct,
            )?
        } else {
            typo_width_spaced(
                &line.text,
                line.sz,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
                line.char_spacing_twip,
            )?
        };
        if w <= first_w {
            return Ok(vec![line.text.clone()]);
        }
        // Wrapping plus character spacing, hyphen marks, vertAlign, or w:w was not official-exported.
        return Err(unsupported());
    }
    if line.word_wrap_off && first_w != rest_w {
        // Official typo was measured on default indents only.
        return Err(unsupported());
    }
    let rows = wrap_text_lines_var(
        &line.text,
        line.sz,
        first_w,
        rest_w,
        dpi,
        &line.fonts,
        line.bold,
        line.italic,
        line.word_wrap_off,
    )?;
    reject_bidi_wrap(line, &rows)?;
    if line.mirror_indents && rows.len() > 1 {
        // Official typo of mirrorIndents plus indent was measured on a
        // short unwrapped first-page Hello only.
        return Err(unsupported());
    }
    if !matches!(line.text_align, TextAlign::None) && rows.len() > 1 {
        // Official typo of textAlignment was measured on a short unwrapped Hello.
        return Err(unsupported());
    }
    Ok(rows)
}

fn first_section_text(text: &str) -> &str {
    text.split('\u{0c}')
        .next()
        .unwrap_or(text)
        .split('\u{0e}')
        .next()
        .unwrap_or(text)
}

/// Official typo on default 11 pt Calibri exact line: baseline shift vs
/// omitted textAlignment is constant across exact 240/480/720.
/// top +10.44 pt, center +3.84 pt, bottom -1.44 pt, stored as twips.
/// Measured auto/atLeast short Hello: center/top/bottom are ink no-ops.
const TEXT_ALIGN_TOP_DY_TWIP: i64 = 209;
const TEXT_ALIGN_CENTER_DY_TWIP: i64 = 77;
const TEXT_ALIGN_BOTTOM_DY_TWIP: i64 = -29;

fn text_align_dy_twip(line: &PendingText) -> Result<i64, Error> {
    if matches!(line.text_align, TextAlign::None) {
        return Ok(0);
    }
    if line.sz != DEFAULT_SZ {
        return Err(unsupported());
    }
    match line.line {
        // Official 96 dpi ink of center/top/bottom on measured auto and
        // atLeast short Hello is byte-identical to the same spacing without
        // textAlignment (PDF text origin may drift 0.12 pt; do not invent a
        // shift). Measured: auto 240/360/480; atLeast 480/720/960.
        LineSpacing::Auto {
            two_hundred_fortieths: 240 | 360 | 480,
        }
        | LineSpacing::AtLeast(480 | 720 | 960) => Ok(0),
        LineSpacing::Exact(_) => Ok(match line.text_align {
            TextAlign::None => 0,
            TextAlign::Top => TEXT_ALIGN_TOP_DY_TWIP,
            TextAlign::Center => TEXT_ALIGN_CENTER_DY_TWIP,
            TextAlign::Bottom => TEXT_ALIGN_BOTTOM_DY_TWIP,
        }),
        _ => Err(unsupported()),
    }
}

fn place_text_row(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    typo_left: i64,
    content_w: i64,
    origin_left: i64,
    content_right: i64,
    y: i64,
    dpi: RenderDpi,
    first_typo: bool,
    last_typo: bool,
) -> Result<(), Error> {
    let y = y.saturating_add(text_align_dy_twip(line)?);
    if line.outline
        && (line.frame.is_some()
            || line.list_marker.is_some()
            || line.vert_align != VertAlign::Baseline
            || line.has_no_break_hyphen
            || line.has_soft_hyphen)
    {
        // Official outline+highlight/spacing/strike/u/w:w/em measured on plain
        // left Hello. frame / list / vertAlign / hyphen stay NI.
        return Err(unsupported());
    }
    if first_typo {
        place_list_marker(page, line, typo_left, y, content_w)?;
    }
    if let Some(color) = line.shd_fill {
        let width = content_right.saturating_sub(origin_left);
        let height = text_line_advance_twip(line)?;
        push_shd_fill(page, origin_left, y, width, height, color);
    }
    if let Some(color) = line.highlight {
        let height = text_line_advance_twip(line)?;
        let tw = typo_width_run(
            row,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
            line.char_spacing_twip,
        )?;
        push_shd_fill(page, typo_left, y, tw.max(0), height, color);
    }
    if row.contains('\t') {
        if line.outline {
            return Err(unsupported());
        }
        match line.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if line.indent_right != 0 {
            return Err(unsupported());
        }
        if line.char_spacing_twip != 0
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.vert_align != VertAlign::Baseline
            || line.w_scale_pct != 100
        {
            return Err(unsupported());
        }
        let segs = tab_segments(
            row,
            typo_left,
            origin_left,
            content_right,
            line.tab_stop_twip,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
        )?;
        for (x, text) in segs {
            page.texts.push(TextLine {
                text,
                sz: line.sz,
                left_twip: x,
                top_twip: y,
                body_w_twip: content_w,
                fonts: line.fonts.clone(),
                color: line.color,
                bold: line.bold,
                italic: line.italic,
                super_script: false,
                char_spacing_twip: 0,
                w_scale_pct: line.w_scale_pct,
                underline: UnderlineKind::None,
                strike: StrikeKind::None,

                outline: false,
                justify: JustifyPaint::None,
                justify_gap_twip: 0,
                justify_rem: 0,
                auto_space: line.auto_space,
            });
        }
        return Ok(());
    }
    if row.contains('\n') || row.contains('\u{0c}') || row.contains('\u{0e}') {
        return Err(unsupported());
    }
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute))
        && (line.char_spacing_twip != 0
            || line.w_scale_pct != 100
            || line.vert_align != VertAlign::Baseline
            || line.highlight.is_some()
            || line.underline != UnderlineKind::None
            || line.strike != StrikeKind::None
            || line.em != EmKind::None
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.text.contains('\n')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        return Err(unsupported());
    }
    if line.em != EmKind::None
        && (line.char_spacing_twip != 0
            || line.w_scale_pct != 100
            || line.vert_align != VertAlign::Baseline
            || line.highlight.is_some()
            || line.underline != UnderlineKind::None
            || line.strike != StrikeKind::None
            || line.shd_fill.is_some()
            || line.pbdr.is_some()
            || line.list_marker.is_some()
            || line.has_no_break_hyphen
            || line.has_soft_hyphen
            || line.super_script
            || line.text.contains('\t')
            || line.text.contains('\n')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        // Official em marks stacked with other typography or para chrome were not measured.
        return Err(unsupported());
    }
    if matches!(line.em, EmKind::Comma | EmKind::Circle) && line.italic {
        // Official comma/circle italic was not measured.
        return Err(unsupported());
    }
    if matches!(line.em, EmKind::Comma | EmKind::Circle)
        && !(line.sz == DEFAULT_SZ || line.sz == 28 || line.sz == 56)
    {
        // Official comma/circle measured at 11/14/28 pt only.
        return Err(unsupported());
    }
    let left_twip = align_text_left(
        typo_left,
        content_w,
        row,
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        resolve_bidi_jc(line.jc, line.bidi),
    )?;
    let (paint_sz, top_twip) = if line.vert_align == VertAlign::Baseline {
        (line.sz, y)
    } else {
        let paint_sz = super_sz(line.sz);
        (
            paint_sz,
            vert_align_top_twip(
                y,
                line.sz,
                paint_sz,
                line.vert_align,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
            )?,
        )
    };
    let measured = row.trim_end_matches(' ');
    let typo_w = if measured.is_empty() {
        0
    } else {
        typo_width_twip(measured, line.sz, &line.fonts, dpi, line.bold, line.italic)?
    };
    let (justify, justify_gap_twip, justify_rem) =
        justify_plan(row, line.jc, last_typo, content_w, typo_w)?;
    page.texts.push(TextLine {
        text: row.to_string(),
        sz: paint_sz,
        left_twip,
        top_twip,
        body_w_twip: content_w,
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        char_spacing_twip: line.char_spacing_twip,
        w_scale_pct: line.w_scale_pct,
        underline: line.underline,
        strike: line.strike,
        outline: line.outline,
        justify,
        justify_gap_twip,
        justify_rem,
        auto_space: line.auto_space,
    });
    if line.em != EmKind::None {
        place_em_marks(page, line, row, left_twip, y, content_w, dpi)?;
    }
    Ok(())
}

fn place_em_marks(
    page: &mut Page,
    line: &PendingText,
    row: &str,
    left_twip: i64,
    y: i64,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    // Official Export paints one regular mark per visible non-space letter,
    // at the run size and run color (the mark face stays regular even when
    // the run is bold). Letter typo origins are unchanged. The typo origin
    // of the mark is not at typo-advance/2; it is the letter typo-advance
    // center minus that mark glyph's ink-center offset (a Face metric).
    // A typo_ascent_px difference between the letter face and the mark face
    // is not used to invent a center/ascent compensation.
    //
    // underDot is typo-identical to em=dot: SimSun U+FF0E, typo baseline
    // +5/13 em, typo line advance +4/13 em.
    // comma at default 11 pt regular uses Yu Gothic U+3001 with typo
    // baseline -72/55 em (official 14.4 pt at 11 pt).
    // circle at default 11 pt regular uses Malgun Gothic U+02DA with typo
    // baseline -5/13 em (official 4.2 pt at 11 pt).
    let (font, glyph, dy_twip) = match line.em {
        EmKind::None => return Ok(()),
        EmKind::Dot | EmKind::UnderDot => ("宋体", '\u{ff0e}', i64::from(line.sz) * 10 * 5 / 13),
        EmKind::Comma => ("Yu Gothic", '\u{3001}', -i64::from(line.sz) * 10 * 72 / 55),
        EmKind::Circle => (
            "Malgun Gothic",
            '\u{02da}',
            -i64::from(line.sz) * 10 * 5 / 13,
        ),
    };
    let mark_fonts = RunFonts {
        ascii: font.into(),
        east_asia: font.into(),
        cs: String::new(),
        cs_on: false,
    };
    let mark_face = open_run_face(line.sz, dpi, &mark_fonts.east_asia, false, false)?;
    let Some(ink_cx_px) = mark_face.typo_ink_center_x(glyph) else {
        return Err(unsupported());
    };
    let dpi_f = dpi.get();
    let ink_cx_twip = (ink_cx_px * 1440.0 / dpi_f).round() as i64;
    let mark_top = y.saturating_add(dy_twip);
    let mut x = left_twip;
    for ch in row.chars() {
        if ch == '\t' || ch == '\n' || ch == '\u{0c}' || ch == '\u{0e}' {
            return Err(unsupported());
        }
        let g = ch.to_string();
        let adv = typo_width_twip(&g, line.sz, &line.fonts, dpi, line.bold, line.italic)?;
        if !ch.is_whitespace() {
            let mark_left = x + adv / 2 - ink_cx_twip;
            page.texts.push(TextLine {
                text: glyph.to_string(),
                sz: line.sz,
                left_twip: mark_left,
                top_twip: mark_top,
                body_w_twip: content_w,
                fonts: mark_fonts.clone(),
                color: line.color,
                bold: false,
                italic: false,
                super_script: false,
                char_spacing_twip: 0,
                w_scale_pct: 100,
                underline: UnderlineKind::None,
                strike: StrikeKind::None,

                outline: false,
                justify: JustifyPaint::None,
                justify_gap_twip: 0,
                justify_rem: 0,
                auto_space: AutoSpace::default(),
            });
        }
        x = x.saturating_add(adv);
    }
    Ok(())
}

fn layout_leading_page_break_text(
    line: &PendingText,
    first_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') || line.text.contains('\n') {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if !line.text.starts_with('\u{0c}') {
        return Err(unsupported());
    }
    let rest = &line.text['\u{0c}'.len_utf8()..];
    if rest.is_empty() || rest.contains('\u{0c}') || rest.contains('\u{0e}') {
        return Err(unsupported());
    }
    // Official: force a new page even at the start of the document
    // (page 1 is blank of typo and ink). Text after the leading break
    // is the first typo line of that new page and uses the first
    // indent box, not the rest box of a mid-paragraph continuation.
    force_new_page(pages, y, at_page_top, margin_top);
    let mut rest_line = line.clone();
    rest_line.text = rest.to_string();
    let rows = typo_rows_of_text(&rest_line, first_w, rest_w, dpi)?;
    if rows.len() != 1 {
        return Err(unsupported());
    }
    reject_unmeasured_mirror_indents(&rest_line, pages.len().saturating_sub(1), rows.len())?;
    let adv = text_line_advance_twip(line)?;
    let fn_limit = body_limit(pages);
    ensure_space(pages, y, at_page_top, margin_top, fn_limit, adv)?;
    place_text_row(
        pages.last_mut().ok_or_else(unsupported)?,
        line,
        &rows[0],
        first_left,
        first_w,
        margin_left,
        content_right,
        *y,
        dpi,
        true,
        true,
    )?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    Ok(())
}

fn layout_only_page_break(
    line: &PendingText,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_page_break: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
) -> Result<(), Error> {
    if line.text != "\u{0c}" {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 || line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // Official: a paragraph that is only type=page occupies one typo
    // line on the current page with no visible glyph, then later
    // same-section content starts at the top of the next page. Do
    // not emit a second page when this is last in the section or
    // document (pending_page_break is dropped at end of story).
    let adv = text_line_advance_twip(line)?;
    let fn_limit = body_limit(pages);
    ensure_space(pages, y, at_page_top, margin_top, fn_limit, adv)?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    *pending_page_break = true;
    Ok(())
}

fn layout_only_column_break(
    line: &PendingText,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
) -> Result<(), Error> {
    if line.text != "\u{0e}" {
        return Err(unsupported());
    }
    if line.before_twip != 0 || line.after_twip != 0 || line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // Official: a paragraph that is only type=column in a 1-col
    // section starts a new page (even leaving a blank current page
    // at the top of the document) and reserves one typo line before
    // later content, typo-identical to a trailing type=column. The
    // reserved page is still emitted at end of section or document.
    *pending_column_break = true;
    *pending_column_empty_adv = text_line_advance_twip(line)?;
    Ok(())
}

fn layout_page_break_text(
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_page_break: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    // A leading type=page was not official-exported in this batch.
    if line.text.starts_with('\u{0c}') {
        return Err(unsupported());
    }
    let trailing = line.text.ends_with('\u{0c}');
    let mut sections: Vec<&str> = line.text.split('\u{0c}').collect();
    if trailing {
        // "A\u{0c}" splits to ["A", ""]; drop the empty tail.
        if sections.last() == Some(&"") {
            sections.pop();
        }
    }
    // Mid-paragraph empty slices (A\u{0c}\u{0c}B) stay NI.
    if sections.is_empty() || sections.iter().any(|s| s.is_empty()) {
        return Err(unsupported());
    }
    // A continued typo line after a mid-paragraph break still needs two
    // or more slices. A trailing-only break has exactly one slice.
    if !trailing && sections.len() < 2 {
        return Err(unsupported());
    }
    let adv = text_line_advance_twip(line)?;
    for (si, section) in sections.iter().enumerate() {
        if si > 0 {
            start_new_page(pages, y, at_page_top, margin_top);
        }
        let (base_first_left, base_first_w) = if si == 0 {
            (first_left, first_w)
        } else {
            (rest_left, rest_w)
        };
        let rows = wrap_text_lines_var(
            section,
            line.sz,
            base_first_w,
            rest_w,
            dpi,
            &line.fonts,
            line.bold,
            line.italic,
            line.word_wrap_off,
        )?;
        reject_if_word_wrap_off(line.word_wrap_off, section, &rows)?;
        reject_bidi_wrap(line, &rows)?;
        let n = rows.len();
        if n == 0 {
            return Err(unsupported());
        }
        // Wrapping plus a page break was not official-exported.
        if n > 1 {
            return Err(unsupported());
        }
        let first_lead = if si == 0 { line.before_twip.max(0) } else { 0 };
        for (i, row) in rows.into_iter().enumerate() {
            let lead = if i == 0 { first_lead } else { 0 };
            let fn_limit = body_limit(pages);
            ensure_space(
                pages,
                y,
                at_page_top,
                margin_top,
                fn_limit,
                lead.saturating_add(adv),
            )?;
            *y = y.saturating_add(lead);
            let (base_left, content_w) = if i == 0 {
                (base_first_left, base_first_w)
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
                *y,
                dpi,
                si == 0 && i == 0,
                false,
            )?;
            *y = y.saturating_add(adv);
            *at_page_top = false;
        }
    }
    *y = y.saturating_add(line.after_twip.max(0));
    // Official: trailing type=page starts a new page for a following
    // paragraph in this section. Do not push a blank page here; the
    // story loop starts the page only when later content needs it.
    if trailing {
        *pending_page_break = true;
    }
    Ok(())
}

fn layout_trailing_column_break_text(
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    content_right: i64,
    margin_left: i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.text.contains('\t') || line.text.contains('\u{0c}') || line.text.contains('\n') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if line.text.starts_with('\u{0e}') || !line.text.ends_with('\u{0e}') {
        return Err(unsupported());
    }
    let mut sections: Vec<&str> = line.text.split('\u{0e}').collect();
    if sections.last() == Some(&"") {
        sections.pop();
    }
    // Mid-paragraph type=column stacked with a trailing type=column,
    // or an empty pre-break slice, was not official-exported here.
    if sections.len() != 1 || sections[0].is_empty() {
        return Err(unsupported());
    }
    let pre = sections[0];
    let adv = text_line_advance_twip(line)?;
    let rows = wrap_text_lines_var(
        pre,
        line.sz,
        first_w,
        rest_w,
        dpi,
        &line.fonts,
        line.bold,
        line.italic,
        line.word_wrap_off,
    )?;
    reject_if_word_wrap_off(line.word_wrap_off, pre, &rows)?;
    reject_bidi_wrap(line, &rows)?;
    let n = rows.len();
    if n == 0 || n > 1 {
        // Wrapping plus a trailing column break was not official-exported.
        return Err(unsupported());
    }
    let first_lead = line.before_twip.max(0);
    let row = &rows[0];
    let fn_limit = body_limit(pages);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        fn_limit,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    place_text_row(
        pages.last_mut().ok_or_else(unsupported)?,
        line,
        row,
        first_left,
        first_w,
        margin_left,
        content_right,
        *y,
        dpi,
        true,
        false,
    )?;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    *y = y.saturating_add(line.after_twip.max(0));
    *pending_column_empty_adv = adv;
    *pending_column_break = true;
    let _ = rest_left;
    Ok(())
}

fn start_new_column(
    col_i: &mut i64,
    n_cols: i64,
    page_margin_left: i64,
    col_w: i64,
    col_space: i64,
    col_left: &mut i64,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_top: i64,
) -> Result<(), Error> {
    if *col_i + 1 >= n_cols {
        // type=column in the last column (next-page behavior) was not official-exported.
        return Err(unsupported());
    }
    *col_i += 1;
    *col_left =
        page_margin_left.saturating_add((*col_i).saturating_mul(col_w.saturating_add(col_space)));
    *y = margin_top;
    *at_page_top = true;
    Ok(())
}

fn layout_column_break_text(
    line: &PendingText,
    col_i: &mut i64,
    n_cols: i64,
    page_margin_left: i64,
    col_w: i64,
    col_space: i64,
    col_left: &mut i64,
    margin_top: i64,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    body_limit: &dyn Fn(&[Page]) -> i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.bidi {
        return Err(unsupported());
    }
    if line.text.contains('\t') || line.text.contains('\u{0c}') || line.text.contains('\n') {
        return Err(unsupported());
    }
    match line.jc {
        None | Some(AlignPara::Left) => {}
        _ => return Err(unsupported()),
    }
    if line.indent_right != 0 {
        return Err(unsupported());
    }
    if line.text.starts_with('\u{0e}') || line.text.ends_with('\u{0e}') {
        return Err(unsupported());
    }
    let sections: Vec<&str> = line.text.split('\u{0e}').collect();
    if sections.len() < 2 || sections.iter().any(|s| s.is_empty()) {
        return Err(unsupported());
    }
    let adv = text_line_advance_twip(line)?;
    for (si, section) in sections.iter().enumerate() {
        if si > 0 {
            start_new_column(
                col_i,
                n_cols,
                page_margin_left,
                col_w,
                col_space,
                col_left,
                y,
                at_page_top,
                margin_top,
            )?;
        }
        let (first_left, rest_left, first_w, rest_w) = indent_boxes_of(line, *col_left, col_w)?;
        let (base_first_left, base_first_w) = if si == 0 {
            (first_left, first_w)
        } else {
            (rest_left, rest_w)
        };
        let rows = wrap_text_lines_var(
            section,
            line.sz,
            base_first_w,
            rest_w,
            dpi,
            &line.fonts,
            line.bold,
            line.italic,
            line.word_wrap_off,
        )?;
        reject_if_word_wrap_off(line.word_wrap_off, section, &rows)?;
        reject_bidi_wrap(line, &rows)?;
        if rows.len() != 1 {
            // Wrap overflow inside a column, or wrapping plus a column
            // break, was not official-exported.
            return Err(unsupported());
        }
        let first_lead = if si == 0 { line.before_twip.max(0) } else { 0 };
        let row = &rows[0];
        let fn_limit = body_limit(pages);
        let n_pages = pages.len();
        ensure_space(
            pages,
            y,
            at_page_top,
            margin_top,
            fn_limit,
            first_lead.saturating_add(adv),
        )?;
        if pages.len() != n_pages {
            return Err(unsupported());
        }
        *y = y.saturating_add(first_lead);
        place_text_row(
            pages.last_mut().ok_or_else(unsupported)?,
            line,
            row,
            base_first_left,
            base_first_w,
            *col_left,
            base_first_left.saturating_add(base_first_w),
            *y,
            dpi,
            si == 0,
            false,
        )?;
        *y = y.saturating_add(adv);
        *at_page_top = false;
    }
    *y = y.saturating_add(line.after_twip.max(0));
    Ok(())
}

fn typo_width_twip(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    typo_width_twip_as(text, sz, fonts, dpi, bold, italic, AutoSpace::default())
}

fn typo_width_twip_as(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    auto_space: AutoSpace,
) -> Result<i64, Error> {
    if text.chars().any(|ch| ch.is_control()) {
        return Err(unsupported());
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let px = typo_width_mixed(text, &ascii, east.as_ref())
        + autospace_extra_px(text, sz, dpi, auto_space);
    Ok((px * 1440.0 / dpi.get()).round() as i64)
}

fn typo_width_twip_scaled(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    w_scale_pct: u32,
) -> Result<i64, Error> {
    if w_scale_pct == 100 {
        return typo_width_twip(text, sz, fonts, dpi, bold, italic);
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let px = typo_width_mixed(text, &ascii, east.as_ref()) * f64::from(w_scale_pct) / 100.0
        + autospace_extra_px(text, sz, dpi, AutoSpace::default());
    Ok((px * 1440.0 / dpi.get()).round() as i64)
}

fn typo_width_spaced(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    spacing_twip: i64,
) -> Result<i64, Error> {
    let base = typo_width_twip(text, sz, fonts, dpi, bold, italic)?;
    let n = i64::try_from(text.chars().count()).map_err(|_| unsupported())?;
    Ok(base.saturating_add(spacing_twip.saturating_mul(n)))
}

fn typo_width_run(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    w_scale_pct: u32,
    spacing_twip: i64,
) -> Result<i64, Error> {
    if w_scale_pct != 100 && spacing_twip != 0 {
        // Same-run w:w plus spacing was not official-exported.
        return Err(unsupported());
    }
    if w_scale_pct != 100 {
        typo_width_twip_scaled(text, sz, fonts, dpi, bold, italic, w_scale_pct)
    } else if spacing_twip != 0 {
        typo_width_spaced(text, sz, fonts, dpi, bold, italic, spacing_twip)
    } else {
        typo_width_twip(text, sz, fonts, dpi, bold, italic)
    }
}

fn justify_plan(
    text: &str,
    jc: Option<AlignPara>,
    last_typo: bool,
    content_w: i64,
    typo_w: i64,
) -> Result<(JustifyPaint, i64, i64), Error> {
    let kind = match jc.unwrap_or(AlignPara::Left) {
        AlignPara::Both if !last_typo => JustifyPaint::Spaces,
        AlignPara::Distribute => JustifyPaint::Chars,
        _ => return Ok((JustifyPaint::None, 0, 0)),
    };
    let measured = text.trim_end_matches(' ');
    if measured.is_empty() {
        return Ok((JustifyPaint::None, 0, 0));
    }
    let leftover = content_w.saturating_sub(typo_w).max(0);
    if leftover == 0 {
        return Ok((JustifyPaint::None, 0, 0));
    }
    let n_gaps = match kind {
        JustifyPaint::Spaces => measured.chars().filter(|&ch| ch == ' ').count(),
        JustifyPaint::Chars => measured.chars().count().saturating_sub(1),
        JustifyPaint::None => 0,
    };
    if n_gaps == 0 {
        // jc=both with no inter-word spaces stays left. Do not invent
        // CJK letter-spacing for a packed typo line.
        return Ok((JustifyPaint::None, 0, 0));
    }
    let n_gaps = i64::try_from(n_gaps).map_err(|_| unsupported())?;
    Ok((kind, leftover / n_gaps, leftover % n_gaps))
}

fn justify_extra_twip_before(line: &TextLine, char_index: usize, chars: &[char]) -> i64 {
    if line.justify == JustifyPaint::None {
        return 0;
    }
    let measured_len = line.text.trim_end_matches(' ').chars().count();
    let mut acc = 0i64;
    let mut gap_i = 0i64;
    let upto = char_index.min(chars.len());
    for i in 0..upto {
        let in_gap = i + 1 < measured_len;
        let apply = match line.justify {
            JustifyPaint::Spaces => in_gap && chars[i] == ' ',
            JustifyPaint::Chars => in_gap,
            JustifyPaint::None => false,
        };
        if apply {
            acc = acc.saturating_add(line.justify_gap_twip);
            if gap_i < line.justify_rem {
                acc = acc.saturating_add(1);
            }
            gap_i += 1;
        }
    }
    acc
}

fn apply_caps_ascii(text: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
        } else if ch.is_alphabetic() {
            return Err(unsupported());
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn fit_text_chunk(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    avail_twip: i64,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<Option<(String, String)>, Error> {
    if text.is_empty() {
        return Ok(Some((String::new(), String::new())));
    }
    if avail_twip <= 0 {
        return Ok(None);
    }
    if text.contains('\n') {
        return Ok(None);
    }
    if typo_width_twip(text, sz, fonts, dpi, bold, italic)? <= avail_twip {
        return Ok(Some((text.to_string(), String::new())));
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let max_w = f64::from(twip_px_unclamped(avail_twip, dpi)?);
    let chars: Vec<char> = text.chars().collect();
    let mut last_space: Option<usize> = None;
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        let candidate: String = chars[..=i].iter().collect();
        if typo_width_mixed(&candidate, &ascii, east.as_ref())
            + autospace_extra_px(&candidate, sz, dpi, AutoSpace::default())
            <= max_w
        {
            i += 1;
            continue;
        }
        if let Some(sp) = last_space {
            let line: String = chars[..=sp].iter().collect();
            if line.trim().is_empty() {
                return Ok(None);
            }
            let tail: String = chars[sp + 1..].iter().collect();
            return Ok(Some((line, tail)));
        }
        if i > 0 && (is_east_asia_char(chars[i]) || is_east_asia_char(chars[i - 1])) {
            let line: String = chars[..i].iter().collect();
            let tail: String = chars[i..].iter().collect();
            return Ok(Some((line, tail)));
        }
        // Official square wrap skips a gap that cannot hold the next typo word
        // and continues in the next gap on the same typo line.
        return Ok(None);
    }
    Ok(Some((text.to_string(), String::new())))
}

fn wrap_mixed_lines(
    mixed: &PendingMixed,
    left_base: i64,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<Vec<MixedLine>, Error> {
    if mixed.parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text { em, outline, .. } if *em != EmKind::None || *outline
        )
    }) {
        // Official em=dot or outline on mixed-run packing was not measured.
        return Err(unsupported());
    }
    let has_vert = mixed.parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                vert_align,
                ..
            } if *vert_align != VertAlign::Baseline
        )
    });
    if has_vert
        && mixed
            .parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
    {
        return Err(unsupported());
    }
    let mut lines: Vec<MixedLine> = Vec::new();
    let mut segs: Vec<MixedSeg> = Vec::new();
    let mut x = 0i64;
    let mut height = 0i64;

    let flush =
        |lines: &mut Vec<MixedLine>, segs: &mut Vec<MixedSeg>, x: &mut i64, height: &mut i64| {
            if segs.is_empty() {
                return;
            }
            let taken = std::mem::take(segs);
            let h = recompute_mixed_height(&taken, *height);
            lines.push(MixedLine {
                height_twip: h,
                segs: taken,
                shd_fill: mixed.shd_fill,
                shd_left_twip: left_base,
                shd_width_twip: content_w,
                auto_space: mixed.auto_space,
            });
            *x = 0;
            *height = 0;
        };

    for part in &mixed.parts {
        match part {
            InlinePart::Image {
                cx_emu,
                cy_emu,
                width_px,
                height_px,
                rgba,
            } => {
                let w = emu_twip(*cx_emu)?;
                let h = emu_twip(*cy_emu)?;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut height);
                }
                segs.push(MixedSeg::Image {
                    left_twip: left_base.saturating_add(x),
                    height_twip: h,
                    width_px: *width_px,
                    height_px: *height_px,
                    rgba: rgba.clone(),
                });
                x = x.saturating_add(w);
                height = height.max(h);
            }
            InlinePart::Math {
                nodes,
                display,
                jc,
                sz,
            } => {
                let layout = super::math_paint::layout_math(nodes, *sz, *display, dpi)?;
                let w = layout.width_twip;
                let h = layout.height_twip;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut height);
                }
                let mut left = left_base.saturating_add(x);
                if *display && x == 0 {
                    let extra = content_w.saturating_sub(w);
                    left = match jc {
                        Some(AlignPara::Center) | None if extra > 0 => {
                            left.saturating_add(extra / 2)
                        }
                        Some(AlignPara::Right) if extra > 0 => left.saturating_add(extra),
                        _ => left,
                    };
                }
                segs.push(MixedSeg::Math {
                    left_twip: left,
                    layout,
                });
                x = x.saturating_add(w);
                height = height.max(h);
            }
            InlinePart::Ruby {
                spec,
                fonts,
                color,
                bold,
                italic,
            } => {
                let fonts = fonts.clone();
                let layout = super::ruby_paint::layout_ruby(spec, |text, sz| {
                    let w = typo_width_twip(text, sz, &fonts, dpi, *bold, *italic)?;
                    let h = line_advance_twip(sz)?;
                    Ok((w, h))
                })?;
                let w = layout.width_twip;
                let h = layout.height_twip;
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut height);
                }
                segs.push(MixedSeg::Ruby {
                    left_twip: left_base.saturating_add(x),
                    layout,
                    fonts,
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                });
                x = x.saturating_add(w);
                height = height.max(h);
            }
            InlinePart::CommentStart { id } => {
                segs.push(MixedSeg::CommentStart { id: id.clone() });
            }
            InlinePart::CommentEnd { id } => {
                segs.push(MixedSeg::CommentEnd { id: id.clone() });
            }
            InlinePart::CommentRef { id } => {
                let w = COMMENT_MARK_TWIP;
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut height);
                }
                segs.push(MixedSeg::CommentRef {
                    left_twip: left_base.saturating_add(x),
                    id: id.clone(),
                });
                x = x.saturating_add(w);
                height = height.max(line_advance_twip(DEFAULT_SZ)?);
            }
            InlinePart::Control {
                text,
                sz,
                fonts,
                color,
                bold,
                italic,
            } => {
                let adv = line_advance_twip(*sz)?;
                let (text_w, fonts) = if text.is_empty() {
                    (0, fonts.clone())
                } else {
                    typo_width_control(text, *sz, fonts, dpi, *bold, *italic)?
                };
                let inner_w = text_w.max(CONTROL_MIN_W_TWIP);
                let w = inner_w
                    .saturating_add(CONTROL_PAD_TWIP * 2)
                    .saturating_add(CONTROL_BORDER_TWIP * 2);
                let h = adv
                    .saturating_add(CONTROL_PAD_TWIP * 2)
                    .saturating_add(CONTROL_BORDER_TWIP * 2);
                if w > content_w || w <= 0 || h <= 0 {
                    return Err(unsupported());
                }
                if x > 0 && x.saturating_add(w) > content_w {
                    flush(&mut lines, &mut segs, &mut x, &mut height);
                }
                segs.push(MixedSeg::Control {
                    left_twip: left_base.saturating_add(x),
                    width_twip: w,
                    height_twip: h,
                    text: text.clone(),
                    text_w_twip: text_w.saturating_add(20),
                    sz: *sz,
                    fonts,
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                });
                x = x.saturating_add(w);
                height = height.max(h);
            }
            InlinePart::NoteRef { .. } => return Err(unsupported()),
            InlinePart::Text {
                text,
                sz,
                fonts,
                color,
                bold,
                italic,
                super_script,
                line_sz,
                vert_align,
                char_spacing_twip,
                w_scale_pct,
                highlight,
                underline,
                strike,
                ..
            } => {
                let adv = line_advance_spaced(*line_sz, mixed.line)?;
                let mut rest = text.clone();
                while !rest.is_empty() {
                    let avail = content_w.saturating_sub(x);
                    // A later script run on the same typo line (mixed x+2) is official.
                    // Wrapping a vertAlign run onto a later typo line was not official-exported.
                    if *vert_align != VertAlign::Baseline && rest != *text {
                        return Err(unsupported());
                    }
                    if (*w_scale_pct != 100
                        || *char_spacing_twip != 0
                        || *underline != UnderlineKind::None
                        || *strike != StrikeKind::None
                        || highlight.is_some())
                        && rest != *text
                    {
                        // Wrapping a scaled, spaced, highlighted, or waved run was not official-exported.
                        return Err(unsupported());
                    }
                    match fit_text_chunk(&rest, *sz, fonts, avail, dpi, *bold, *italic)? {
                        None if x > 0 => {
                            if *vert_align != VertAlign::Baseline
                                || *w_scale_pct != 100
                                || *char_spacing_twip != 0
                                || *underline != UnderlineKind::None
                                || *strike != StrikeKind::None
                                || highlight.is_some()
                            {
                                return Err(unsupported());
                            }
                            flush(&mut lines, &mut segs, &mut x, &mut height);
                        }
                        None => return Err(unsupported()),
                        Some((chunk, next)) => {
                            if chunk.is_empty() {
                                if x > 0 {
                                    flush(&mut lines, &mut segs, &mut x, &mut height);
                                    continue;
                                }
                                return Err(unsupported());
                            }
                            let tw = typo_width_run(
                                &chunk,
                                *sz,
                                fonts,
                                dpi,
                                *bold,
                                *italic,
                                *w_scale_pct,
                                *char_spacing_twip,
                            )?;
                            segs.push(MixedSeg::Text {
                                text: chunk,
                                sz: *sz,
                                fonts: fonts.clone(),
                                left_twip: left_base.saturating_add(x),
                                body_w_twip: avail.max(0),
                                color: *color,
                                bold: *bold,
                                italic: *italic,
                                super_script: *super_script,
                                line_sz: *line_sz,
                                vert_align: *vert_align,
                                char_spacing_twip: *char_spacing_twip,
                                w_scale_pct: *w_scale_pct,
                                highlight: *highlight,
                                underline: *underline,
                                strike: *strike,
                            });
                            x = x.saturating_add(tw);
                            height = height.max(adv);
                            rest = next;
                            if !rest.is_empty() {
                                flush(&mut lines, &mut segs, &mut x, &mut height);
                            }
                        }
                    }
                }
            }
            InlinePart::Field { .. } => return Err(unsupported()),
        }
    }
    flush(&mut lines, &mut segs, &mut x, &mut height);
    if lines.is_empty() {
        return Err(unsupported());
    }
    if mixed.word_wrap_off {
        let explicit = mixed
            .parts
            .iter()
            .map(|part| match part {
                InlinePart::Text { text, .. } => text
                    .chars()
                    .filter(|&c| c == '\n' || c == '\u{0c}' || c == '\u{0e}')
                    .count(),
                _ => 0,
            })
            .sum::<usize>();
        if lines.len() > explicit.max(1) {
            return Err(unsupported());
        }
    }
    Ok(lines)
}

fn place_mixed_line(
    page: &mut Page,
    line: &MixedLine,
    top_twip: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if let Some(color) = line.shd_fill {
        push_shd_fill(
            page,
            line.shd_left_twip,
            top_twip,
            line.shd_width_twip,
            line.height_twip,
            color,
        );
    }
    for seg in &line.segs {
        match seg {
            MixedSeg::Text {
                text,
                sz,
                fonts,
                left_twip,
                body_w_twip,
                color,
                bold,
                italic,
                super_script,
                line_sz,
                vert_align,
                char_spacing_twip,
                w_scale_pct,
                highlight,
                underline,
                strike,
                ..
            } => {
                if let Some(fill) = highlight {
                    let tw = typo_width_run(
                        text,
                        *sz,
                        fonts,
                        dpi,
                        *bold,
                        *italic,
                        *w_scale_pct,
                        *char_spacing_twip,
                    )?;
                    push_shd_fill(
                        page,
                        *left_twip,
                        top_twip,
                        tw.max(0),
                        line.height_twip,
                        *fill,
                    );
                }
                let adv = line_advance_twip(*sz)?;
                // 与行盒底对齐，使文字靠近同行图的底（接近 Word 基线对齐）。
                // 注引用上标贴行顶，避免与正文同一基线。
                // 正文 vertAlign 按官方 11 磅基线位移，不用注引的行顶路径。
                // 同行有公式或注音时按 ascent 对齐，避免基础字被整行抬高后压到行底。
                let stacking = line_has_stacking(line);
                let top = if *super_script {
                    top_twip
                } else if *vert_align != VertAlign::Baseline {
                    let body_adv = line_advance_twip(*line_sz)?;
                    let body_top = if stacking {
                        let a = (body_adv * 4) / 5;
                        top_twip.saturating_add(mixed_line_ascent(line).saturating_sub(a).max(0))
                    } else {
                        top_twip.saturating_add(line.height_twip.saturating_sub(body_adv).max(0))
                    };
                    vert_align_top_twip(
                        body_top,
                        *line_sz,
                        *sz,
                        *vert_align,
                        fonts,
                        dpi,
                        *bold,
                        *italic,
                    )?
                } else if stacking {
                    let a = (adv * 4) / 5;
                    top_twip.saturating_add(mixed_line_ascent(line).saturating_sub(a).max(0))
                } else {
                    top_twip.saturating_add(line.height_twip.saturating_sub(adv).max(0))
                };
                page.texts.push(TextLine {
                    text: text.clone(),
                    sz: *sz,
                    left_twip: *left_twip,
                    top_twip: top,
                    body_w_twip: *body_w_twip,
                    fonts: fonts.clone(),
                    color: *color,
                    bold: *bold,
                    italic: *italic,
                    super_script: *super_script,
                    char_spacing_twip: *char_spacing_twip,
                    w_scale_pct: *w_scale_pct,
                    underline: *underline,
                    strike: *strike,
                    outline: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: line.auto_space,
                });
            }
            MixedSeg::Image {
                left_twip,
                height_twip,
                width_px,
                height_px,
                rgba,
            } => {
                let top =
                    top_twip.saturating_add(line.height_twip.saturating_sub(*height_twip).max(0));
                if top < 0 {
                    return Err(unsupported());
                }
                page.images.push(ImageBlit {
                    left_twip: *left_twip,
                    top_twip: top,
                    width_px: *width_px,
                    height_px: *height_px,
                    rgba: rgba.clone(),
                    front: false,
                    watermark: false,
                });
            }
            MixedSeg::Math { left_twip, layout } => {
                let top = math_seg_top(line, layout, top_twip);
                if top < 0 {
                    return Err(unsupported());
                }
                page.maths.push(super::math_paint::MathBlit {
                    left_twip: *left_twip,
                    top_twip: top,
                    layout: layout.clone(),
                });
            }
            MixedSeg::Ruby {
                left_twip,
                layout,
                fonts,
                color,
                bold,
                italic,
            } => {
                let top = ruby_seg_top(line, layout, top_twip);
                if top < 0 {
                    return Err(unsupported());
                }
                for g in &layout.glyphs {
                    if g.escapement_deg.abs() > 1e-9 {
                        page.rotated_texts.push(RotatedTextLine {
                            text: g.text.clone(),
                            sz: g.sz,
                            origin_left_twip: left_twip.saturating_add(g.left_twip),
                            origin_top_twip: top.saturating_add(g.top_twip),
                            body_w_twip: g.body_w_twip.saturating_add(20),
                            fonts: fonts.clone(),
                            color: *color,
                            bold: *bold,
                            italic: *italic,
                            escapement_deg: g.escapement_deg,
                        });
                    } else {
                        page.texts.push(TextLine {
                            text: g.text.clone(),
                            sz: g.sz,
                            left_twip: left_twip.saturating_add(g.left_twip),
                            top_twip: top.saturating_add(g.top_twip),
                            body_w_twip: g.body_w_twip.max(layout.width_twip).saturating_add(20),
                            fonts: fonts.clone(),
                            color: *color,
                            bold: *bold,
                            italic: *italic,
                            super_script: false,
                            char_spacing_twip: 0,
                            w_scale_pct: 100,
                            underline: UnderlineKind::None,
                            strike: StrikeKind::None,

                            outline: false,
                            justify: JustifyPaint::None,
                            justify_gap_twip: 0,
                            justify_rem: 0,
                            auto_space: line.auto_space,
                        });
                    }
                }
            }
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { left_twip, id } => {
                let adv = line_advance_twip(DEFAULT_SZ)?;
                let top = top_twip.saturating_add(line.height_twip.saturating_sub(adv).max(0));
                let mark = COMMENT_MARK_TWIP;
                page.fills.push(RuleBlit {
                    left_twip: *left_twip,
                    top_twip: top.saturating_add(adv.saturating_sub(mark).max(0)),
                    width_twip: mark,
                    thickness_twip: mark,
                    color: [200, 90, 20],
                });
                page.comment_anchors.push((id.clone(), top));
            }
            MixedSeg::Control {
                left_twip,
                width_twip,
                height_twip,
                text,
                text_w_twip,
                sz,
                fonts,
                color,
                bold,
                italic,
            } => {
                let top =
                    top_twip.saturating_add(line.height_twip.saturating_sub(*height_twip).max(0));
                if top < 0 {
                    return Err(unsupported());
                }
                push_control_chrome(page, *left_twip, top, *width_twip, *height_twip);
                if !text.is_empty() {
                    let text_left = left_twip
                        .saturating_add(CONTROL_BORDER_TWIP)
                        .saturating_add(CONTROL_PAD_TWIP);
                    let text_top = top
                        .saturating_add(CONTROL_BORDER_TWIP)
                        .saturating_add(CONTROL_PAD_TWIP);
                    page.texts.push(TextLine {
                        text: text.clone(),
                        sz: *sz,
                        left_twip: text_left,
                        top_twip: text_top,
                        body_w_twip: *text_w_twip,
                        fonts: fonts.clone(),
                        color: *color,
                        bold: *bold,
                        italic: *italic,
                        super_script: false,
                        char_spacing_twip: 0,
                        w_scale_pct: 100,
                        underline: UnderlineKind::None,
                        strike: StrikeKind::None,

                        outline: false,
                        justify: JustifyPaint::None,
                        justify_gap_twip: 0,
                        justify_rem: 0,
                        auto_space: line.auto_space,
                    });
                }
            }
        }
    }
    Ok(())
}

fn math_seg_top(line: &MixedLine, layout: &super::math_paint::MathLayout, top_twip: i64) -> i64 {
    let text_like = line.segs.iter().any(|s| matches!(s, MixedSeg::Text { .. }));
    if text_like {
        // 与同行文字基线对齐：行顶 + (行高 - 公式高) 会把分母压到行底，改为按 ascent。
        let line_ascent = mixed_line_ascent(line);
        return top_twip.saturating_add(line_ascent.saturating_sub(layout.ascent_twip).max(0));
    }
    top_twip.saturating_add(line.height_twip.saturating_sub(layout.height_twip).max(0))
}

fn line_has_stacking(line: &MixedLine) -> bool {
    line.segs
        .iter()
        .any(|s| matches!(s, MixedSeg::Math { .. } | MixedSeg::Ruby { .. }))
}

fn ruby_seg_top(line: &MixedLine, layout: &super::ruby_paint::RubyLayout, top_twip: i64) -> i64 {
    if line.segs.iter().any(|s| matches!(s, MixedSeg::Text { .. })) {
        let line_ascent = mixed_line_ascent(line);
        return top_twip.saturating_add(line_ascent.saturating_sub(layout.ascent_twip).max(0));
    }
    top_twip.saturating_add(line.height_twip.saturating_sub(layout.height_twip).max(0))
}

fn mixed_line_ascent(line: &MixedLine) -> i64 {
    mixed_segs_ascent(&line.segs)
}

fn mixed_segs_ascent(segs: &[MixedSeg]) -> i64 {
    let mut ascent = 0i64;
    for seg in segs {
        match seg {
            MixedSeg::Math { layout, .. } => ascent = ascent.max(layout.ascent_twip),
            MixedSeg::Ruby { layout, .. } => ascent = ascent.max(layout.ascent_twip),
            MixedSeg::Text {
                sz,
                super_script,
                line_sz,
                vert_align,
                ..
            } => {
                let metric_sz = if *vert_align != VertAlign::Baseline {
                    *line_sz
                } else {
                    *sz
                };
                if let Ok(adv) = line_advance_twip(metric_sz) {
                    let a = if *super_script {
                        line_advance_twip(*sz).unwrap_or(adv)
                    } else {
                        (adv * 4) / 5
                    };
                    ascent = ascent.max(a);
                }
            }
            MixedSeg::Image { height_twip, .. } => ascent = ascent.max(*height_twip),
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    ascent = ascent.max((adv * 4) / 5);
                }
            }
            MixedSeg::Control { height_twip, .. } => ascent = ascent.max(*height_twip),
        }
    }
    ascent
}

fn mixed_segs_below(segs: &[MixedSeg]) -> i64 {
    let mut below = 0i64;
    for seg in segs {
        match seg {
            MixedSeg::Math { layout, .. } => {
                below = below.max(layout.height_twip.saturating_sub(layout.ascent_twip))
            }
            MixedSeg::Ruby { layout, .. } => {
                below = below.max(layout.height_twip.saturating_sub(layout.ascent_twip))
            }
            MixedSeg::Text {
                sz,
                super_script,
                line_sz,
                vert_align,
                ..
            } => {
                let metric_sz = if *vert_align != VertAlign::Baseline {
                    *line_sz
                } else {
                    *sz
                };
                if let Ok(adv) = line_advance_twip(metric_sz) {
                    let a = if *super_script {
                        line_advance_twip(*sz).unwrap_or(adv)
                    } else {
                        (adv * 4) / 5
                    };
                    below = below.max(adv.saturating_sub(a));
                }
            }
            MixedSeg::Image { .. } => {}
            MixedSeg::CommentStart { .. } | MixedSeg::CommentEnd { .. } => {}
            MixedSeg::CommentRef { .. } => {
                if let Ok(adv) = line_advance_twip(DEFAULT_SZ) {
                    let a = (adv * 4) / 5;
                    below = below.max(adv.saturating_sub(a));
                }
            }
            MixedSeg::Control { .. } => {}
        }
    }
    below
}

fn recompute_mixed_height(segs: &[MixedSeg], fallback: i64) -> i64 {
    if !segs
        .iter()
        .any(|s| matches!(s, MixedSeg::Math { .. } | MixedSeg::Ruby { .. }))
    {
        return fallback.max(1);
    }
    mixed_segs_ascent(segs)
        .saturating_add(mixed_segs_below(segs))
        .max(1)
}

fn wrap_text_lines(
    text: &str,
    sz: u32,
    body_w_twip: i64,
    dpi: RenderDpi,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
    word_wrap_off: bool,
) -> Result<Vec<String>, Error> {
    if text.contains('\n') {
        if text.split('\n').any(|seg| seg.is_empty()) {
            return Err(unsupported());
        }
        let mut out = Vec::new();
        for seg in text.split('\n') {
            out.extend(wrap_text_lines(
                seg,
                sz,
                body_w_twip,
                dpi,
                fonts,
                bold,
                italic,
                word_wrap_off,
            )?);
        }
        return Ok(out);
    }
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    };
    let max_w = f64::from(twip_px_unclamped(body_w_twip, dpi)?);
    if typo_width_mixed(text, &ascii, east.as_ref())
        + autospace_extra_px(text, sz, dpi, AutoSpace::default())
        <= max_w
    {
        return Ok(vec![text.to_string()]);
    }
    // ASCII 空格贪心：断在最后一个仍放得下的空格；断点空格留在上行（与 Word 16.0 一致）。
    // 东亚文字在没有空格时按字断开。不 collapse 多空格。
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut last_space: Option<usize> = None;
    while i < chars.len() {
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        let end = i + 1;
        let candidate: String = chars[start..end].iter().collect();
        if typo_width_mixed(&candidate, &ascii, east.as_ref())
            + autospace_extra_px(&candidate, sz, dpi, AutoSpace::default())
            <= max_w
        {
            i += 1;
            continue;
        }
        // Official typo: wordWrap=off breaks at the line extent, mid-word, and
        // does not hyphenate. A single Latin word wider than the line also
        // breaks at the last fitting character whether wordWrap is on or off
        // (official 150 X's default/on/off are pixel-identical).
        if word_wrap_off || last_space.filter(|&sp| sp >= start).is_none() {
            if i > start {
                let line: String = chars[start..i].iter().collect();
                lines.push(line);
                start = i;
                last_space = None;
                continue;
            }
            return Err(unsupported());
        }
        if let Some(sp) = last_space.filter(|&sp| sp >= start) {
            let line: String = chars[start..=sp].iter().collect();
            if line.trim().is_empty() {
                return Err(unsupported());
            }
            lines.push(line);
            start = sp + 1;
            last_space = None;
            i = start;
            continue;
        }
        return Err(unsupported());
    }
    if start < chars.len() {
        lines.push(chars[start..].iter().collect());
    }
    if lines.is_empty() {
        return Err(unsupported());
    }
    Ok(lines)
}

fn wrap_text_lines_var(
    text: &str,
    sz: u32,
    first_w: i64,
    rest_w: i64,
    dpi: RenderDpi,
    fonts: &RunFonts,
    bold: bool,
    italic: bool,
    word_wrap_off: bool,
) -> Result<Vec<String>, Error> {
    if text.contains('\n') {
        if text.split('\n').any(|seg| seg.is_empty()) {
            return Err(unsupported());
        }
        let mut out = Vec::new();
        let mut use_first = true;
        for seg in text.split('\n') {
            if use_first {
                out.extend(wrap_text_lines_var(
                    seg,
                    sz,
                    first_w,
                    rest_w,
                    dpi,
                    fonts,
                    bold,
                    italic,
                    word_wrap_off,
                )?);
                use_first = false;
            } else {
                // Official: typo lines after w:br use the rest box (same as wrap).
                out.extend(wrap_text_lines(
                    seg,
                    sz,
                    rest_w,
                    dpi,
                    fonts,
                    bold,
                    italic,
                    word_wrap_off,
                )?);
            }
        }
        return Ok(out);
    }
    if first_w == rest_w {
        return wrap_text_lines(text, sz, first_w, dpi, fonts, bold, italic, word_wrap_off);
    }
    let first_rows = wrap_text_lines(text, sz, first_w, dpi, fonts, bold, italic, word_wrap_off)?;
    let first_line = first_rows[0].clone();
    if first_rows.len() == 1 {
        return Ok(first_rows);
    }
    let rest = &text[first_line.len()..];
    if rest.is_empty() {
        return Ok(vec![first_line]);
    }
    let mut rest_rows = wrap_text_lines(rest, sz, rest_w, dpi, fonts, bold, italic, word_wrap_off)?;
    let mut out = vec![first_line];
    out.append(&mut rest_rows);
    Ok(out)
}

/// Official packing: first typo line starts at origin+left+first_delta
/// (firstLine positive, hanging negative; may enter the left page margin
/// but must stay non-negative). Later lines start at origin+left. The
/// content right edge is origin+width-right.
fn indent_boxes(
    origin_left: i64,
    origin_width: i64,
    left: i64,
    first_delta: i64,
    right: i64,
) -> Result<(i64, i64, i64, i64), Error> {
    if right < 0 {
        return Err(unsupported());
    }
    let rest_left = origin_left.saturating_add(left);
    let first_left = rest_left.saturating_add(first_delta);
    if first_left < 0 || rest_left < 0 {
        return Err(unsupported());
    }
    let content_right = origin_left
        .saturating_add(origin_width)
        .saturating_sub(right);
    let first_w = content_right.saturating_sub(first_left);
    let rest_w = content_right.saturating_sub(rest_left);
    if first_w <= 0 || rest_w <= 0 {
        return Err(unsupported());
    }
    Ok((first_left, rest_left, first_w, rest_w))
}

fn indent_boxes_of(
    line: &PendingText,
    origin_left: i64,
    origin_width: i64,
) -> Result<(i64, i64, i64, i64), Error> {
    indent_boxes_of_on_page(line, origin_left, origin_width, 0)
}

fn indent_boxes_of_on_page(
    line: &PendingText,
    origin_left: i64,
    origin_width: i64,
    page_index: usize,
) -> Result<(i64, i64, i64, i64), Error> {
    // Official ExportAsFixedFormat: mirrorIndents on even pages swaps left and
    // right only; firstLine/hanging stay. Odd pages keep the written indents.
    let (indent_left, indent_right) = if line.mirror_indents && page_index % 2 == 1 {
        (line.indent_right, line.indent_twip)
    } else {
        (line.indent_twip, line.indent_right)
    };
    if line.bidi {
        // Official typo: w:ind left/start on a bidi paragraph is start indent
        // (physical right). firstLine/hanging/right indent were not measured.
        if line.indent_first_delta != 0 || indent_right != 0 {
            return Err(unsupported());
        }
        indent_boxes(origin_left, origin_width, 0, 0, indent_left.max(0))
    } else {
        indent_boxes(
            origin_left,
            origin_width,
            indent_left,
            line.indent_first_delta,
            indent_right,
        )
    }
}

fn resolve_bidi_jc(jc: Option<AlignPara>, bidi: bool) -> Option<AlignPara> {
    if !bidi {
        return jc;
    }
    match jc {
        None | Some(AlignPara::Left) => Some(AlignPara::Right),
        Some(AlignPara::Right) => Some(AlignPara::Left),
        other => other,
    }
}

fn bidi_text_allowed(text: &str) -> bool {
    // Official typo was measured on a short unwrapped Latin Hello.
    !text.is_empty() && text.chars().all(|ch| ch.is_ascii_alphabetic())
}

fn reject_unmeasured_bidi(line: &PendingText) -> Result<(), Error> {
    if !line.bidi {
        return Ok(());
    }
    if !bidi_text_allowed(&line.text)
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || line.frame.is_some()
        || line.pbdr.is_some()
        || line.list_marker.is_some()
        || line.fonts.cs_on
        || line.word_wrap_off
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.em != EmKind::None
        || line.outline
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
        || matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute))
    {
        return Err(unsupported());
    }
    Ok(())
}

fn reject_bidi_wrap(line: &PendingText, rows: &[String]) -> Result<(), Error> {
    if line.bidi && rows.len() != 1 {
        return Err(unsupported());
    }
    Ok(())
}

#[derive(Clone)]
struct ListMarker {
    text: String,
    fonts: RunFonts,
    hanging_twip: i64,
}

struct NumberingState {
    doc: Option<xml::Document>,
    next: HashMap<u32, u32>,
}

impl NumberingState {
    fn load(pkg: &Package, doc_part: &str) -> Result<Self, Error> {
        Ok(Self {
            doc: numbering::load_part(pkg, doc_part)?,
            next: HashMap::new(),
        })
    }

    fn take_level(&mut self, num_id: u32, ilvl: u32) -> Result<numbering::PaintLevel, Error> {
        let root = self.doc.as_ref().map(|d| &d.root).ok_or_else(unsupported)?;
        let level = numbering::paint_level(root, num_id, ilvl).ok_or_else(unsupported)?;
        if level.has_lvl_override || level.has_extra {
            return Err(unsupported());
        }
        if ilvl != 0 {
            // Outline / deeper levels were not official-exported in this batch.
            return Err(unsupported());
        }
        match level.num_fmt.as_str() {
            "bullet" | "decimal" => {}
            _ => return Err(unsupported()),
        }
        match level.lvl_jc.as_str() {
            "" | "left" => {}
            _ => return Err(unsupported()),
        }
        if level.left_twip < 0 || level.hanging_twip < 0 {
            return Err(unsupported());
        }
        Ok(level)
    }
}

fn format_list_marker(num_fmt: &str, lvl_text: &str, n: u32) -> Result<String, Error> {
    match num_fmt {
        "bullet" => {
            // Official Export of the library's ilvl=0 bullet (lvlText U+F0B7,
            // Symbol) paints U+2022 in SymbolMT. Other bullet glyphs are not invented.
            if lvl_text == "\u{F0B7}" {
                Ok("\u{2022}".to_string())
            } else {
                Err(unsupported())
            }
        }
        "decimal" => {
            if lvl_text.contains("%2") || !lvl_text.contains("%1") {
                return Err(unsupported());
            }
            Ok(lvl_text.replace("%1", &n.to_string()))
        }
        _ => Err(unsupported()),
    }
}

fn apply_list_pack(
    numbering: &mut NumberingState,
    num_id: u32,
    ilvl: u32,
    indent: &mut i64,
    flow: &ParaFlow,
    body_fonts: &RunFonts,
) -> Result<ListMarker, Error> {
    if *indent != 0 || flow.indent_first_delta != 0 || flow.indent_right != 0 {
        // Merging a para w:ind with the numbering level indent was not measured.
        return Err(unsupported());
    }
    let level = numbering.take_level(num_id, ilvl)?;
    let n = *numbering.next.entry(num_id).or_insert(level.start);
    numbering.next.insert(num_id, n.saturating_add(1));
    let text = format_list_marker(&level.num_fmt, &level.lvl_text, n)?;
    let fonts = if let Some(name) = level.marker_ascii_font {
        RunFonts {
            ascii: name,
            east_asia: body_fonts.east_asia.clone(),
            cs: String::new(),
            cs_on: false,
        }
    } else {
        body_fonts.clone()
    };
    *indent = level.left_twip;
    Ok(ListMarker {
        text,
        fonts,
        hanging_twip: level.hanging_twip,
    })
}

fn place_list_marker(
    page: &mut Page,
    line: &PendingText,
    typo_left: i64,
    y: i64,
    content_w: i64,
) -> Result<(), Error> {
    let Some(marker) = line.list_marker.as_ref() else {
        return Ok(());
    };
    let left_twip = typo_left.saturating_sub(marker.hanging_twip);
    if left_twip < 0 {
        return Err(unsupported());
    }
    page.texts.push(TextLine {
        text: marker.text.clone(),
        sz: line.sz,
        left_twip,
        top_twip: y,
        body_w_twip: content_w,
        fonts: marker.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        char_spacing_twip: 0,
        w_scale_pct: 100,
        underline: UnderlineKind::None,
        strike: StrikeKind::None,

        outline: false,
        justify: JustifyPaint::None,
        justify_gap_twip: 0,
        justify_rem: 0,
        auto_space: AutoSpace::default(),
    });
    Ok(())
}

/// Official body/cell packing: each typo line is left/center/right
/// aligned independently inside its content box.
fn align_text_left(
    base_left: i64,
    content_w: i64,
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
    jc: Option<AlignPara>,
) -> Result<i64, Error> {
    match jc.unwrap_or(AlignPara::Left) {
        AlignPara::Left | AlignPara::Both | AlignPara::Distribute => Ok(base_left),
        AlignPara::Center | AlignPara::Right => {
            let text_w = typo_width_twip(text, sz, fonts, dpi, bold, italic)?;
            let extra = content_w.saturating_sub(text_w).max(0);
            Ok(match jc.unwrap_or(AlignPara::Left) {
                AlignPara::Center => base_left.saturating_add(extra / 2),
                AlignPara::Right => base_left.saturating_add(extra),
                AlignPara::Left | AlignPara::Both | AlignPara::Distribute => base_left,
            })
        }
    }
}

fn typo_width_mixed(text: &str, ascii: &Face, east: Option<&Face>) -> f64 {
    text.chars()
        .map(|ch| face_for_char(ch, ascii, east).typo_width(&ch.to_string()))
        .sum()
}

fn face_for_char<'a>(ch: char, ascii: &'a Face, east: Option<&'a Face>) -> &'a Face {
    if is_east_asia_char(ch) {
        east.unwrap_or(ascii)
    } else {
        ascii
    }
}

fn open_run_face(
    sz: u32,
    dpi: RenderDpi,
    name: &str,
    bold: bool,
    italic: bool,
) -> Result<Face, Error> {
    reject_theme_font(name)?;
    let pt = (sz as f32) / 2.0;
    let px = dpi.pt_to_px_font(f64::from(pt)) as f32;
    if italic {
        Face::open_cell_dpi(px, bold, true, name, dpi.get()).ok_or_else(unsupported)
    } else {
        Face::open_named(px, bold, name).ok_or_else(unsupported)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum TextAlign {
    #[default]
    None,
    Center,
    Top,
    Bottom,
}

#[derive(Clone)]
struct PendingText {
    text: String,
    sz: u32,
    super_script: bool,
    indent_twip: i64,
    before_twip: i64,
    after_twip: i64,
    fonts: RunFonts,
    line: LineSpacing,
    page_break_before: bool,
    keep_next: bool,
    keep_lines: bool,
    widow_control: bool,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
    jc: Option<AlignPara>,
    /// Official typo: w:bidi on packs a short unwrapped Latin run to the RTL start edge.
    bidi: bool,
    mirror_indents: bool,
    indent_first_delta: i64,
    indent_right: i64,
    shd_fill: Option<[u8; 3]>,
    pbdr: Option<ParaBorders>,
    tab_stop_twip: i64,
    char_spacing_twip: i64,
    has_no_break_hyphen: bool,
    has_soft_hyphen: bool,
    vert_align: VertAlign,
    w_scale_pct: u32,
    highlight: Option<[u8; 3]>,
    underline: UnderlineKind,
    strike: StrikeKind,
    em: EmKind,
    outline: bool,
    frame: Option<ParaFrame>,
    word_wrap_off: bool,
    auto_space: AutoSpace,
    contextual_spacing: bool,
    /// Official typo of textAlignment on this line. None is omitted or a no-op.
    text_align: TextAlign,
    para_style: Option<String>,
    list_marker: Option<ListMarker>,
    /// Official: a trailing type=column in a later run may use that
    /// break run's typo size (default 11 pt when the run has no rPr),
    /// not the preceding run's size, for the reserved typo line.
    trailing_column_empty_adv: Option<i64>,
}

/// OOXML `w:spacing/@w:line` + `@w:lineRule`。缺省 `auto/240` 与历史单倍行距相同。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineSpacing {
    Auto { two_hundred_fortieths: u32 },
    Exact(i64),
    AtLeast(i64),
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Auto {
            two_hundred_fortieths: 240,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParaFlow {
    before: i64,
    after: i64,
    line: LineSpacing,
    page_break_before: bool,
    keep_next: bool,
    keep_lines: bool,
    widow_control: bool,
    jc: Option<AlignPara>,
    /// Official typo: w:bidi on a short unwrapped Latin body para packs to the RTL start edge.
    bidi: bool,
    /// Official typo: short unwrapped left Hello — odd pages are typo-identical
    /// to the same left/right/firstLine without mirrorIndents; even pages swap
    /// left <-> right and keep firstLine.
    mirror_indents: bool,
    /// firstLine (positive) or -hanging. First typo line starts at left + this delta.
    indent_first_delta: i64,
    indent_right: i64,
    /// Official short unwrapped 11 pt Latin Hello is pixel-identical with these on or off.
    word_wrap_off: bool,
    auto_space: AutoSpace,
    ea_punct_present: bool,
    contextual_spacing: bool,
    adjust_right_ind: bool,
    /// Official typo: textAlignment auto/baseline are no-ops.
    /// center/top/bottom are no-ops on auto/240, auto/480, and atLeast/480;
    /// on exact line spacing they shift the typo baseline (default 11 pt).
    text_align: TextAlign,
    /// textDirection tbRl. Official short unwrapped Latin Hello was a no-op.
    text_dir_tbrl: bool,
    /// Paragraph shd val=clear with an RGB fill, painted on typo line boxes.
    shd_fill: Option<[u8; 3]>,
    /// Non-nil val=single pBdr on top/left/bottom/right. None is omitted or all-nil.
    pbdr: Option<ParaBorders>,
    /// Positioned `w:framePr` wrap. None is omitted or dropCap=none only (a no-op).
    frame: Option<ParaFrame>,
    /// numId from numPr; 0 means unbind. None means no numbering.
    num_id: Option<u32>,
    ilvl: u32,
}

impl Default for ParaFlow {
    fn default() -> Self {
        Self {
            before: 0,
            after: 0,
            line: LineSpacing::default(),
            page_break_before: false,
            keep_next: false,
            keep_lines: false,
            widow_control: true,
            jc: None,
            bidi: false,
            mirror_indents: false,
            indent_first_delta: 0,
            indent_right: 0,
            word_wrap_off: false,
            auto_space: AutoSpace::default(),
            ea_punct_present: false,
            contextual_spacing: false,
            adjust_right_ind: false,
            text_align: TextAlign::None,
            text_dir_tbrl: false,
            shd_fill: None,
            pbdr: None,
            frame: None,
            num_id: None,
            ilvl: 0,
        }
    }
}

#[derive(Clone)]
enum StoryPara {
    Empty(ParaFlow),
    Text(PendingText),
    Image(PendingImage),
    Mixed(PendingMixed),
    Table(PendingTable),
}

struct StoryItem {
    para: StoryPara,
    floats: Vec<PendingFloat>,
    bookmark_names: Vec<String>,
    bookmark_texts: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FloatWrap {
    Square,
    TopAndBottom,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WrapSide {
    Both,
    Left,
    Right,
    Largest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HFrom {
    Page,
    Margin,
    Character,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VFrom {
    Page,
    Margin,
    Paragraph,
    Line,
}

#[derive(Clone, Copy)]
enum FloatPrecede {
    Simple {
        full_twip: i64,
        origin_twip: i64,
        line_sz: u32,
    },
    Complex,
}

/// Official typo: when precede typo wraps in the body width, the character
/// origin is the last-character typo origin of that first-pass wrap. The
/// float is then placed at that point; text wrap around the float does not
/// move the origin. Mixed fonts/sizes are unmeasured.
struct FloatPrecedeWrap {
    text: String,
    sz: u32,
    fonts: RunFonts,
    bold: bool,
    italic: bool,
}

enum FloatPosH {
    Offset { from: HFrom, emu: i64 },
    Align { from: HFrom, align: AlignH },
}

enum FloatPosV {
    Offset { from: VFrom, emu: i64 },
    Align { from: VFrom, align: AlignV },
}

enum AlignH {
    Left,
    Center,
    Right,
}

enum AlignV {
    Top,
    Center,
    Bottom,
}

struct PendingFloat {
    cx_emu: i64,
    cy_emu: i64,
    width_px: u32,
    height_px: u32,
    rgba: Vec<u8>,
    wrap: FloatWrap,
    side: WrapSide,
    dist_t: i64,
    dist_b: i64,
    dist_l: i64,
    dist_r: i64,
    behind: bool,
    watermark: bool,
    layout_in_cell: bool,
    pos_h: FloatPosH,
    pos_v: FloatPosV,
    precede: FloatPrecede,
    /// Same-style precede typo used to wrap the character origin when it
    /// does not fit on one line. Mixed-style precede stays None and NI.
    precede_wrap: Option<FloatPrecedeWrap>,
    /// Page or column breaks in the same paragraph that precede this anchor.
    breaks_before: u32,
    /// 0..=21600 wrapPolygon vertices, or None for a rectangular square wrap.
    polygon: Option<Vec<(i64, i64)>>,
}

struct WrapBox {
    page: usize,
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
    dist_t: i64,
    dist_b: i64,
    dist_l: i64,
    dist_r: i64,
    mode: FloatWrap,
    side: WrapSide,
    polygon: Option<Vec<(i64, i64)>>,
}

enum DrawnPic {
    Inline {
        cx_emu: i64,
        cy_emu: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Float(PendingFloat),
}

#[derive(Clone)]
enum InlinePart {
    Text {
        text: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
        super_script: bool,
        line_sz: u32,
        char_spacing_twip: i64,
        has_no_break_hyphen: bool,
        has_soft_hyphen: bool,
        vert_align: VertAlign,
        w_scale_pct: u32,
        highlight: Option<[u8; 3]>,
        underline: UnderlineKind,
        strike: StrikeKind,
        em: EmKind,
        outline: bool,
    },
    NoteRef {
        kind: super::para::NoteKind,
        id: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
    },
    Field {
        instr: String,
        cached: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        color_set: bool,
        bold: bool,
        bold_set: bool,
        italic: bool,
        italic_set: bool,
        sz_set: bool,
        fonts_set: bool,
    },
    Image {
        cx_emu: i64,
        cy_emu: i64,
        width_px: u32,
        height_px: u32,
        rgba: Vec<u8>,
    },
    Math {
        nodes: Vec<super::math_expr::MathNode>,
        display: bool,
        jc: Option<AlignPara>,
        sz: u32,
    },
    Ruby {
        spec: super::ruby_paint::RubySpec,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
    CommentStart {
        id: String,
    },
    CommentEnd {
        id: String,
    },
    CommentRef {
        id: String,
    },
    Control {
        text: String,
        sz: u32,
        fonts: RunFonts,
        color: [u8; 3],
        bold: bool,
        italic: bool,
    },
}

#[derive(Clone)]
struct PendingMixed {
    parts: Vec<InlinePart>,
    indent_twip: i64,
    before_twip: i64,
    after_twip: i64,
    line: LineSpacing,
    page_break_before: bool,
    keep_next: bool,
    keep_lines: bool,
    widow_control: bool,
    word_wrap_off: bool,
    auto_space: AutoSpace,
    contextual_spacing: bool,
    shd_fill: Option<[u8; 3]>,
}

#[derive(Clone)]
struct PendingTable {
    indent_twip: i64,
    /// tblW type=pct in fiftieths of a percent (5000 = 100% of content width).
    width_pct: Option<i64>,
    jc: Option<AlignPara>,
    col_widths: Vec<i64>,
    margin_top: i64,
    margin_left: i64,
    margin_bottom: i64,
    margin_right: i64,
    rows: Vec<PendingRowBuild>,
    fills: Vec<(usize, usize, usize, usize, [u8; 3])>,
    borders: BorderSet,
    merges: Vec<MergeRect>,
    cell_borders: Vec<Vec<Option<CellBorderSides>>>,
}

#[derive(Clone, Copy)]
enum RowHeight {
    Auto,
    AtLeast(i64),
    Exact(i64),
}

#[derive(Clone)]
enum CellPara {
    Empty(ParaFlow),
    Text(PendingText),
    Image(PendingImage),
    InCellFloat { flow: ParaFlow, img: PendingImage },
    Mixed(PendingMixed),
    Table(Box<PendingTable>),
}

#[derive(Clone)]
struct PendingImage {
    indent_twip: i64,
    before_twip: i64,
    after_twip: i64,
    page_break_before: bool,
    keep_next: bool,
    contextual_spacing: bool,
    cx_emu: i64,
    cy_emu: i64,
    width_px: u32,
    height_px: u32,
    rgba: Vec<u8>,
}

fn body_sections<'a>(
    pkg: &Package,
    doc_part: &str,
    body: &'a Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<Vec<(Vec<StoryItem>, &'a Element)>, Error> {
    let mut numbering = NumberingState::load(pkg, doc_part)?;
    let mut sections: Vec<(Vec<StoryItem>, &'a Element)> = Vec::new();
    let mut current: Vec<StoryItem> = Vec::new();
    let mut final_sect: Option<&'a Element> = None;
    let mut work: Vec<&'a Element> = body.element_children().collect();
    let mut i = 0;
    while i < work.len() {
        if let Some(flat) = unwrap_block_markup(work[i])? {
            work.splice(i..=i, flat);
            continue;
        }
        i += 1;
    }
    let children = work;
    for (index, child) in children.iter().copied().enumerate() {
        match child.local_name() {
            "p" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                current.push(paragraph_kind(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    None,
                    Some(&mut numbering),
                )?);
                if let Some(sect) = para_sect_pr(child) {
                    sections.push((std::mem::take(&mut current), sect));
                }
            }
            "tbl" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                current.push(StoryItem {
                    para: StoryPara::Table(parse_plain_table(
                        pkg, doc_part, child, dpi, defaults, 0,
                    )?),
                    floats: Vec::new(),
                    bookmark_names: Vec::new(),
                    bookmark_texts: Vec::new(),
                });
            }
            "sdt" => {
                if final_sect.is_some() {
                    return Err(unsupported());
                }
                if sdt_contains_sect_pr(child) {
                    return Err(unsupported());
                }
                push_block_sdt(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    &mut current,
                    &mut numbering,
                )?;
            }
            "sectPr" => {
                if final_sect.is_some() || index + 1 != children.len() {
                    return Err(unsupported());
                }
                final_sect = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    let last = final_sect.ok_or_else(unsupported)?;
    sections.push((current, last));
    if sections.is_empty() {
        return Err(unsupported());
    }
    reject_unmeasured_body_contextual(&sections)?;
    Ok(sections)
}

fn para_sect_pr(p: &Element) -> Option<&Element> {
    p.child_by_local("pPr")?.child_by_local("sectPr")
}

fn sdt_contains_sect_pr(el: &Element) -> bool {
    if el.local_name() == "sectPr" {
        return true;
    }
    el.element_children().any(sdt_contains_sect_pr)
}

/// Official Export of a trailing type=column in a later run reserves
/// one typo line using that break run's size (default 11 pt when the
/// run has no rPr), not the preceding run's size. Only a final part
/// whose text is exactly a column break, after plain text with no
/// other breaks or tabs, was official-exported.
fn trailing_column_break_run_adv(
    parts: &[InlinePart],
    line: LineSpacing,
) -> Result<Option<i64>, Error> {
    if parts.len() < 2 {
        return Ok(None);
    }
    let Some(InlinePart::Text {
        text, line_sz, em, ..
    }) = parts.last()
    else {
        return Ok(None);
    };
    if text.as_str() != "\u{0e}" || *em != EmKind::None {
        return Ok(None);
    }
    for part in &parts[..parts.len() - 1] {
        match part {
            InlinePart::Text { text, .. } => {
                if text.contains('\n')
                    || text.contains('\t')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(
        line_advance_spaced(*line_sz, line)?.saturating_add(em_dot_extra_twip(*line_sz, *em)),
    ))
}

fn apply_trailing_column_pending(
    line: &PendingText,
    n_cols: i64,
    pending_column_break: &mut bool,
    pending_column_empty_adv: &mut i64,
) -> Result<(), Error> {
    let Some(adv) = line.trailing_column_empty_adv else {
        return Ok(());
    };
    if n_cols > 1 {
        // Trailing type=column in a multi-column section was not official-exported.
        return Err(unsupported());
    }
    *pending_column_break = true;
    *pending_column_empty_adv = adv;
    Ok(())
}

fn paragraph_kind(
    pkg: &Package,
    doc_part: &str,
    p: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    field_ctx: Option<&FieldCtx>,
    numbering: Option<&mut NumberingState>,
) -> Result<StoryItem, Error> {
    let mut local_numbering;
    let numbering = if let Some(state) = numbering {
        state
    } else {
        local_numbering = NumberingState::load(pkg, doc_part)?;
        &mut local_numbering
    };
    let mut indent = 0i64;
    let mut flow = ParaFlow::default();
    let mut style_run = StyleRunDefaults::default();
    let mut para_style = None;
    if let Some(ppr) = p.child_by_local("pPr") {
        if let Some(style_id) = ppr_style_id(ppr) {
            para_style = Some(style_id.clone());
            if style_id != "Normal" {
                apply_para_style(
                    pkg,
                    doc_part,
                    &style_id,
                    &mut indent,
                    &mut flow,
                    &mut style_run,
                )?;
            }
        }
    }
    let mut runs: Vec<&Element> = Vec::new();
    let mut simples: Vec<&Element> = Vec::new();
    let mut has_math = false;
    let mut has_ruby = false;
    let mut has_comment = false;
    let mut has_sdt = false;
    let mut pending: Vec<&Element> = p.element_children().collect();
    let mut i = 0;
    while i < pending.len() {
        let child = pending[i];
        if let Some(inners) = unwrap_inline_markup(child)? {
            pending.splice(i..=i, inners);
            continue;
        }
        i += 1;
        match child.local_name() {
            "pPr" => {
                parse_plain_ppr(child, &mut indent, &mut flow, Some((pkg, doc_part)))?;
            }
            "r" => runs.push(child),
            "fldSimple" => simples.push(child),
            "oMath" | "oMathPara" => has_math = true,
            "ruby" => has_ruby = true,
            "commentRangeStart" | "commentRangeEnd" => has_comment = true,
            "sdt" => has_sdt = true,
            "bookmarkStart" | "bookmarkEnd" => ignore_bookmark(child)?,
            "moveFromRangeStart" | "moveFromRangeEnd" | "moveToRangeStart" | "moveToRangeEnd" => {
                ignore_move_range(child)?;
            }
            "customXmlInsRangeStart"
            | "customXmlInsRangeEnd"
            | "customXmlDelRangeStart"
            | "customXmlDelRangeEnd"
            | "customXmlMoveFromRangeStart"
            | "customXmlMoveFromRangeEnd"
            | "customXmlMoveToRangeStart"
            | "customXmlMoveToRangeEnd" => {
                ignore_custom_xml_range(child)?;
            }
            "proofErr" => ignore_proof_err(child)?,
            _ => return Err(unsupported()),
        }
    }
    if runs.is_empty() && simples.is_empty() && !has_math && !has_ruby && !has_comment && !has_sdt {
        if p.children.iter().any(|node| match node {
            Node::Element(_) => false,
            Node::Text(text) => !text.trim().is_empty(),
            Node::Raw(_) => false,
        }) {
            return Err(unsupported());
        }
        reject_unmeasured_ppr_noops(&flow, &[], indent)?;
        if flow.frame.is_some() {
            // Official empty framed paragraphs were not measured.
            return Err(unsupported());
        }
        return attach_para_bookmarks(
            StoryItem {
                para: StoryPara::Empty(flow),
                floats: Vec::new(),
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    let mut parts: Vec<InlinePart> = Vec::new();
    let mut floats: Vec<PendingFloat> = Vec::new();
    push_para_parts_with_fields(
        pkg,
        doc_part,
        p,
        dpi,
        defaults,
        &style_run,
        field_ctx,
        &mut parts,
        &mut floats,
    )?;
    merge_adjacent_plain_text(&mut parts);
    let mut trailing_column_empty_adv = None;
    if let Some(adv) = trailing_column_break_run_adv(&parts, flow.line)? {
        // Official mixed-sz evidence is a single preceding Text run
        // plus a later column-break run. Leave other pre-break mixes NI.
        if parts.len() != 2 || !matches!(&parts[0], InlinePart::Text { .. }) {
            return Err(unsupported());
        }
        parts.pop();
        trailing_column_empty_adv = Some(adv);
    }
    if parts.len() != 1
        && parts.iter().any(|part| {
            matches!(
                part,
                InlinePart::Text { text, .. }
                    if text.contains('\n') || text.contains('\t') || text.contains('\u{0c}') || text.contains('\u{0e}')
            )
        })
    {
        // Mixed-run packing around a manual break, tab, or page break
        // was not official-exported.
        return Err(unsupported());
    }
    parts.retain(|part| match part {
        InlinePart::Text { text, .. } => !text.is_empty(),
        InlinePart::Field { .. }
        | InlinePart::NoteRef { .. }
        | InlinePart::Image { .. }
        | InlinePart::Math { .. }
        | InlinePart::Ruby { .. }
        | InlinePart::CommentStart { .. }
        | InlinePart::CommentEnd { .. }
        | InlinePart::CommentRef { .. }
        | InlinePart::Control { .. } => true,
    });
    reject_unmeasured_ppr_noops(&flow, &parts, indent)?;
    if parts.is_empty() {
        if flow.num_id.filter(|&id| id > 0).is_some() {
            return Err(unsupported());
        }
        if flow.frame.is_some() {
            return Err(unsupported());
        }
        return attach_para_bookmarks(
            StoryItem {
                para: StoryPara::Empty(flow),
                floats,
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    if parts.len() == 1
        && !parts.iter().any(|p| {
            matches!(
                p,
                InlinePart::Field { .. }
                    | InlinePart::NoteRef { .. }
                    | InlinePart::Math { .. }
                    | InlinePart::Ruby { .. }
                    | InlinePart::CommentStart { .. }
                    | InlinePart::CommentEnd { .. }
                    | InlinePart::CommentRef { .. }
                    | InlinePart::Control { .. }
            )
        })
        && !matches!(
            parts.first(),
            Some(InlinePart::Text { vert_align, .. }) if *vert_align == VertAlign::SameBaseline
        )
    {
        if (flow.indent_first_delta != 0 || flow.indent_right != 0)
            && !matches!(
                parts.first(),
                Some(InlinePart::Text { .. }) if parts.len() == 1
            )
        {
            // Official first/hanging/right packing is measured for plain text
            // paragraphs. Do not invent it on mixed/image/table-like runs.
            return Err(unsupported());
        }
        if let Some(InlinePart::Text { text, .. }) = parts.first() {
            let has_tab = text.contains('\t');
            let has_page = text.contains('\u{0c}') || text.contains('\u{0e}');
            let has_br = text.contains('\n');
            if has_tab && (has_page || has_br || flow.indent_right != 0) {
                return Err(unsupported());
            }
            if has_tab {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
            }
            if has_page {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
            }
        }
        if let Some(InlinePart::Text {
            char_spacing_twip,
            has_no_break_hyphen,
            has_soft_hyphen,
            vert_align,
            w_scale_pct,
            text,
            ..
        }) = parts.first()
        {
            if *char_spacing_twip != 0
                || *has_no_break_hyphen
                || *has_soft_hyphen
                || *vert_align != VertAlign::Baseline
                || *w_scale_pct != 100
            {
                match flow.jc {
                    None | Some(AlignPara::Left) => {}
                    _ => return Err(unsupported()),
                }
                if flow.indent_right != 0
                    || text.contains('\t')
                    || text.contains('\n')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Err(unsupported());
                }
            }
        }
        let mut list_marker = None;
        if flow.num_id.filter(|&id| id > 0).is_some() {
            if !floats.is_empty() {
                // Numbering plus float wrap was not official-exported.
                return Err(unsupported());
            }
            match flow.jc {
                None | Some(AlignPara::Left) => {}
                _ => return Err(unsupported()),
            }
            if !matches!(parts.first(), Some(InlinePart::Text { .. })) {
                return Err(unsupported());
            }
        }
        let para = match parts.pop().ok_or_else(unsupported)? {
            InlinePart::Text {
                text,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
                char_spacing_twip,
                has_no_break_hyphen,
                has_soft_hyphen,
                line_sz,
                vert_align,
                w_scale_pct,
                highlight,
                underline,
                strike,
                em,
                outline,
                ..
            } => {
                if (em != EmKind::None || outline || fonts.cs_on) && !floats.is_empty() {
                    // Official em=dot, outline, or w:cs plus float wrap was not measured.
                    return Err(unsupported());
                }
                if fonts.cs_on && flow.frame.is_some() {
                    // Official w:cs plus a paragraph frame was not measured.
                    return Err(unsupported());
                }
                if flow.frame.is_some()
                    && (em != EmKind::None
                        || outline
                        || !floats.is_empty()
                        || highlight.is_some()
                        || underline != UnderlineKind::None
                        || strike != StrikeKind::None
                        || w_scale_pct != 100
                        || char_spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || flow.shd_fill.is_some()
                        || flow.pbdr.is_some()
                        || flow.indent_first_delta != 0
                        || flow.indent_right != 0
                        || indent != 0)
                {
                    // Official framePr wrap was measured on a plain left-aligned run only.
                    return Err(unsupported());
                }
                if let Some(num_id) = flow.num_id.filter(|&id| id > 0) {
                    list_marker = Some(apply_list_pack(
                        numbering,
                        num_id,
                        flow.ilvl,
                        &mut indent,
                        &flow,
                        &fonts,
                    )?);
                    if em != EmKind::None || outline || fonts.cs_on {
                        // Official em=dot, outline, or w:cs plus numbering was not measured.
                        return Err(unsupported());
                    }
                }
                StoryPara::Text(PendingText {
                    text,
                    sz: line_sz,
                    indent_twip: indent,
                    before_twip: flow.before,
                    after_twip: flow.after,
                    fonts,
                    line: flow.line,
                    page_break_before: flow.page_break_before,
                    keep_next: flow.keep_next,
                    keep_lines: flow.keep_lines,
                    widow_control: flow.widow_control,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    jc: flow.jc,
                    bidi: flow.bidi,
                    mirror_indents: flow.mirror_indents,
                    indent_first_delta: flow.indent_first_delta,
                    indent_right: flow.indent_right,
                    shd_fill: flow.shd_fill,
                    pbdr: flow.pbdr,
                    frame: flow.frame,
                    tab_stop_twip: parse_default_tab_stop(pkg, doc_part)?,
                    super_script: false,
                    char_spacing_twip,
                    has_no_break_hyphen,
                    has_soft_hyphen,
                    vert_align,
                    w_scale_pct,
                    highlight,
                    underline,
                    strike,
                    em,
                    outline,
                    word_wrap_off: flow.word_wrap_off,
                    auto_space: flow.auto_space,
                    contextual_spacing: flow.contextual_spacing,
                    text_align: flow.text_align,
                    para_style,
                    list_marker,
                    trailing_column_empty_adv,
                })
            }
            InlinePart::Image {
                cx_emu,
                cy_emu,
                width_px,
                height_px,
                rgba,
            } => {
                if flow.frame.is_some() {
                    return Err(unsupported());
                }
                StoryPara::Image(PendingImage {
                    indent_twip: indent,
                    before_twip: flow.before,
                    after_twip: flow.after,
                    page_break_before: flow.page_break_before,
                    keep_next: flow.keep_next,
                    contextual_spacing: flow.contextual_spacing,
                    cx_emu,
                    cy_emu,
                    width_px,
                    height_px,
                    rgba,
                })
            }
            InlinePart::Field { .. }
            | InlinePart::NoteRef { .. }
            | InlinePart::Math { .. }
            | InlinePart::Ruby { .. }
            | InlinePart::CommentStart { .. }
            | InlinePart::CommentEnd { .. }
            | InlinePart::CommentRef { .. }
            | InlinePart::Control { .. } => return Err(unsupported()),
        };
        return attach_para_bookmarks(
            StoryItem {
                para,
                floats,
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            },
            p,
        );
    }
    if flow.num_id.filter(|&id| id > 0).is_some() {
        // Mixed-run numbering was not official-exported.
        return Err(unsupported());
    }
    if flow.indent_first_delta != 0 || flow.indent_right != 0 {
        return Err(unsupported());
    }
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                has_no_break_hyphen,
                has_soft_hyphen,
                ..
            } if *has_no_break_hyphen || *has_soft_hyphen
        )
    }) {
        // Mixed-run packing around hyphen marks was not official-exported.
        return Err(unsupported());
    }
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                char_spacing_twip,
                w_scale_pct,
                highlight,
                underline,
                strike,
                ..
            } if *char_spacing_twip != 0
                || *w_scale_pct != 100
                || highlight.is_some()
                || *underline != UnderlineKind::None
                || *strike != StrikeKind::None
        )
    }) {
        // Official Export paints a short non-wrapping left mixed line of
        // w:w, spacing (including negative), wave/single underline, strike, and highlight.
        match flow.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if !floats.is_empty() {
            return Err(unsupported());
        }
        if parts.iter().any(|part| {
            !matches!(part, InlinePart::Text { .. })
                || matches!(
                    part,
                    InlinePart::Text { text, .. }
                        if text.contains('\t')
                            || text.contains('\n')
                            || text.contains('\u{0c}')
                            || text.contains('\u{0e}')
                )
        }) {
            return Err(unsupported());
        }
    }
    let has_vert = parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                vert_align,
                ..
            } if *vert_align != VertAlign::Baseline
        )
    });
    if parts.iter().any(|part| {
        matches!(
            part,
            InlinePart::Text {
                w_scale_pct,
                char_spacing_twip,
                ..
            } if *w_scale_pct != 100 && *char_spacing_twip != 0
        )
    }) {
        // Same-run w:w plus spacing was not official-exported.
        return Err(unsupported());
    }
    if has_vert {
        match flow.jc {
            None | Some(AlignPara::Left) => {}
            _ => return Err(unsupported()),
        }
        if parts
            .iter()
            .any(|part| !matches!(part, InlinePart::Text { .. }))
            || parts.iter().any(|part| {
                matches!(
                    part,
                    InlinePart::Text { text, .. }
                        if text.contains('\t')
                            || text.contains('\n')
                            || text.contains('\u{0c}')
                            || text.contains('\u{0e}')
                )
            })
        {
            return Err(unsupported());
        }
    }
    if matches!(flow.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        // Official both/distribute packing was measured on a single plain run.
        return Err(unsupported());
    }
    if flow.pbdr.is_some() {
        // Official pBdr packing was measured on a single plain run.
        return Err(unsupported());
    }
    if flow.frame.is_some() {
        // Official framePr wrap was measured on a single plain run.
        return Err(unsupported());
    }
    attach_para_bookmarks(
        StoryItem {
            para: StoryPara::Mixed(PendingMixed {
                parts,
                indent_twip: indent,
                before_twip: flow.before,
                after_twip: flow.after,
                line: flow.line,
                page_break_before: flow.page_break_before,
                keep_next: flow.keep_next,
                keep_lines: flow.keep_lines,
                widow_control: flow.widow_control,
                word_wrap_off: flow.word_wrap_off,
                auto_space: flow.auto_space,
                contextual_spacing: flow.contextual_spacing,
                shd_fill: flow.shd_fill,
            }),
            floats,
            bookmark_names: Vec::new(),
            bookmark_texts: Vec::new(),
        },
        p,
    )
}

struct FieldCtx {
    page_no: i64,
    num_pages: i64,
    section_pages: i64,
    bookmark_pages: std::collections::HashMap<String, i64>,
    bookmark_texts: std::collections::HashMap<String, String>,
    bookmarks_ready: bool,
}

fn field_ctx_at(
    pages: &[Page],
    page_start: i64,
    num_pages: i64,
    section_pages: i64,
    bookmark_pages: &std::collections::HashMap<String, i64>,
    bookmark_texts: &std::collections::HashMap<String, String>,
    bookmarks_ready: bool,
) -> Result<FieldCtx, Error> {
    let index = i64::try_from(current_page(pages)).map_err(|_| unsupported())?;
    Ok(FieldCtx {
        page_no: page_start.saturating_add(index),
        num_pages,
        section_pages,
        bookmark_pages: bookmark_pages.clone(),
        bookmark_texts: bookmark_texts.clone(),
        bookmarks_ready,
    })
}

fn parts_have_fields(parts: &[InlinePart]) -> bool {
    parts
        .iter()
        .any(|part| matches!(part, InlinePart::Field { .. }))
}

fn parts_have_toc(parts: &[InlinePart]) -> bool {
    parts.iter().any(|part| match part {
        InlinePart::Field { instr, .. } => field_instr_name(instr)
            .map(|name| name == "TOC")
            .unwrap_or(false),
        _ => false,
    })
}

fn cell_para_has_fields(para: &CellPara) -> bool {
    match para {
        CellPara::Mixed(mixed) => parts_have_fields(&mixed.parts),
        CellPara::Table(table) => table.rows.iter().any(|row| {
            row.cells
                .iter()
                .any(|cell| cell.paras.iter().any(cell_para_has_fields))
        }),
        CellPara::Empty(_)
        | CellPara::Text(_)
        | CellPara::Image(_)
        | CellPara::InCellFloat { .. } => false,
    }
}

fn para_has_fields(para: &StoryPara) -> bool {
    match para {
        StoryPara::Mixed(mixed) => parts_have_fields(&mixed.parts),
        StoryPara::Table(table) => table.rows.iter().any(|row| {
            row.cells
                .iter()
                .any(|cell| cell.paras.iter().any(cell_para_has_fields))
        }),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => false,
    }
}

fn story_has_fields(story: &[StoryItem]) -> bool {
    story.iter().any(|item| para_has_fields(&item.para))
}

const NOTE_BODY_SZ: u32 = 20;
const SEP_WIDTH_TWIP: i64 = 2880;
const SEP_THICKNESS_TWIP: i64 = 15;
const SEP_GAP_BEFORE_TWIP: i64 = 120;
const SEP_GAP_AFTER_TWIP: i64 = 60;

fn super_sz(sz: u32) -> u32 {
    // Official typo: script size is floor(body_sz * 66 / 100) half-points, not
    // floor(2/3). Measured vs plain glyphs: 18 pt scripts match 11.5 pt (23 hp),
    // not 12 pt (floor(36*2/3)=24); 28 pt scripts match 18 pt (36 hp), not 18.5
    // (floor(56*2/3)=37). At 11 pt both formulas yield 14 hp (7 pt).
    (sz * 66 / 100).max(8)
}

/// Official default 11 pt: superscript baseline is raised 4 pt, subscript lowered 1 pt.
const VERT_ALIGN_SUPER_RAISE_TWIP: i64 = 80;
const VERT_ALIGN_SUB_LOWER_TWIP: i64 = 20;
/// Official default 11 pt: small-caps lowercase is 9 pt (18 half-points).
const SMALL_CAPS_SZ: u32 = 18;

/// Official ExportAsFixedFormat: lowercase small-caps paints as uppercase at
/// round(run_sz * 4/5) half-points on the run typo baseline. Uppercase ASCII
/// and spaces stay run_sz. Measured at 11/14/15/16/18/20 pt (22→18, 28→22,
/// 30→24, 32→26, 36→29, 40→32). 4*run_sz is never a halfway tie.
fn small_caps_reduced_sz(run_sz: u32) -> Result<u32, Error> {
    if run_sz == 0 {
        return Err(unsupported());
    }
    if run_sz == DEFAULT_SZ {
        return Ok(SMALL_CAPS_SZ);
    }
    let reduced = ((4u64 * u64::from(run_sz) + 2) / 5) as u32;
    if reduced == 0 {
        return Err(unsupported());
    }
    Ok(reduced)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VertAlign {
    Baseline,
    Super,
    Sub,
    /// Shrunk small-caps glyphs keep the body typo baseline (no 80/20 twip shift).
    SameBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnderlineKind {
    None,
    Wave,
    Single,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrikeKind {
    None,
    Single,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmKind {
    None,
    Dot,
    Comma,
    Circle,
    UnderDot,
}

/// Official ExportAsFixedFormat typo baseline shift for superscript/subscript,
/// in twips (raise, lower). Measured at 11/14/15/16/18/20/22/28 pt. The y-offset
/// is not a single linear rule, so unmeasured body sizes stay NI. Values are
/// 10-twip steps matching the already-landed 11 pt 80/20 packing; official PDF
/// origins sit within 1 twip of these (sub-pixel at 96 dpi).
fn vert_align_script_shift_twip(body_sz: u32, align: VertAlign) -> Result<i64, Error> {
    let (raise, lower) = match body_sz {
        22 => (VERT_ALIGN_SUPER_RAISE_TWIP, VERT_ALIGN_SUB_LOWER_TWIP),
        28 => (100, 20),
        30 => (110, 30),
        32 => (100, 30),
        36 => (120, 40),
        40 => (130, 40),
        44 => (140, 40),
        56 => (190, 50),
        _ => return Err(unsupported()),
    };
    match align {
        VertAlign::Super => Ok(-raise),
        VertAlign::Sub => Ok(lower),
        VertAlign::Baseline | VertAlign::SameBaseline => Ok(0),
    }
}

fn vert_align_top_twip(
    body_top_twip: i64,
    body_sz: u32,
    paint_sz: u32,
    align: VertAlign,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<i64, Error> {
    let shift = match align {
        VertAlign::Baseline => return Ok(body_top_twip),
        VertAlign::Super | VertAlign::Sub => vert_align_script_shift_twip(body_sz, align)?,
        VertAlign::SameBaseline => 0,
    };
    if align == VertAlign::SameBaseline {
        // Official typo ascent match at the run baseline; measured with the
        // reduced small-caps size, not only the 11 pt → 9 pt pair.
        if paint_sz != small_caps_reduced_sz(body_sz)? {
            return Err(unsupported());
        }
    }
    let body = open_run_face(body_sz, dpi, &fonts.ascii, bold, italic)?;
    let script = open_run_face(paint_sz, dpi, &fonts.ascii, bold, italic)?;
    let dpi_f = dpi.get();
    let body_top_px = body_top_twip as f64 * dpi_f / 1440.0;
    let top_px = body_top_px + body.typo_ascent_px() - script.typo_ascent_px()
        + (shift as f64) * dpi_f / 1440.0;
    Ok((top_px * 1440.0 / dpi_f).round() as i64)
}

fn para_note_refs(para: &StoryPara) -> Vec<(super::para::NoteKind, String)> {
    match para {
        StoryPara::Mixed(mixed) => parts_note_refs(&mixed.parts),
        StoryPara::Table(table) => table_note_refs(table),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => Vec::new(),
    }
}

fn parts_note_refs(parts: &[InlinePart]) -> Vec<(super::para::NoteKind, String)> {
    parts
        .iter()
        .filter_map(|part| match part {
            InlinePart::NoteRef { kind, id, .. } => Some((*kind, id.clone())),
            _ => None,
        })
        .collect()
}

fn cell_para_note_refs(para: &CellPara) -> Vec<(super::para::NoteKind, String)> {
    match para {
        CellPara::Mixed(mixed) => parts_note_refs(&mixed.parts),
        CellPara::Table(table) => table_note_refs(table),
        CellPara::Empty(_)
        | CellPara::Text(_)
        | CellPara::Image(_)
        | CellPara::InCellFloat { .. } => Vec::new(),
    }
}

fn table_note_refs(table: &PendingTable) -> Vec<(super::para::NoteKind, String)> {
    table
        .rows
        .iter()
        .flat_map(|row| {
            row.cells
                .iter()
                .flat_map(|cell| cell.paras.iter().flat_map(cell_para_note_refs))
        })
        .collect()
}

fn story_note_refs(story: &[StoryItem]) -> Vec<(super::para::NoteKind, String)> {
    story
        .iter()
        .flat_map(|item| para_note_refs(&item.para))
        .collect()
}

#[derive(Default)]
struct NoteDef {
    paras: Vec<StoryItem>,
}

#[derive(Default)]
struct NotePlan {
    footnotes: std::collections::BTreeMap<String, NoteDef>,
    endnotes: std::collections::BTreeMap<String, NoteDef>,
    fn_numbers: std::collections::BTreeMap<String, u32>,
    en_numbers: std::collections::BTreeMap<String, u32>,
    fn_fmt: String,
    en_fmt: String,
}

fn note_number(plan: &NotePlan, kind: super::para::NoteKind, id: &str) -> Option<u32> {
    match kind {
        super::para::NoteKind::Footnote => plan.fn_numbers.get(id).copied(),
        super::para::NoteKind::Endnote => plan.en_numbers.get(id).copied(),
    }
}

fn note_fmt(plan: &NotePlan, kind: super::para::NoteKind) -> &str {
    let fmt = match kind {
        super::para::NoteKind::Footnote => plan.fn_fmt.as_str(),
        super::para::NoteKind::Endnote => plan.en_fmt.as_str(),
    };
    if fmt.is_empty() {
        "decimal"
    } else {
        fmt
    }
}

fn note_fmt_is_supported(fmt: &str) -> bool {
    matches!(
        fmt,
        "decimal" | "lowerRoman" | "upperRoman" | "lowerLetter" | "upperLetter" | "chicago"
    )
}

fn format_note_number(n: u32, fmt: &str) -> Result<String, Error> {
    match fmt {
        "decimal" => Ok(n.to_string()),
        "lowerRoman" => to_roman(n, false).ok_or_else(unsupported),
        "upperRoman" => to_roman(n, true).ok_or_else(unsupported),
        "lowerLetter" => to_letters(n, false).ok_or_else(unsupported),
        "upperLetter" => to_letters(n, true).ok_or_else(unsupported),
        "chicago" => chicago_mark(n).ok_or_else(unsupported),
        _ => Err(unsupported()),
    }
}

/// Classic subtractive Roman (i, iv, ix, xl). `n == 0` is unsupported.
fn to_roman(mut n: u32, upper: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    const PAIRS: &[(u32, &str)] = &[
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut s = String::new();
    for &(v, r) in PAIRS {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    if upper {
        Some(s.to_ascii_uppercase())
    } else {
        Some(s)
    }
}

/// Official Word footnote letters: a-z, then aa-zz, then aaa-zzz.
fn to_letters(n: u32, upper: bool) -> Option<String> {
    if n == 0 {
        return None;
    }
    let remaining = u64::from(n);
    let mut width = 1u32;
    let mut first = 1u64;
    loop {
        let count = 26u64;
        let last = first + count - 1;
        if remaining <= last {
            let idx = (remaining - first) as u8;
            let ch = if upper { b'A' + idx } else { b'a' + idx };
            return Some(std::iter::repeat_n(char::from(ch), width as usize).collect());
        }
        first = last + 1;
        width = width.saturating_add(1);
    }
}

/// Official Word chicago marks: asterisk, dagger, double dagger, section, then doubles, then triples.
fn chicago_mark(n: u32) -> Option<String> {
    if n == 0 {
        return None;
    }
    const MARKS: [&str; 4] = ["*", "†", "‡", "§"];
    let idx = ((n - 1) % 4) as usize;
    let reps = ((n - 1) / 4) + 1;
    Some(MARKS[idx].repeat(reps as usize))
}

fn note_def<'a>(plan: &'a NotePlan, kind: super::para::NoteKind, id: &str) -> Option<&'a NoteDef> {
    match kind {
        super::para::NoteKind::Footnote => plan.footnotes.get(id),
        super::para::NoteKind::Endnote => plan.endnotes.get(id),
    }
}

fn sect_note_pr_is_plain(pr: &Element) -> bool {
    pr.element_children().all(|child| match child.local_name() {
        "numFmt" => note_fmt_is_supported(child.attr_local("val").unwrap_or("decimal")),
        "numStart" => child
            .attr_local("val")
            .and_then(|s| s.parse::<u32>().ok())
            .is_some(),
        "numRestart" => matches!(
            child.attr_local("val").unwrap_or("continuous"),
            "continuous"
        ),
        "pos" => matches!(
            child.attr_local("val"),
            None | Some("pageBottom") | Some("docEnd")
        ),
        "footnote" | "endnote" => true,
        _ => false,
    })
}

fn pr_u32(pr: Option<&Element>, local: &str, default: u32) -> Result<u32, Error> {
    let Some(pr) = pr else {
        return Ok(default);
    };
    let Some(el) = pr.child_by_local(local) else {
        return Ok(default);
    };
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    raw.parse().map_err(|_| unsupported())
}

fn pr_val<'a>(pr: Option<&'a Element>, local: &str) -> Option<&'a str> {
    pr.and_then(|p| p.child_by_local(local))
        .and_then(|el| el.attr_local("val"))
}

fn load_note_settings(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    kind: super::para::NoteKind,
) -> Result<(u32, Option<String>, String), Error> {
    // Word 16 paints numFmt from the section footnotePr/endnotePr. A settings-only
    // numFmt still exports as decimal; do not invent settings-driven marks.
    let mut start = 1u32;
    let mut pos = None;
    let mut fmt = "decimal".to_string();
    if let Some(settings_part) = super::notes::settings_part_name(pkg, doc_part)? {
        if let Ok(bytes) = pkg.get(&settings_part) {
            let doc = xml::parse(bytes)?;
            if let Some(pr) = doc.root.child_by_local(kind.pr_local()) {
                if !sect_note_pr_is_plain(pr) {
                    return Err(unsupported());
                }
                start = pr_u32(Some(pr), "numStart", 1)?;
                pos = pr_val(Some(pr), "pos").map(str::to_string);
            }
        }
    }
    if let Some(pr) = sect.child_by_local(kind.pr_local()) {
        if !sect_note_pr_is_plain(pr) {
            return Err(unsupported());
        }
        if let Some(v) = pr_val(Some(pr), "numFmt") {
            fmt = v.to_string();
        }
        start = pr_u32(Some(pr), "numStart", start)?;
        if let Some(v) = pr_val(Some(pr), "pos") {
            pos = Some(v.to_string());
        }
    }
    if !note_fmt_is_supported(&fmt) {
        return Err(unsupported());
    }
    if let Some(restart) = pos.as_deref() {
        let _ = restart;
    }
    if let Some(pos) = pos.as_deref() {
        match (kind, pos) {
            (super::para::NoteKind::Footnote, "pageBottom") => {}
            (super::para::NoteKind::Endnote, "docEnd") => {}
            (super::para::NoteKind::Footnote, "beneathText")
            | (super::para::NoteKind::Endnote, "sectEnd") => {
                return Err(unsupported());
            }
            (_, "pageBottom" | "docEnd") => {}
            _ => return Err(unsupported()),
        }
    }
    Ok((start, pos, fmt))
}

fn load_note_defs(
    pkg: &Package,
    doc_part: &str,
    dpi: RenderDpi,
    defaults: &RunFonts,
    kind: super::para::NoteKind,
) -> Result<std::collections::BTreeMap<String, NoteDef>, Error> {
    let mut out = std::collections::BTreeMap::new();
    let Some(part) = super::notes::part_name(pkg, doc_part, kind)? else {
        return Ok(out);
    };
    let doc = xml::parse(pkg.get(&part)?)?;
    for el in super::notes::user_notes(&doc.root, kind) {
        let id = el.attr_local("id").ok_or_else(unsupported)?.to_string();
        let mut paras = Vec::new();
        for child in el.element_children() {
            match child.local_name() {
                "p" => {
                    let mut item =
                        paragraph_kind(pkg, part.as_str(), child, dpi, defaults, None, None)?;
                    bind_self_note_refs(&mut item.para, kind, &id);
                    if !item.floats.is_empty() {
                        return Err(unsupported());
                    }
                    paras.push(item);
                }
                "tbl" => {
                    paras.push(StoryItem {
                        para: StoryPara::Table(parse_plain_table(
                            pkg,
                            part.as_str(),
                            child,
                            dpi,
                            defaults,
                            0,
                        )?),
                        floats: Vec::new(),
                        bookmark_names: Vec::new(),
                        bookmark_texts: Vec::new(),
                    });
                }
                _ => return Err(unsupported()),
            }
        }
        if paras.is_empty() {
            return Err(unsupported());
        }
        out.insert(id, NoteDef { paras });
    }
    Ok(out)
}

fn bind_self_note_refs(para: &mut StoryPara, kind: super::para::NoteKind, id: &str) {
    match para {
        StoryPara::Mixed(mixed) => bind_self_in_parts(&mut mixed.parts, kind, id),
        StoryPara::Table(table) => {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    for p in &mut cell.paras {
                        match p {
                            CellPara::Mixed(mixed) => {
                                bind_self_in_parts(&mut mixed.parts, kind, id)
                            }
                            CellPara::Table(inner) => {
                                let mut wrap = StoryPara::Table((**inner).clone());
                                bind_self_note_refs(&mut wrap, kind, id);
                                if let StoryPara::Table(t) = wrap {
                                    **inner = t;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn bind_self_in_parts(parts: &mut [InlinePart], kind: super::para::NoteKind, id: &str) {
    for part in parts {
        if let InlinePart::NoteRef {
            kind: k,
            id: ref_id,
            ..
        } = part
        {
            if *k == kind && ref_id.is_empty() {
                *ref_id = id.to_string();
            }
        }
    }
}

fn build_note_plan_many(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    stories: &[&[StoryItem]],
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<NotePlan, Error> {
    let mut refs = Vec::new();
    for story in stories {
        refs.extend(story_note_refs(story));
    }
    build_note_plan_for(pkg, doc_part, sect, refs, dpi, defaults)
}

fn build_note_plan_for(
    pkg: &Package,
    doc_part: &str,
    sect: &Element,
    refs: Vec<(super::para::NoteKind, String)>,
    dpi: RenderDpi,
    defaults: &RunFonts,
) -> Result<NotePlan, Error> {
    let mut plan = NotePlan {
        footnotes: std::collections::BTreeMap::new(),
        endnotes: std::collections::BTreeMap::new(),
        fn_numbers: std::collections::BTreeMap::new(),
        en_numbers: std::collections::BTreeMap::new(),
        fn_fmt: String::new(),
        en_fmt: String::new(),
    };
    if refs.is_empty() {
        return Ok(plan);
    }
    let (fn_start, _, fn_fmt) =
        load_note_settings(pkg, doc_part, sect, super::para::NoteKind::Footnote)?;
    let (en_start, _, en_fmt) =
        load_note_settings(pkg, doc_part, sect, super::para::NoteKind::Endnote)?;
    plan.fn_fmt = fn_fmt;
    plan.en_fmt = en_fmt;
    if refs
        .iter()
        .any(|(k, _)| *k == super::para::NoteKind::Footnote)
    {
        plan.footnotes = load_note_defs(
            pkg,
            doc_part,
            dpi,
            defaults,
            super::para::NoteKind::Footnote,
        )?;
    }
    if refs
        .iter()
        .any(|(k, _)| *k == super::para::NoteKind::Endnote)
    {
        plan.endnotes =
            load_note_defs(pkg, doc_part, dpi, defaults, super::para::NoteKind::Endnote)?;
    }
    let mut fn_n = fn_start;
    let mut en_n = en_start;
    for (kind, id) in refs {
        match kind {
            super::para::NoteKind::Footnote => {
                if !plan.footnotes.contains_key(&id) {
                    return Err(unsupported());
                }
                if let std::collections::btree_map::Entry::Vacant(e) = plan.fn_numbers.entry(id) {
                    e.insert(fn_n);
                    fn_n = fn_n.saturating_add(1);
                }
            }
            super::para::NoteKind::Endnote => {
                if !plan.endnotes.contains_key(&id) {
                    return Err(unsupported());
                }
                if let std::collections::btree_map::Entry::Vacant(e) = plan.en_numbers.entry(id) {
                    e.insert(en_n);
                    en_n = en_n.saturating_add(1);
                }
            }
        }
    }
    Ok(plan)
}

fn note_block_height(
    def: &NoteDef,
    plan: &NotePlan,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut h = 0i64;
    for item in &def.paras {
        let para = resolve_notes_para(&item.para, plan)?;
        h = h.saturating_add(para_block_height(&para, body_w, dpi)?);
    }
    if h <= 0 {
        return Err(unsupported());
    }
    Ok(h)
}

fn footnote_area_height(
    ids: &[(super::para::NoteKind, String)],
    plan: &NotePlan,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut h = 0i64;
    let mut any = false;
    for (kind, id) in ids {
        if *kind != super::para::NoteKind::Footnote {
            continue;
        }
        let def = note_def(plan, *kind, id).ok_or_else(unsupported)?;
        h = h.saturating_add(note_block_height(def, plan, body_w, dpi)?);
        any = true;
    }
    if !any {
        return Ok(0);
    }
    Ok(h.saturating_add(SEP_GAP_BEFORE_TWIP)
        .saturating_add(SEP_THICKNESS_TWIP)
        .saturating_add(SEP_GAP_AFTER_TWIP))
}

fn place_note_def(
    page: &mut Page,
    def: &NoteDef,
    plan: &NotePlan,
    margin_left: i64,
    body_w: i64,
    y: &mut i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    for item in &def.paras {
        let para = resolve_notes_para(&item.para, plan)?;
        match &para {
            StoryPara::Empty(flow) => {
                let adv = line_advance_spaced(NOTE_BODY_SZ, flow.line)?;
                *y = y.saturating_add(flow.before.max(0)).saturating_add(adv);
            }
            StoryPara::Text(text) => {
                if text.em != EmKind::None || text.outline || text.fonts.cs_on || text.bidi {
                    // Official em=dot, outline, w:cs, or bidi in a footnote/endnote body was not measured.
                    return Err(unsupported());
                }
                *y = y.saturating_add(text.before_twip.max(0));
                let sz = if text.sz_set { text.sz } else { NOTE_BODY_SZ };
                let adv = line_advance_spaced(sz, text.line)?;
                let left = margin_left.saturating_add(text.indent_twip.max(0));
                page.texts.push(TextLine {
                    text: text.text.clone(),
                    sz,
                    left_twip: left,
                    top_twip: *y,
                    body_w_twip: body_w.saturating_sub(text.indent_twip.max(0)),
                    fonts: text.fonts.clone(),
                    color: text.color,
                    bold: text.bold,
                    italic: text.italic,
                    super_script: text.super_script,
                    char_spacing_twip: 0,
                    w_scale_pct: text.w_scale_pct,
                    underline: UnderlineKind::None,
                    strike: StrikeKind::None,

                    outline: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: AutoSpace::default(),
                });
                *y = y.saturating_add(adv).saturating_add(text.after_twip.max(0));
            }
            StoryPara::Mixed(mixed) => {
                *y = y.saturating_add(mixed.before_twip.max(0));
                let content_w = body_w.saturating_sub(mixed.indent_twip.max(0));
                let left_base = margin_left.saturating_add(mixed.indent_twip.max(0));
                let lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                for line in &lines {
                    place_mixed_line(page, line, *y, dpi)?;
                    *y = y.saturating_add(line.height_twip);
                }
                *y = y.saturating_add(mixed.after_twip.max(0));
            }
            StoryPara::Table(table) => {
                let (left, laid) = laid_out_table(table, margin_left, body_w)?;
                let row_heights = table_row_heights(&laid, dpi)?;
                let table_h: i64 = row_heights.iter().copied().sum();
                page.tables.push(TableBlit {
                    left_twip: left,
                    top_twip: *y,
                    col_widths: laid.col_widths.clone(),
                    row_heights: row_heights.clone(),
                    fills: laid.fills.clone(),
                    borders: laid.borders,
                    merges: laid.merges.clone(),
                    cell_borders: laid.cell_borders.clone(),
                });
                place_table_cells(&laid, left, *y, &row_heights, dpi, page)?;
                *y = y.saturating_add(table_h);
            }
            StoryPara::Image(img) => {
                *y = y.saturating_add(img.before_twip.max(0));
                let h = emu_twip(img.cy_emu)?;
                page.images.push(ImageBlit {
                    left_twip: margin_left.saturating_add(img.indent_twip.max(0)),
                    top_twip: *y,
                    width_px: img.width_px,
                    height_px: img.height_px,
                    rgba: img.rgba.clone(),
                    front: false,
                    watermark: false,
                });
                *y = y.saturating_add(h).saturating_add(img.after_twip.max(0));
            }
        }
    }
    Ok(())
}

fn place_separator(page: &mut Page, margin_left: i64, y: &mut i64) {
    *y = y.saturating_add(SEP_GAP_BEFORE_TWIP);
    page.rules.push(RuleBlit {
        left_twip: margin_left,
        top_twip: *y,
        width_twip: SEP_WIDTH_TWIP,
        thickness_twip: SEP_THICKNESS_TWIP,
        color: [0, 0, 0],
    });
    *y = y
        .saturating_add(SEP_THICKNESS_TWIP)
        .saturating_add(SEP_GAP_AFTER_TWIP);
}

fn resolve_notes_parts(parts: &[InlinePart], plan: &NotePlan) -> Result<Vec<InlinePart>, Error> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            InlinePart::NoteRef {
                kind,
                id,
                sz,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
            } => {
                let n = note_number(plan, *kind, id).ok_or_else(unsupported)?;
                let text = format_note_number(n, note_fmt(plan, *kind))?;
                out.push(InlinePart::Text {
                    text,
                    sz: super_sz(*sz),
                    fonts: fonts.clone(),
                    color: *color,
                    color_set: *color_set,
                    bold: *bold,
                    bold_set: *bold_set,
                    italic: *italic,
                    italic_set: *italic_set,
                    sz_set: *sz_set,
                    fonts_set: *fonts_set,
                    super_script: true,
                    line_sz: *sz,
                    char_spacing_twip: 0,
                    has_no_break_hyphen: false,
                    has_soft_hyphen: false,
                    vert_align: VertAlign::Baseline,
                    w_scale_pct: 100,
                    highlight: None,
                    underline: UnderlineKind::None,
                    strike: StrikeKind::None,
                    em: EmKind::None,
                    outline: false,
                });
            }
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

fn resolve_notes_para(para: &StoryPara, plan: &NotePlan) -> Result<StoryPara, Error> {
    match para {
        StoryPara::Mixed(mixed) => {
            let parts = resolve_notes_parts(&mixed.parts, plan)?;
            Ok(StoryPara::Mixed(clone_mixed_with_parts(mixed, parts)))
        }
        StoryPara::Table(table) => Ok(StoryPara::Table(resolve_notes_table(table, plan)?)),
        other => Ok(other.clone()),
    }
}

fn resolve_notes_cell(para: &CellPara, plan: &NotePlan) -> Result<CellPara, Error> {
    match para {
        CellPara::Mixed(mixed) => {
            let parts = resolve_notes_parts(&mixed.parts, plan)?;
            Ok(CellPara::Mixed(clone_mixed_with_parts(mixed, parts)))
        }
        CellPara::Table(table) => Ok(CellPara::Table(Box::new(resolve_notes_table(table, plan)?))),
        other => Ok(other.clone()),
    }
}

fn resolve_notes_table(table: &PendingTable, plan: &NotePlan) -> Result<PendingTable, Error> {
    let mut out = table.clone();
    for row in &mut out.rows {
        for cell in &mut row.cells {
            let mut paras = Vec::with_capacity(cell.paras.len());
            for p in &cell.paras {
                paras.push(resolve_notes_cell(p, plan)?);
            }
            cell.paras = paras;
        }
    }
    Ok(out)
}

fn paint_rule(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    rule: &RuleBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(rule.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(rule.top_twip, dpi)? as i32;
    let rw = twip_px_unclamped(rule.width_twip, dpi)?.max(1) as i32;
    let rh = twip_px_unclamped(rule.thickness_twip, dpi)?.max(1) as i32;
    for y in y0..(y0 + rh) {
        if y < 0 || y >= height as i32 {
            continue;
        }
        for x in x0..(x0 + rw) {
            if x < 0 || x >= width as i32 {
                continue;
            }
            let i = (y as usize * width as usize + x as usize) * 3;
            rgb[i..i + 3].copy_from_slice(&rule.color);
        }
    }
    Ok(())
}

fn quantized_page_bottom(margin_top: i64, body_h: i64) -> Result<i64, Error> {
    let adv11 = line_advance_twip(DEFAULT_SZ)?;
    let lines_fit = (body_h as u64).saturating_mul(LINE_DEN) / LINE_NUM;
    let usable = (lines_fit as i64).saturating_mul(adv11).min(body_h);
    Ok(margin_top.saturating_add(usable))
}

fn apply_footnote_areas(
    pages: &mut [Page],
    plan: &NotePlan,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let page_bottom = quantized_page_bottom(margin_top, body_h)?;
    for page in pages.iter_mut() {
        let mut seen = std::collections::BTreeSet::new();
        let mut ids = Vec::new();
        for (kind, id) in &page.note_refs {
            if *kind != super::para::NoteKind::Footnote {
                continue;
            }
            if seen.insert(id.clone()) {
                ids.push(id.clone());
            }
        }
        if ids.is_empty() {
            continue;
        }
        let reserve = footnote_area_height(&page.note_refs.to_vec(), plan, body_w, dpi)?;
        if reserve <= 0 {
            continue;
        }
        let mut y = page_bottom.saturating_sub(reserve);
        place_separator(page, margin_left, &mut y);
        for id in ids {
            let def =
                note_def(plan, super::para::NoteKind::Footnote, &id).ok_or_else(unsupported)?;
            place_note_def(page, def, plan, margin_left, body_w, &mut y, dpi)?;
        }
    }
    Ok(())
}

fn apply_endnotes(
    pages: &mut Vec<Page>,
    stories: &[&[StoryItem]],
    plan: &NotePlan,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let mut seen = std::collections::BTreeSet::new();
    let mut ids = Vec::new();
    for story in stories {
        for (kind, id) in story_note_refs(story) {
            if kind != super::para::NoteKind::Endnote {
                continue;
            }
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
    }
    if ids.is_empty() {
        return Ok(());
    }
    let page_bottom = quantized_page_bottom(margin_top, body_h)?;
    let last = pages.last().ok_or_else(unsupported)?;
    let has_fn = last
        .note_refs
        .iter()
        .any(|(k, _)| *k == super::para::NoteKind::Footnote);
    let content_bottom = page_content_bottom(last, dpi)?;
    let mut y;
    if has_fn || content_bottom.saturating_add(SEP_GAP_BEFORE_TWIP) >= page_bottom {
        pages.push(Page::default());
        y = margin_top;
    } else {
        y = content_bottom;
    }
    let page = pages.last_mut().ok_or_else(unsupported)?;
    place_separator(page, margin_left, &mut y);
    for id in ids {
        let def = note_def(plan, super::para::NoteKind::Endnote, &id).ok_or_else(unsupported)?;
        let h = note_block_height(def, plan, body_w, dpi)?;
        if y.saturating_add(h) > page_bottom && y > margin_top {
            pages.push(Page::default());
            y = margin_top;
        }
        let page = pages.last_mut().ok_or_else(unsupported)?;
        if y.saturating_add(h) > page_bottom {
            return Err(unsupported());
        }
        place_note_def(page, def, plan, margin_left, body_w, &mut y, dpi)?;
    }
    Ok(())
}

fn resolve_parts(parts: &[InlinePart], ctx: &FieldCtx) -> Result<Vec<InlinePart>, Error> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            InlinePart::Field {
                instr,
                cached,
                sz,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
            } => {
                let text = resolve_field_instr(instr, cached, ctx)?;
                if !text.is_empty() {
                    out.push(InlinePart::Text {
                        text,
                        sz: *sz,
                        fonts: fonts.clone(),
                        color: *color,
                        color_set: *color_set,
                        bold: *bold,
                        bold_set: *bold_set,
                        italic: *italic,
                        italic_set: *italic_set,
                        sz_set: *sz_set,
                        fonts_set: *fonts_set,
                        super_script: false,
                        line_sz: *sz,
                        char_spacing_twip: 0,
                        has_no_break_hyphen: false,
                        has_soft_hyphen: false,
                        vert_align: VertAlign::Baseline,
                        w_scale_pct: 100,
                        highlight: None,
                        underline: UnderlineKind::None,
                        strike: StrikeKind::None,
                        em: EmKind::None,
                        outline: false,
                    });
                }
            }
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

fn clone_mixed_with_parts(mixed: &PendingMixed, parts: Vec<InlinePart>) -> PendingMixed {
    PendingMixed {
        parts,
        indent_twip: mixed.indent_twip,
        before_twip: mixed.before_twip,
        after_twip: mixed.after_twip,
        line: mixed.line,
        page_break_before: mixed.page_break_before,
        keep_next: mixed.keep_next,
        keep_lines: mixed.keep_lines,
        widow_control: mixed.widow_control,
        word_wrap_off: mixed.word_wrap_off,
        auto_space: mixed.auto_space,
        contextual_spacing: mixed.contextual_spacing,
        shd_fill: mixed.shd_fill,
    }
}

fn resolve_cell_para(para: &CellPara, ctx: &FieldCtx) -> Result<CellPara, Error> {
    match para {
        CellPara::Mixed(mixed) if parts_have_fields(&mixed.parts) => {
            // Official ExportAsFixedFormat: cell TOC cached "x" is pixel-identical
            // to a plain cell "x". Paint the resolved cached result. Any 1px lib
            // letter shift vs locked cell typo is a residual, not overfitted.
            Ok(CellPara::Mixed(clone_mixed_with_parts(
                mixed,
                resolve_parts(&mixed.parts, ctx)?,
            )))
        }
        CellPara::Table(table) if cell_para_has_fields(para) => {
            Ok(CellPara::Table(Box::new(resolve_table(table, ctx)?)))
        }
        other => Ok(other.clone()),
    }
}

fn resolve_table(table: &PendingTable, ctx: &FieldCtx) -> Result<PendingTable, Error> {
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let mut cells = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            let mut paras = Vec::with_capacity(cell.paras.len());
            for para in &cell.paras {
                paras.push(resolve_cell_para(para, ctx)?);
            }
            cells.push(PendingCellBuild {
                fill: cell.fill,
                tc_w: cell.tc_w,
                grid_span: cell.grid_span,
                v_merge: cell.v_merge,
                h_merge: cell.h_merge,
                v_align: cell.v_align,
                borders: cell.borders,
                paras,
            });
        }
        rows.push(PendingRowBuild {
            height: row.height,
            cells,
        });
    }
    Ok(PendingTable {
        indent_twip: table.indent_twip,
        width_pct: table.width_pct,
        jc: table.jc,
        col_widths: table.col_widths.clone(),
        margin_top: table.margin_top,
        margin_left: table.margin_left,
        margin_bottom: table.margin_bottom,
        margin_right: table.margin_right,
        rows,
        fills: table.fills.clone(),
        borders: table.borders,
        merges: table.merges.clone(),
        cell_borders: table.cell_borders.clone(),
    })
}

/// None：无需改写，可继续借用原段。
fn resolve_para(para: &StoryPara, ctx: &FieldCtx) -> Result<Option<StoryPara>, Error> {
    if !para_has_fields(para) {
        return Ok(None);
    }
    match para {
        StoryPara::Mixed(mixed) => Ok(Some(StoryPara::Mixed(clone_mixed_with_parts(
            mixed,
            resolve_parts(&mixed.parts, ctx)?,
        )))),
        StoryPara::Table(table) => Ok(Some(StoryPara::Table(resolve_table(table, ctx)?))),
        StoryPara::Empty(_) | StoryPara::Text(_) | StoryPara::Image(_) => Ok(None),
    }
}

fn resolve_field_instr(instr: &str, cached: &str, ctx: &FieldCtx) -> Result<String, Error> {
    let name = field_instr_name(instr)?;
    match name.as_str() {
        "PAGE" => Ok(ctx.page_no.to_string()),
        "NUMPAGES" => Ok(ctx.num_pages.to_string()),
        "SECTIONPAGES" => Ok(ctx.section_pages.to_string()),
        "DATE" | "TIME" | "CREATEDATE" | "SAVEDATE" | "PRINTDATE" | "TITLE" | "AUTHOR"
        | "LASTSAVEDBY" | "FILENAME" | "SUBJECT" | "KEYWORDS" | "COMMENTS" | "COMPANY"
        | "MANAGER" | "DOCPROPERTY" => Ok(cached.to_string()),
        // Official typo of a short unwrapped TOC field paints the cached
        // result only. Word ExportAsFixedFormat did not rebuild the TOC
        // from headings, even when the field was dirty. Do not invent
        // tab leaders, hyperlinks, or outline collection.
        "TOC" => {
            if cached.contains('\t')
                || cached.contains('\n')
                || cached.contains('\u{0c}')
                || cached.contains('\u{0e}')
            {
                return Err(unsupported());
            }
            Ok(cached.to_string())
        }
        "PAGEREF" => {
            let bookmark = field_bookmark_name(instr)?;
            match ctx.bookmark_pages.get(&bookmark) {
                Some(page) => Ok(page.to_string()),
                // Forward references are filled on a later layout pass; a
                // provisional digit keeps the first pass from failing.
                None => Ok("0".into()),
            }
        }
        "REF" => {
            let bookmark = field_bookmark_name(instr)?;
            match ctx.bookmark_texts.get(&bookmark) {
                Some(text) => Ok(text.clone()),
                None if !ctx.bookmarks_ready => Ok(String::new()),
                None => Err(unsupported()),
            }
        }
        _ => Err(unsupported()),
    }
}

fn field_instr_name(instr: &str) -> Result<String, Error> {
    let s = instr.trim();
    let mut chars = s.chars().peekable();
    let mut name = String::new();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_alphabetic() {
            name.push(ch.to_ascii_uppercase());
            chars.next();
        } else {
            break;
        }
    }
    if name.is_empty() {
        return Err(unsupported());
    }
    let rest: String = chars.collect();
    let mut pending = rest.as_str();
    while let Some(idx) = pending.find('\\') {
        let after = pending[idx + 1..].trim_start();
        let (switch, leftover) = after.split_at(
            after
                .find(|c: char| c.is_whitespace())
                .unwrap_or(after.len()),
        );
        let switch = switch.trim();
        if switch.is_empty() {
            return Err(unsupported());
        }
        let flag = switch.as_bytes()[0].to_ascii_uppercase() as char;
        let arg = switch[1..].trim();
        match flag {
            '*' => {
                let kind = arg.trim_matches('"').to_ascii_uppercase();
                if kind != "MERGEFORMAT" && kind != "ARABIC" {
                    return Err(unsupported());
                }
            }
            '@' => {
                // 日期格式开关：本切片只用包内已保存的域结果，不按开关现场计算。
            }
            'P' if name == "FILENAME" => {}
            'H' if name == "REF" || name == "PAGEREF" || name == "NOTEREF" => {}
            // Official typo of TOC \o "1-3" \h \z \u with a cached
            // result is typo-identical to a bare TOC field that paints
            // the same cache. Other ranges and switches stay NI.
            'O' if name == "TOC" => {
                let range = if !arg.is_empty() {
                    arg.trim_matches('"').to_string()
                } else {
                    let trimmed = leftover.trim_start();
                    if trimmed.starts_with('"') {
                        if let Some(end) = trimmed[1..].find('"') {
                            trimmed[1..=end].to_string()
                        } else {
                            return Err(unsupported());
                        }
                    } else {
                        return Err(unsupported());
                    }
                };
                if range != "1-3" {
                    return Err(unsupported());
                }
            }
            'H' | 'Z' | 'U' if name == "TOC" => {
                if !arg.is_empty() {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
        pending = leftover;
        // skip quoted argument after \@ "..." if the quote was separate
        let trimmed = pending.trim_start();
        if trimmed.starts_with('"') {
            if let Some(end) = trimmed[1..].find('"') {
                pending = &trimmed[end + 2..];
            }
        }
    }
    Ok(name)
}

fn fld_simple_cached(el: &Element) -> String {
    element_text(el)
}

fn field_bookmark_name(instr: &str) -> Result<String, Error> {
    let s = instr.trim();
    let rest = s
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .trim_start();
    let name = if rest.starts_with('"') {
        let end = rest[1..].find('"').ok_or_else(unsupported)?;
        rest[1..=end].to_string()
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '\\')
            .unwrap_or(rest.len());
        rest[..end].to_string()
    };
    if name.is_empty() {
        return Err(unsupported());
    }
    Ok(name)
}

fn attach_para_bookmarks(mut item: StoryItem, p: &Element) -> Result<StoryItem, Error> {
    let (names, texts) = para_bookmarks(p)?;
    item.bookmark_names = names;
    item.bookmark_texts = texts;
    Ok(item)
}

fn para_bookmarks(p: &Element) -> Result<(Vec<String>, Vec<(String, String)>), Error> {
    let mut names = Vec::new();
    let mut open: Vec<(String, String, String)> = Vec::new();
    let mut texts = Vec::new();
    for child in p.element_children() {
        match child.local_name() {
            "bookmarkStart" => {
                ignore_bookmark(child)?;
                let id = child.attr_local("id").ok_or_else(unsupported)?.to_string();
                let name = child
                    .attr_local("name")
                    .ok_or_else(unsupported)?
                    .to_string();
                if name.is_empty() {
                    return Err(unsupported());
                }
                names.push(name.clone());
                open.push((id, name, String::new()));
            }
            "bookmarkEnd" => {
                ignore_bookmark(child)?;
                let id = child.attr_local("id").ok_or_else(unsupported)?;
                if let Some(i) = open.iter().position(|(open_id, _, _)| open_id == id) {
                    let (_, name, text) = open.remove(i);
                    texts.push((name, text));
                }
            }
            "r" => {
                let piece = run_bookmark_text(child);
                for (_, _, text) in open.iter_mut() {
                    text.push_str(&piece);
                }
            }
            _ => {}
        }
    }
    Ok((names, texts))
}

fn run_bookmark_text(run: &Element) -> String {
    let mut out = String::new();
    for child in run.element_children() {
        match child.local_name() {
            "t" => out.push_str(&child.text_content()),
            "tab" => out.push('\t'),
            "br" => out.push(' '),
            "instrText" | "fldChar" | "drawing" | "object" | "pict" => {}
            _ => {}
        }
    }
    out
}

fn collect_story_bookmark_texts(
    sections: &[(Vec<StoryItem>, &Element)],
) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for (story, _) in sections {
        for item in story {
            for (name, text) in &item.bookmark_texts {
                out.insert(name.clone(), text.clone());
            }
        }
    }
    out
}

fn same_plain_text_format(a: &InlinePart, b: &InlinePart) -> bool {
    match (a, b) {
        (
            InlinePart::Text {
                sz,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
                super_script,
                line_sz,
                char_spacing_twip,
                has_no_break_hyphen,
                has_soft_hyphen,
                vert_align,
                w_scale_pct,
                highlight,
                underline,
                strike,
                em,
                outline,
                ..
            },
            InlinePart::Text {
                sz: sz2,
                fonts: fonts2,
                color: color2,
                color_set: color_set2,
                bold: bold2,
                bold_set: bold_set2,
                italic: italic2,
                italic_set: italic_set2,
                sz_set: sz_set2,
                fonts_set: fonts_set2,
                super_script: super_script2,
                line_sz: line_sz2,
                char_spacing_twip: spacing2,
                has_no_break_hyphen: nobr2,
                has_soft_hyphen: soft2,
                vert_align: vert_align2,
                w_scale_pct: w_scale_pct2,
                highlight: highlight2,
                underline: underline2,
                strike: strike2,
                em: em2,
                outline: outline2,
                ..
            },
        ) => {
            sz == sz2
                && fonts.ascii == fonts2.ascii
                && fonts.east_asia == fonts2.east_asia
                && color == color2
                && color_set == color_set2
                && bold == bold2
                && bold_set == bold_set2
                && italic == italic2
                && italic_set == italic_set2
                && sz_set == sz_set2
                && fonts_set == fonts_set2
                && super_script == super_script2
                && line_sz == line_sz2
                && char_spacing_twip == spacing2
                && has_no_break_hyphen == nobr2
                && has_soft_hyphen == soft2
                && vert_align == vert_align2
                && w_scale_pct == w_scale_pct2
                && highlight == highlight2
                && underline == underline2
                && strike == strike2
                && em == em2
                && outline == outline2
        }
        _ => false,
    }
}

fn merge_adjacent_plain_text(parts: &mut Vec<InlinePart>) {
    let mut out: Vec<InlinePart> = Vec::new();
    for part in parts.drain(..) {
        let merge = matches!(
            (out.last(), &part),
            (Some(prev), InlinePart::Text { .. }) if same_plain_text_format(prev, &part)
        );
        if merge {
            if let (Some(InlinePart::Text { text, .. }), InlinePart::Text { text: next, .. }) =
                (out.last_mut(), part)
            {
                text.push_str(&next);
            }
        } else {
            out.push(part);
        }
    }
    *parts = out;
}

fn push_resolved_text(
    parts: &mut Vec<InlinePart>,
    text: String,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
    caps: bool,
    char_spacing_twip: i64,
    has_no_break_hyphen: bool,
    has_soft_hyphen: bool,
    vert_align: VertAlign,
    vanish: bool,
    small_caps: bool,
    w_scale_pct: u32,
    highlight: Option<[u8; 3]>,
    underline: UnderlineKind,
    strike: StrikeKind,
    em: EmKind,
    outline: bool,
) -> Result<(), Error> {
    if text
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t' && ch != '\u{0c}' && ch != '\u{0e}')
    {
        return Err(unsupported());
    }
    if text.is_empty() {
        return Ok(());
    }
    if vanish {
        // Official Export omits vanished text on a short non-wrapping line
        // (pixel-identical to the visible neighbours only). Do not drop a tab
        // or break inside a vanished run; wrapping at vanish was not official-exported.
        if text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        return Ok(());
    }
    if vert_align != VertAlign::Baseline
        && (caps || char_spacing_twip != 0 || has_no_break_hyphen || has_soft_hyphen || small_caps)
    {
        return Err(unsupported());
    }
    if small_caps && (caps || char_spacing_twip != 0 || has_no_break_hyphen || has_soft_hyphen) {
        return Err(unsupported());
    }
    if w_scale_pct != 100
        && (caps
            || small_caps
            || char_spacing_twip != 0
            || has_no_break_hyphen
            || has_soft_hyphen
            || vert_align != VertAlign::Baseline)
    {
        return Err(unsupported());
    }
    if underline == UnderlineKind::Wave && sz != DEFAULT_SZ && sz != 28 {
        return Err(unsupported());
    }
    // Official double underline was measured at 11 / 14 / 28 pt only.
    // Do not invent interpolation: 28 pt slots do not follow an 11-14 linear extension.
    if underline == UnderlineKind::Double && sz != DEFAULT_SZ && sz != 28 && sz != 56 {
        return Err(unsupported());
    }
    if underline == UnderlineKind::Wave
        && (w_scale_pct != 100 || caps || small_caps || vert_align != VertAlign::Baseline || vanish)
    {
        return Err(unsupported());
    }
    // Official ExportAsFixedFormat: strike/dstrike stacked with single, double,
    // or wave underline keeps the typo origin and uses the same slots as each
    // mark alone (measured unwrapped left Hello at 11/14/16/28 pt for single,
    // 11/14/28 pt for double, 11/14 pt for wave; run color; firstLine only
    // shifts x). Do not invent a shifted stack.
    if (underline == UnderlineKind::Wave
        || underline == UnderlineKind::Single
        || underline == UnderlineKind::Double)
        && strike != StrikeKind::None
        && (highlight.is_some()
            || em != EmKind::None
            || char_spacing_twip != 0
            || has_no_break_hyphen
            || has_soft_hyphen)
    {
        // Official strike+underline (+ optional outline) was measured on a
        // plain 11 pt run. highlight / em / spacing / hyphen stacks stay NI.
        return Err(unsupported());
    }
    if strike != StrikeKind::None
        && (w_scale_pct != 100 || caps || small_caps || vert_align != VertAlign::Baseline || vanish)
    {
        return Err(unsupported());
    }
    if (w_scale_pct != 100
        || highlight.is_some()
        || underline != UnderlineKind::None
        || strike != StrikeKind::None)
        && (text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}'))
    {
        return Err(unsupported());
    }
    if fonts.cs_on
        && (em != EmKind::None
            || outline
            || highlight.is_some()
            || underline != UnderlineKind::None
            || strike != StrikeKind::None
            || vert_align != VertAlign::Baseline
            || caps
            || small_caps
            || vanish
            || char_spacing_twip != 0
            || w_scale_pct != 100
            || has_no_break_hyphen
            || has_soft_hyphen)
    {
        // Official w:cs was measured on a plain run (plus firstLine, wrap, color, bold/italic via bCs/iCs).
        return Err(unsupported());
    }
    reject_unmeasured_cs_text(fonts, &text)?;
    if em != EmKind::None
        && (w_scale_pct != 100
            || caps
            || small_caps
            || vert_align != VertAlign::Baseline
            || vanish
            || highlight.is_some()
            || underline != UnderlineKind::None
            || strike != StrikeKind::None
            || char_spacing_twip != 0
            || has_no_break_hyphen
            || has_soft_hyphen
            || text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}'))
    {
        // Official em marks were measured on a plain unwrapped or wrapping
        // left-aligned run only. Do not invent a stack with other typography.
        return Err(unsupported());
    }
    if matches!(em, EmKind::Comma | EmKind::Circle) && italic {
        // Official comma/circle italic was not measured.
        return Err(unsupported());
    }
    if matches!(em, EmKind::Comma | EmKind::Circle)
        && !(sz == DEFAULT_SZ || sz == 28 || sz == 56)
    {
        // Official comma/circle measured at 11/14/28 pt only.
        return Err(unsupported());
    }
    if small_caps {
        if outline {
            return Err(unsupported());
        }
        if text.contains('\t')
            || text.contains('\n')
            || text.contains('\u{0c}')
            || text.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        return push_small_caps_parts(
            parts, &text, sz, fonts, color, color_set, bold, bold_set, italic, italic_set, sz_set,
            fonts_set,
        );
    }
    let text = if caps { apply_caps_ascii(&text)? } else { text };
    let (paint_sz, line_sz) = if vert_align == VertAlign::Baseline {
        (sz, sz)
    } else {
        (super_sz(sz), sz)
    };
    parts.push(InlinePart::Text {
        text,
        sz: paint_sz,
        fonts: fonts.clone(),
        color,
        color_set,
        bold,
        bold_set,
        italic,
        italic_set,
        sz_set,
        fonts_set,
        super_script: false,
        line_sz,
        char_spacing_twip,
        has_no_break_hyphen,
        has_soft_hyphen,
        vert_align,
        w_scale_pct,
        highlight,
        underline,
        strike,
        em,
        outline,
    });
    Ok(())
}

fn push_small_caps_parts(
    parts: &mut Vec<InlinePart>,
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
) -> Result<(), Error> {
    // Official ExportAsFixedFormat typo at 11/16 pt (letter sizes also measured
    // at 14/15/18/20 pt): already-uppercase letters stay at run_sz (ASCII, ÄÖÜ,
    // CAFÉ, ΑΒΓ); lowercase letters become 1:1 uppercase at
    // small_caps_reduced_sz(run_sz) on the same typo baseline (ASCII, café,
    // äöü, niño, αβγ); official ß stays the ß glyph at the reduced size (not
    // SS); spaces in the run use the reduced size (leading, mid, trailing,
    // spaces-only, CJK-adjacent U+0020); digits, punctuation, symbols such as
    // $, and uncased letters including CJK stay at run_sz unchanged. ASCII
    // uppercase/lowercase sizes stay run_sz / round(run_sz*4/5).
    let reduced = small_caps_reduced_sz(sz)?;
    let mut buf = String::new();
    let mut buf_small = false;
    let flush = |parts: &mut Vec<InlinePart>, buf: &mut String, small: bool| {
        if buf.is_empty() {
            return;
        }
        let chunk = std::mem::take(buf);
        parts.push(InlinePart::Text {
            text: chunk,
            sz: if small { reduced } else { sz },
            fonts: fonts.clone(),
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
            super_script: false,
            line_sz: sz,
            char_spacing_twip: 0,
            has_no_break_hyphen: false,
            has_soft_hyphen: false,
            vert_align: if small {
                VertAlign::SameBaseline
            } else {
                VertAlign::Baseline
            },
            w_scale_pct: 100,
            highlight: None,
            underline: UnderlineKind::None,
            strike: StrikeKind::None,
            em: EmKind::None,
            outline: false,
        });
    };
    for ch in text.chars() {
        let (paint, small) = small_caps_paint_unit(ch)?;
        if !buf.is_empty() && buf_small != small {
            flush(parts, &mut buf, buf_small);
        }
        buf.push(paint);
        buf_small = small;
    }
    flush(parts, &mut buf, buf_small);
    Ok(())
}

/// Official smallCaps paint unit: (`glyph`, use reduced size).
fn small_caps_paint_unit(ch: char) -> Result<(char, bool), Error> {
    if ch == ' ' {
        // Official typo: a space in the smallCaps run is the reduced size on
        // the same typo baseline (Hello World, leading, trailing, A B,
        // spaces-only, and CJK-adjacent U+0020 at 11/16 pt). The 11 pt trailing
        // space in official PDFs is a paragraph-end artifact, not a run space.
        return Ok((ch, true));
    }
    if ch.is_whitespace() {
        // Non-space whitespace was not official-exported.
        return Err(unsupported());
    }
    if ch.is_lowercase() {
        let mut up = ch.to_uppercase();
        let first = up.next().ok_or_else(unsupported)?;
        if up.next().is_some() {
            // Official ß stays ß at the reduced size; do not invent SS.
            if ch == 'ß' {
                return Ok((ch, true));
            }
            return Err(unsupported());
        }
        return Ok((first, true));
    }
    if ch.is_uppercase() {
        return Ok((ch, false));
    }
    if ch.is_alphabetic() {
        // Titlecase and other cased forms were not official-exported.
        // Uncased letters including CJK stay at run_sz (你好 typo-identical
        // to plain at 11/16 pt).
        let upper_same = ch.to_uppercase().next() == Some(ch);
        let lower_same = ch.to_lowercase().next() == Some(ch);
        if !upper_same && !lower_same {
            return Err(unsupported());
        }
    }
    // Digits, punctuation, symbols, and uncased letters: run_sz, unchanged.
    Ok((ch, false))
}

fn emit_field_part(
    parts: &mut Vec<InlinePart>,
    instr: &str,
    cached: &str,
    ctx: Option<&FieldCtx>,
    sz: u32,
    fonts: &RunFonts,
    color: [u8; 3],
    color_set: bool,
    bold: bool,
    bold_set: bool,
    italic: bool,
    italic_set: bool,
    sz_set: bool,
    fonts_set: bool,
) -> Result<(), Error> {
    if let Some(ctx) = ctx {
        let text = resolve_field_instr(instr, cached, ctx)?;
        push_resolved_text(
            parts,
            text,
            sz,
            fonts,
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
            false,
            0,
            false,
            false,
            VertAlign::Baseline,
            false,
            false,
            100,
            None,
            UnderlineKind::None,
            StrikeKind::None,
            EmKind::None,
            false,
        )
    } else {
        let text = resolve_field_instr(
            instr,
            cached,
            &FieldCtx {
                page_no: 1,
                num_pages: 1,
                section_pages: 1,
                bookmark_pages: std::collections::HashMap::new(),
                bookmark_texts: std::collections::HashMap::new(),
                bookmarks_ready: false,
            },
        )?;
        // Official typo of an empty cached TOC is typo-identical to an empty
        // paragraph (Word did not rebuild the field). Do not keep a TOC
        // Field part that later layout would NI as an empty mixed run.
        // REF may resolve to empty on this provisional pass and is filled
        // later; other fields must keep the Field part.
        if text.is_empty()
            && field_instr_name(instr)
                .map(|name| name == "TOC")
                .unwrap_or(false)
        {
            return Ok(());
        }
        parts.push(InlinePart::Field {
            instr: instr.to_string(),
            cached: cached.to_string(),
            sz,
            fonts: fonts.clone(),
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
        });
        Ok(())
    }
}

fn push_para_parts_with_fields(
    pkg: &Package,
    doc_part: &str,
    p: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    style_run: &StyleRunDefaults,
    ctx: Option<&FieldCtx>,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let mut open: Option<(String, bool, String)> = None;
    let mut pending: Vec<&Element> = p.element_children().collect();
    let mut i = 0;
    let mut reverse_next_run = false;
    let mut dir_rtl_noop = false;
    while i < pending.len() {
        let child = pending[i];
        if child.local_name() == "bdo" && accept_bdo(child)? {
            // Official bdo=rtl on a short unwrapped left-aligned Latin run
            // paints characters in reverse visual order in the same typo box.
            // Do not invent glyph mirroring, dir=rtl, or unmeasured stacks.
            if reverse_next_run {
                return Err(unsupported());
            }
            if !para_jc_is_left_or_default(p) {
                return Err(unsupported());
            }
            let others_ok = p.element_children().all(|sib| {
                let name = sib.local_name();
                name == "pPr" || std::ptr::eq(sib, child)
            });
            if !others_ok {
                return Err(unsupported());
            }
            let kids: Vec<&Element> = child.element_children().collect();
            if kids.len() != 1 || kids[0].local_name() != "r" {
                return Err(unsupported());
            }
            pending.splice(i..=i, kids);
            reverse_next_run = true;
            continue;
        }
        if child.local_name() == "dir" {
            // Official typo of dir=rtl on a short unwrapped left-aligned Latin
            // Hello is typo-identical to omitted. Do not invent glyph
            // mirroring, reversing, or unmeasured stacks.
            let rtl = accept_dir(child)?;
            if rtl {
                if reverse_next_run || dir_rtl_noop {
                    return Err(unsupported());
                }
                if !para_jc_is_left_or_default(p) {
                    return Err(unsupported());
                }
                let others_ok = p.element_children().all(|sib| {
                    let name = sib.local_name();
                    name == "pPr" || std::ptr::eq(sib, child)
                });
                if !others_ok {
                    return Err(unsupported());
                }
                let kids: Vec<&Element> = child.element_children().collect();
                if kids.len() != 1 || kids[0].local_name() != "r" {
                    return Err(unsupported());
                }
                dir_rtl_noop = true;
            }
            let kids: Vec<&Element> = child.element_children().collect();
            pending.splice(i..=i, kids);
            continue;
        }
        if let Some(inners) = unwrap_inline_markup(child)? {
            pending.splice(i..=i, inners);
            continue;
        }
        i += 1;
        match child.local_name() {
            "pPr" => {}
            "oMath" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(InlinePart::Math {
                    nodes: super::math_expr::nodes_of_omath(child),
                    display: false,
                    jc: None,
                    sz: DEFAULT_SZ,
                });
            }
            "oMathPara" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(parse_omath_para(child)?);
            }
            "ruby" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(ruby_part(child, defaults, [0, 0, 0], false)?);
            }
            "commentRangeStart" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(InlinePart::CommentStart {
                    id: comment_mark_id(child)?,
                });
            }
            "commentRangeEnd" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                parts.push(InlinePart::CommentEnd {
                    id: comment_mark_id(child)?,
                });
            }
            "sdt" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                push_inline_sdt(pkg, doc_part, child, dpi, defaults, parts, floats)?;
            }
            "bookmarkStart" | "bookmarkEnd" => ignore_bookmark(child)?,
            "moveFromRangeStart" | "moveFromRangeEnd" | "moveToRangeStart" | "moveToRangeEnd" => {
                ignore_move_range(child)?;
            }
            "customXmlInsRangeStart"
            | "customXmlInsRangeEnd"
            | "customXmlDelRangeStart"
            | "customXmlDelRangeEnd"
            | "customXmlMoveFromRangeStart"
            | "customXmlMoveFromRangeEnd"
            | "customXmlMoveToRangeStart"
            | "customXmlMoveToRangeEnd" => {
                ignore_custom_xml_range(child)?;
            }
            "proofErr" => ignore_proof_err(child)?,
            "fldSimple" => {
                if open.is_some() {
                    return Err(unsupported());
                }
                let instr = child.attr_local("instr").ok_or_else(unsupported)?;
                let cached = fld_simple_cached(child);
                emit_field_part(
                    parts,
                    instr,
                    &cached,
                    ctx,
                    DEFAULT_SZ,
                    defaults,
                    [0, 0, 0],
                    false,
                    false,
                    false,
                    false,
                    false,
                    false,
                    false,
                )?;
            }
            "r" => {
                let mut sz = style_run.sz.unwrap_or(DEFAULT_SZ);
                let mut fonts = style_run.fonts.clone().unwrap_or_else(|| defaults.clone());
                let mut color = style_run.color.unwrap_or([0, 0, 0]);
                let mut color_set = style_run.color.is_some();
                let mut bold = style_run.bold.unwrap_or(false);
                let mut bold_set = style_run.bold.is_some();
                let mut italic = style_run.italic.unwrap_or(false);
                let mut italic_set = style_run.italic.is_some();
                let mut sz_set = style_run.sz.is_some();
                let mut fonts_set = style_run.fonts.is_some();
                let mut caps = false;
                let mut spacing_twip = 0i64;
                let mut vert_align = VertAlign::Baseline;
                let mut vanish = false;
                let mut small_caps = false;
                let mut w_scale_pct = 100u32;
                let mut highlight = style_run.shd_fill;
                let mut underline = UnderlineKind::None;
                let mut strike = StrikeKind::None;
                let mut em = EmKind::None;
                let mut outline = false;
                let mut has_no_break_hyphen = false;
                let mut has_soft_hyphen = false;
                let mut pending_text = String::new();
                let mut saw_text = false;
                let mut handled_field = false;
                for grandchild in child.element_children() {
                    match grandchild.local_name() {
                        "rPr" => {
                            if let Some(id) = rpr_style_id(grandchild) {
                                apply_char_style(
                                    pkg,
                                    doc_part,
                                    &id,
                                    &mut sz,
                                    &mut fonts,
                                    &mut color,
                                    &mut color_set,
                                    &mut bold,
                                    &mut bold_set,
                                    &mut italic,
                                    &mut italic_set,
                                    &mut sz_set,
                                    &mut fonts_set,
                                    &mut caps,
                                    &mut spacing_twip,
                                    &mut vert_align,
                                    &mut vanish,
                                    &mut small_caps,
                                    &mut w_scale_pct,
                                    &mut highlight,
                                    &mut underline,
                                    &mut strike,
                                    &mut em,
                                    &mut outline,
                                )?;
                            }
                            parse_plain_rpr(
                                grandchild,
                                &mut sz,
                                &mut fonts,
                                &mut color,
                                &mut color_set,
                                &mut bold,
                                &mut bold_set,
                                &mut italic,
                                &mut italic_set,
                                &mut sz_set,
                                &mut fonts_set,
                                &mut caps,
                                &mut spacing_twip,
                                &mut vert_align,
                                &mut vanish,
                                &mut small_caps,
                                &mut w_scale_pct,
                                &mut highlight,
                                &mut underline,
                                &mut strike,
                                &mut em,
                                &mut outline,
                                Some((pkg, doc_part)),
                            )?;
                        }
                        "fldChar" => {
                            handled_field = true;
                            match grandchild.attr_local("fldCharType").unwrap_or("") {
                                "begin" => {
                                    if open.is_some() {
                                        return Err(unsupported());
                                    }
                                    open = Some((String::new(), false, String::new()));
                                }
                                "separate" => {
                                    let Some((instr, in_result, cached)) = open.as_mut() else {
                                        return Err(unsupported());
                                    };
                                    if *in_result {
                                        return Err(unsupported());
                                    }
                                    let _ = (instr, cached);
                                    *in_result = true;
                                }
                                "end" => {
                                    let Some((instr, _in_result, cached)) = open.take() else {
                                        return Err(unsupported());
                                    };
                                    emit_field_part(
                                        parts, &instr, &cached, ctx, sz, &fonts, color, color_set,
                                        bold, bold_set, italic, italic_set, sz_set, fonts_set,
                                    )?;
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "instrText" => {
                            handled_field = true;
                            let Some((instr, in_result, _)) = open.as_mut() else {
                                return Err(unsupported());
                            };
                            if *in_result {
                                return Err(unsupported());
                            }
                            instr.push_str(&element_text(grandchild));
                        }
                        "t" => {
                            if let Some((_, in_result, cached)) = open.as_mut() {
                                handled_field = true;
                                if !*in_result {
                                    return Err(unsupported());
                                }
                                cached.push_str(&element_text(grandchild));
                            } else {
                                saw_text = true;
                                pending_text.push_str(&element_text(grandchild));
                            }
                        }
                        "AlternateContent" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            let Some(drawing) = ac_choice_drawing(grandchild) else {
                                return Err(unsupported());
                            };
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            match parse_drawing(pkg, doc_part, drawing, dpi)? {
                                DrawnPic::Inline {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                } => parts.push(InlinePart::Image {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                }),
                                DrawnPic::Float(img) => {
                                    floats.push(attach_precede(img, parts, dpi)?)
                                }
                            }
                        }
                        "drawing" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            match parse_drawing(pkg, doc_part, grandchild, dpi)? {
                                DrawnPic::Inline {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                } => parts.push(InlinePart::Image {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                }),
                                DrawnPic::Float(img) => {
                                    floats.push(attach_precede(img, parts, dpi)?)
                                }
                            }
                        }
                        "footnoteReference" | "endnoteReference" | "footnoteRef" | "endnoteRef" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.attr_local("customMarkFollows").is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let kind = match grandchild.local_name() {
                                "footnoteReference" | "footnoteRef" => {
                                    super::para::NoteKind::Footnote
                                }
                                _ => super::para::NoteKind::Endnote,
                            };
                            let id = match grandchild.local_name() {
                                "footnoteRef" | "endnoteRef" => String::new(),
                                _ => grandchild
                                    .attr_local("id")
                                    .filter(|s| !s.is_empty())
                                    .ok_or_else(unsupported)?
                                    .to_string(),
                            };
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            parts.push(InlinePart::NoteRef {
                                kind,
                                id,
                                sz,
                                fonts: fonts.clone(),
                                color,
                                color_set,
                                bold,
                                bold_set,
                                italic,
                                italic_set,
                                sz_set,
                                fonts_set,
                            });
                        }
                        "commentReference" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let id = comment_mark_id(grandchild)?;
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            parts.push(InlinePart::CommentRef { id });
                        }
                        "ruby" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            parts.push(ruby_part(grandchild, &fonts, color, bold)?);
                        }
                        "pict" => {
                            if open.is_some() {
                                return Err(unsupported());
                            }
                            if saw_text {
                                push_resolved_text(
                                    parts,
                                    std::mem::take(&mut pending_text),
                                    sz,
                                    &fonts,
                                    color,
                                    color_set,
                                    bold,
                                    bold_set,
                                    italic,
                                    italic_set,
                                    sz_set,
                                    fonts_set,
                                    caps,
                                    spacing_twip,
                                    has_no_break_hyphen,
                                    has_soft_hyphen,
                                    vert_align,
                                    vanish,
                                    small_caps,
                                    w_scale_pct,
                                    highlight,
                                    underline,
                                    strike,
                                    em,
                                    outline,
                                )?;
                                saw_text = false;
                            }
                            floats.push(parse_header_vml_textpath_watermark(
                                doc_part, grandchild, dpi,
                            )?);
                        }
                        "br" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            if grandchild
                                .attrs
                                .iter()
                                .any(|(name, _)| local_of(name) != "type")
                            {
                                return Err(unsupported());
                            }
                            let typ = grandchild.attr_local("type").unwrap_or("");
                            match typ {
                                "" | "textWrapping" => pending_text.push('\n'),
                                "page" => pending_text.push('\u{0c}'),
                                "column" => pending_text.push('\u{0e}'),
                                _ => return Err(unsupported()),
                            }
                            saw_text = true;
                        }
                        "cr" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('\n');
                            saw_text = true;
                        }
                        "tab" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('\t');
                            saw_text = true;
                        }
                        "noBreakHyphen" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            pending_text.push('-');
                            has_no_break_hyphen = true;
                            saw_text = true;
                        }
                        "softHyphen" => {
                            if open.is_some() || handled_field {
                                return Err(unsupported());
                            }
                            if grandchild.element_children().next().is_some()
                                || !grandchild.attrs.is_empty()
                            {
                                return Err(unsupported());
                            }
                            has_soft_hyphen = true;
                        }
                        "lastRenderedPageBreak" => ignore_last_rendered_page_break(grandchild)?,
                        "sym" | "object" => return Err(unsupported()),
                        _ => return Err(unsupported()),
                    }
                }
                if handled_field
                    && (caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || vanish
                        || small_caps
                        || w_scale_pct != 100)
                {
                    return Err(unsupported());
                }
                if reverse_next_run {
                    if handled_field
                        || !saw_text
                        || caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || vanish
                        || small_caps
                        || w_scale_pct != 100
                        || highlight.is_some()
                        || underline != UnderlineKind::None
                        || strike != StrikeKind::None
                        || em != EmKind::None
                        || outline
                        || fonts.cs_on
                    {
                        // Official bdo=rtl was measured on a plain run only.
                        return Err(unsupported());
                    }
                    if !bdo_rtl_text_allowed(&pending_text) {
                        return Err(unsupported());
                    }
                    pending_text = pending_text.chars().rev().collect();
                    reverse_next_run = false;
                }
                if dir_rtl_noop {
                    if handled_field
                        || !saw_text
                        || caps
                        || spacing_twip != 0
                        || has_no_break_hyphen
                        || has_soft_hyphen
                        || vert_align != VertAlign::Baseline
                        || vanish
                        || small_caps
                        || w_scale_pct != 100
                        || highlight.is_some()
                        || underline != UnderlineKind::None
                        || strike != StrikeKind::None
                        || em != EmKind::None
                        || outline
                        || fonts.cs_on
                    {
                        return Err(unsupported());
                    }
                    if !bidi_text_allowed(&pending_text) {
                        return Err(unsupported());
                    }
                    dir_rtl_noop = false;
                }
                if !handled_field && saw_text {
                    push_resolved_text(
                        parts,
                        pending_text,
                        sz,
                        &fonts,
                        color,
                        color_set,
                        bold,
                        bold_set,
                        italic,
                        italic_set,
                        sz_set,
                        fonts_set,
                        caps,
                        spacing_twip,
                        has_no_break_hyphen,
                        has_soft_hyphen,
                        vert_align,
                        vanish,
                        small_caps,
                        w_scale_pct,
                        highlight,
                        underline,
                        strike,
                        em,
                        outline,
                    )?;
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if open.is_some() {
        return Err(unsupported());
    }
    if reverse_next_run || dir_rtl_noop {
        return Err(unsupported());
    }
    Ok(())
}

fn push_run_parts(
    pkg: &Package,
    doc_part: &str,
    run: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let mut sz = DEFAULT_SZ;
    let mut fonts = defaults.clone();
    let mut color = [0u8, 0, 0];
    let mut color_set = false;
    let mut bold = false;
    let mut bold_set = false;
    let mut italic = false;
    let mut italic_set = false;
    let mut sz_set = false;
    let mut fonts_set = false;
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    let _has_no_break_hyphen = false;
    let _has_soft_hyphen = false;
    let mut pending_text = String::new();
    let mut saw_text = false;
    for child in run.element_children() {
        match child.local_name() {
            "rPr" => parse_plain_rpr(
                child,
                &mut sz,
                &mut fonts,
                &mut color,
                &mut color_set,
                &mut bold,
                &mut bold_set,
                &mut italic,
                &mut italic_set,
                &mut sz_set,
                &mut fonts_set,
                &mut caps,
                &mut spacing_twip,
                &mut vert_align,
                &mut vanish,
                &mut small_caps,
                &mut w_scale_pct,
                &mut highlight,
                &mut underline,
                &mut strike,
                &mut em,
                &mut outline,
                None,
            )?,
            "t" => {
                saw_text = true;
                pending_text.push_str(&element_text(child));
            }
            "drawing" => {
                if saw_text {
                    if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
                        return Err(unsupported());
                    }
                    if !pending_text.is_empty() {
                        parts.push(InlinePart::Text {
                            text: std::mem::take(&mut pending_text),
                            sz,
                            fonts: fonts.clone(),
                            color,
                            color_set,
                            bold,
                            bold_set,
                            italic,
                            italic_set,
                            sz_set,
                            fonts_set,
                            super_script: false,
                            line_sz: sz,
                            char_spacing_twip: 0,
                            has_no_break_hyphen: false,
                            has_soft_hyphen: false,
                            vert_align: VertAlign::Baseline,
                            w_scale_pct: 100,
                            highlight: None,
                            underline: UnderlineKind::None,
                            strike: StrikeKind::None,
                            em: EmKind::None,
                            outline: false,
                        });
                    }
                    saw_text = false;
                }
                match parse_drawing(pkg, doc_part, child, dpi)? {
                    DrawnPic::Inline {
                        cx_emu,
                        cy_emu,
                        width_px,
                        height_px,
                        rgba,
                    } => parts.push(InlinePart::Image {
                        cx_emu,
                        cy_emu,
                        width_px,
                        height_px,
                        rgba,
                    }),
                    DrawnPic::Float(img) => floats.push(attach_precede(img, parts, dpi)?),
                }
            }
            "tab" | "br" | "cr" | "noBreakHyphen" | "softHyphen" | "sym" | "object" | "pict"
            | "fldChar" | "instrText" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    if saw_text {
        if pending_text.chars().any(|ch| ch.is_control() || ch == '\t') {
            return Err(unsupported());
        }
        if !pending_text.is_empty() {
            parts.push(InlinePart::Text {
                text: pending_text,
                sz,
                fonts,
                color,
                color_set,
                bold,
                bold_set,
                italic,
                italic_set,
                sz_set,
                fonts_set,
                super_script: false,
                line_sz: sz,
                char_spacing_twip: 0,
                has_no_break_hyphen: false,
                has_soft_hyphen: false,
                vert_align: VertAlign::Baseline,
                w_scale_pct: 100,
                highlight: None,
                underline: UnderlineKind::None,
                strike: StrikeKind::None,
                em: EmKind::None,
                outline: false,
            });
        }
    }
    Ok(())
}

fn comment_mark_id(el: &Element) -> Result<String, Error> {
    el.attr_local("id")
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(unsupported)
}

fn ruby_part(
    el: &Element,
    fonts: &RunFonts,
    color: [u8; 3],
    bold: bool,
) -> Result<InlinePart, Error> {
    Ok(InlinePart::Ruby {
        spec: super::ruby_paint::parse_ruby(el)?,
        fonts: fonts.clone(),
        color,
        bold,
        italic: false,
    })
}

fn parse_omath_para(el: &Element) -> Result<InlinePart, Error> {
    let mut jc = Some(AlignPara::Center);
    let mut om = None;
    for child in el.element_children() {
        match child.local_name() {
            "oMathParaPr" => {
                if let Some(jc_el) = child.child_by_local("jc") {
                    let val = jc_el.attr_local("val").unwrap_or("center");
                    jc = Some(match val {
                        "left" => AlignPara::Left,
                        "right" => AlignPara::Right,
                        "center" | "centerGroup" => AlignPara::Center,
                        _ => return Err(unsupported()),
                    });
                }
            }
            "oMath" => {
                if om.is_some() {
                    return Err(unsupported());
                }
                om = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    let om = om.ok_or_else(unsupported)?;
    Ok(InlinePart::Math {
        nodes: super::math_expr::nodes_of_omath(om),
        display: true,
        jc,
        sz: DEFAULT_SZ,
    })
}

fn parse_on_off(el: &Element, default_when_absent_val: bool) -> Result<bool, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_val = false;
    let mut result = default_when_absent_val;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" {
            return Err(unsupported());
        }
        if seen_val {
            return Err(unsupported());
        }
        seen_val = true;
        result = match value.as_str() {
            "1" | "true" | "on" => true,
            "0" | "false" | "off" => false,
            _ => return Err(unsupported()),
        };
    }
    Ok(result)
}

fn story_contextual_spacing(para: &StoryPara) -> bool {
    match para {
        StoryPara::Empty(flow) => flow.contextual_spacing,
        StoryPara::Text(text) => text.contextual_spacing,
        StoryPara::Image(img) => img.contextual_spacing,
        StoryPara::Mixed(mixed) => mixed.contextual_spacing,
        StoryPara::Table(_) => false,
    }
}

fn cell_contextual_spacing(para: &CellPara) -> bool {
    match para {
        CellPara::Empty(flow) | CellPara::InCellFloat { flow, .. } => flow.contextual_spacing,
        CellPara::Text(text) => text.contextual_spacing,
        CellPara::Image(img) => img.contextual_spacing,
        CellPara::Mixed(mixed) => mixed.contextual_spacing,
        CellPara::Table(_) => false,
    }
}

fn reject_multi_item_contextual(flagged: bool, n: usize) -> Result<(), Error> {
    // Headers, footers, and table cells: official typo was body text only.
    if flagged && n > 1 {
        return Err(unsupported());
    }
    Ok(())
}

fn para_style_key(style: &Option<String>) -> &str {
    match style {
        Some(s) if s != "Normal" => s.as_str(),
        _ => "Normal",
    }
}

fn body_text_paras(story: &[StoryItem]) -> Option<Vec<&PendingText>> {
    // Official typo: 2, 3, and 4 same-Normal body text paragraphs use the
    // pairwise inter-para gap. Floats or a non-text item stay unmeasured.
    if story.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(story.len());
    for item in story {
        if !item.floats.is_empty() {
            return None;
        }
        match &item.para {
            StoryPara::Text(text) => out.push(text),
            _ => return None,
        }
    }
    Some(out)
}

fn official_two_text_inter_para_gap(prev: &PendingText, next: &PendingText) -> i64 {
    // Official typo, adjacent same-style body text paragraphs (omitted pStyle
    // = Normal), measured on 2, 3, and 4 paragraphs: the gap is max(after,
    // before). If the following paragraph has contextualSpacing, its before
    // is ignored for that gap. If the previous paragraph has contextualSpacing,
    // its after is subtracted from the gap, never below zero. CS with 0
    // before/after is a no-op. Different styles do not apply CS (ECMA); that
    // path uses max only. Each adjacent pair is independent.
    let after = prev.after_twip.max(0);
    let mut before = next.before_twip.max(0);
    let same_normal = para_style_key(&prev.para_style) == "Normal"
        && para_style_key(&next.para_style) == "Normal";
    if same_normal && next.contextual_spacing {
        before = 0;
    }
    let mut gap = after.max(before);
    if same_normal && prev.contextual_spacing {
        gap = gap.saturating_sub(after);
    }
    gap
}

fn first_lead_for_two_body_text(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    at_page_top: bool,
    top_pad: i64,
) -> i64 {
    let before = if body_text_paras(story).is_some() && idx >= 1 && !at_page_top {
        0
    } else {
        line.before_twip.max(0)
    };
    before.saturating_add(top_pad)
}

fn trailing_two_body_text_spacing(line: &PendingText, story: &[StoryItem], idx: usize) -> i64 {
    if let Some(paras) = body_text_paras(story) {
        if idx + 1 < paras.len() {
            return official_two_text_inter_para_gap(paras[idx], paras[idx + 1]);
        }
    }
    line.after_twip.max(0)
}

fn reject_unmeasured_body_contextual(sections: &[(Vec<StoryItem>, &Element)]) -> Result<(), Error> {
    for (items, _) in sections {
        if !items.iter().any(|it| story_contextual_spacing(&it.para)) {
            continue;
        }
        // Official typo: a single short Hello plus CS is a no-op; 2, 3, and 4
        // same-Normal body text paragraphs use the pairwise gap. Frames,
        // borders, and same non-Normal styles stay unmeasured.
        if items.len() == 1 {
            continue;
        }
        let Some(paras) = body_text_paras(items) else {
            return Err(unsupported());
        };
        for p in &paras {
            if p.frame.is_some() || p.pbdr.is_some() {
                return Err(unsupported());
            }
        }
        if paras.len() == 2 {
            let ka = para_style_key(&paras[0].para_style);
            let kb = para_style_key(&paras[1].para_style);
            if ka == kb && ka != "Normal" {
                // Same non-Normal style plus CS was not official-exported as typo.
                return Err(unsupported());
            }
        } else if paras
            .iter()
            .any(|p| para_style_key(&p.para_style) != "Normal")
        {
            return Err(unsupported());
        }
    }
    Ok(())
}

fn explicit_break_segments(text: &str) -> usize {
    text.split(['\n', '\u{0c}', '\u{0e}'])
        .filter(|s| !s.is_empty())
        .count()
        .max(1)
}

fn reject_if_word_wrap_off(off: bool, source: &str, rows: &[String]) -> Result<(), Error> {
    // Official typo: wordWrap on/off is pixel-identical on a short unwrapped
    // Hello. On a wrapping Latin line, val=0 still wraps but breaks mid-word
    // at the line extent (measured). Body text uses wrap_text_lines.
    // Unmeasured stacks (table cells, page/column-break text, float) stay NI.
    if off && rows.len() > explicit_break_segments(source) {
        return Err(unsupported());
    }
    Ok(())
}

fn reject_unmeasured_ppr_noops(
    flow: &ParaFlow,
    parts: &[InlinePart],
    indent: i64,
) -> Result<(), Error> {
    let mut texts = String::new();
    let mut default_plain = true;
    let mut special = false;
    let mut text_parts = 0usize;
    for part in parts {
        match part {
            InlinePart::Text {
                text,
                line_sz,
                vert_align,
                w_scale_pct,
                char_spacing_twip,
                ..
            } => {
                text_parts += 1;
                texts.push_str(text);
                if *line_sz != DEFAULT_SZ
                    || *vert_align != VertAlign::Baseline
                    || *w_scale_pct != 100
                    || *char_spacing_twip != 0
                {
                    default_plain = false;
                }
            }
            _ => special = true,
        }
    }
    if flow.pbdr.is_some() {
        if parts.is_empty() || special || text_parts != 1 {
            return Err(unsupported());
        }
        if flow.text_dir_tbrl || !matches!(flow.text_align, TextAlign::None) {
            return Err(unsupported());
        }
    }
    if flow.ea_punct_present && texts.chars().any(is_east_asia_char) {
        return Err(unsupported());
    }
    if flow.adjust_right_ind {
        let non_left = !matches!(flow.jc, None | Some(AlignPara::Left));
        if flow.indent_right != 0 || non_left {
            return Err(unsupported());
        }
    }
    if !matches!(flow.text_align, TextAlign::None) && !parts.is_empty() {
        // Official typo: center/top/bottom is a no-op on measured auto and
        // atLeast short Hello (240/360/480 auto; 480/720/960 atLeast). On
        // exact line spacing, typo baseline shifts by a measured dy
        // (default 11 pt short Latin). Other line rules stay NI.
        let ok_line = matches!(
            flow.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240 | 360 | 480
            } | LineSpacing::AtLeast(480 | 720 | 960)
                | LineSpacing::Exact(_)
        );
        if !ok_line || !default_plain || special || text_parts != 1 {
            return Err(unsupported());
        }
    }
    if flow.text_dir_tbrl && !parts.is_empty() {
        // Official tbRl is a no-op only on a short unwrapped default 11 pt Latin Hello.
        if !matches!(
            flow.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        ) {
            return Err(unsupported());
        }
        if !default_plain || special || text_parts != 1 {
            return Err(unsupported());
        }
        if texts.chars().any(is_east_asia_char) {
            return Err(unsupported());
        }
        if texts.contains('\t')
            || texts.contains('\n')
            || texts.contains('\u{0c}')
            || texts.contains('\u{0e}')
        {
            return Err(unsupported());
        }
        let non_left = !matches!(flow.jc, None | Some(AlignPara::Left));
        if indent != 0 || flow.indent_right != 0 || flow.indent_first_delta != 0 || non_left {
            return Err(unsupported());
        }
    }
    Ok(())
}

fn accept_dir(el: &Element) -> Result<bool, Error> {
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    match el.attr_local("val").unwrap_or("") {
        "ltr" => Ok(false),
        "rtl" => Ok(true),
        _ => Err(unsupported()),
    }
}

fn accept_bdo(el: &Element) -> Result<bool, Error> {
    // Official bdo=ltr is typo-identical to omitted. Official bdo=rtl reverses
    // the contained characters in the same typo box; glyphs are not mirrored.
    if el.attrs.iter().any(|(name, _)| local_of(name) != "val") {
        return Err(unsupported());
    }
    match el.attr_local("val").unwrap_or("") {
        "ltr" => Ok(false),
        "rtl" => Ok(true),
        _ => Err(unsupported()),
    }
}

fn para_jc_is_left_or_default(p: &Element) -> bool {
    let Some(ppr) = p.child_by_local("pPr") else {
        return true;
    };
    let Some(jc) = ppr.child_by_local("jc") else {
        return true;
    };
    matches!(jc.attr_local("val").unwrap_or(""), "" | "left" | "start")
}

fn bdo_rtl_text_allowed(text: &str) -> bool {
    // Official ExportAsFixedFormat: short unwrapped left runs reverse in the
    // same typo box (glyphs not mirrored). Measured: Latin letters, spaces,
    // '!', ',', ASCII digits, and CJK (你好→好你). Do not invent other punct.
    !text.is_empty()
        && text.chars().all(|ch| {
            ch.is_ascii_alphabetic()
                || ch.is_ascii_digit()
                || ch == ' '
                || ch == '!'
                || ch == ','
                || is_east_asia_char(ch)
        })
}

fn accept_named_wrapper(el: &Element, required: &[&str]) -> Result<(), Error> {
    let mut seen = vec![false; required.len()];
    for (name, value) in el.attrs.iter() {
        let local = local_of(name);
        match required.iter().position(|item| *item == local) {
            Some(i) if !value.is_empty() && !seen[i] => seen[i] = true,
            _ => return Err(unsupported()),
        }
    }
    if seen.iter().any(|ok| !*ok) {
        return Err(unsupported());
    }
    Ok(())
}

fn accept_headers_noop(el: &Element) -> Result<(), Error> {
    // Official headers (omitted val, empty val, or val=h1) on a short
    // one-cell Hello table is a no-op. Accessibility header packing is
    // not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (name, _value) in el.attrs.iter() {
        if local_of(name) != "val" || seen {
            return Err(unsupported());
        }
        seen = true;
    }
    Ok(())
}

fn accept_tblp_pr_noop(el: &Element) -> Result<(), Error> {
    // Official empty tblpPr, or the measured zero form (distances 0,
    // vertAnchor=text, horzAnchor=margin, tblpX/tblpY 0), is a no-op on
    // this short first/only-page one-cell Hello table. Other floating-table
    // packing is not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "leftFromText" | "rightFromText" | "topFromText" | "bottomFromText" | "tblpX"
            | "tblpY" => {
                if value != "0" {
                    return Err(unsupported());
                }
            }
            "vertAnchor" => {
                if value != "text" {
                    return Err(unsupported());
                }
            }
            "horzAnchor" => {
                if value != "margin" {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_background_auto(el: &Element) -> Result<(), Error> {
    // Official color=auto on a short Hello (and on a one-cell Hello table page)
    // is a no-op. Official empty background, themeColor=none, and color=auto
    // plus themeColor=none on a short Hello are also no-ops. FFFFFF has a
    // 1-channel official-PDF edge residual and is not invented. Colored
    // backgrounds and other themeColor values are not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut color = None;
    let mut theme = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "color" => {
                if color.is_some() || value != "auto" {
                    return Err(unsupported());
                }
                color = Some(value);
            }
            "themeColor" => {
                if theme.is_some() || value != "none" {
                    return Err(unsupported());
                }
                theme = Some(value);
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_track_change(el: &Element) -> Result<(), Error> {
    let mut seen_id = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if seen_id || value.is_empty() {
                    return Err(unsupported());
                }
                seen_id = true;
            }
            "author" | "date" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen_id {
        return Err(unsupported());
    }
    Ok(())
}

fn ignore_pr_change(el: &Element, inner: &str) -> Result<(), Error> {
    accept_track_change(el)?;
    let mut kids = el.element_children();
    let child = kids.next().ok_or_else(unsupported)?;
    if kids.next().is_some() || child.local_name() != inner {
        return Err(unsupported());
    }
    Ok(())
}

fn ignore_cell_track(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    accept_track_change(el)
}

fn ignore_cell_merge(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_id = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "id" => {
                if seen_id || value.is_empty() {
                    return Err(unsupported());
                }
                seen_id = true;
            }
            "author" | "date" => {}
            "vMerge" | "vMergeOrig" if value == "cont" || value == "rest" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen_id {
        return Err(unsupported());
    }
    Ok(())
}

fn accept_textbox_tight_wrap(el: &Element) -> Result<(), Error> {
    // Official Export of these values on a short body Hello is a no-op.
    // Tight wrap inside a text box is not invented.
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (name, value) in el.attrs.iter() {
        if local_of(name) != "val" || seen {
            return Err(unsupported());
        }
        seen = true;
        match value.as_str() {
            "none" | "allLines" | "firstAndLastLine" | "firstLineOnly" | "lastLineOnly" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen {
        return Err(unsupported());
    }
    Ok(())
}

fn accept_empty_tabs(el: &Element) -> Result<(), Error> {
    // Official empty tabs on a short Hello is a no-op. Custom tab packing is not invented.
    if !el.attrs.is_empty() || el.element_children().next().is_some() {
        return Err(unsupported());
    }
    Ok(())
}

fn accept_num_pr(el: &Element, flow: &mut ParaFlow) -> Result<(), Error> {
    // Official Export of numPr without a numId on a short Latin Hello is a no-op.
    // A numId applies list packing from numbering.xml.
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    let mut num_id: Option<u32> = None;
    let mut ilvl: Option<u32> = None;
    for child in el.element_children() {
        match child.local_name() {
            "ilvl" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    let n: u32 = value.parse().map_err(|_| unsupported())?;
                    if n > 8 {
                        return Err(unsupported());
                    }
                    // Without a numId, only ilvl=0 stays the official no-op.
                    ilvl = Some(n);
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numId" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    num_id = Some(value.parse().map_err(|_| unsupported())?);
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "numberingChange" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_id = false;
                for (name, value) in child.attrs.iter() {
                    match local_of(name) {
                        "id" => {
                            if seen_id || value.is_empty() {
                                return Err(unsupported());
                            }
                            seen_id = true;
                        }
                        "author" | "date" | "original" => {}
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_id {
                    return Err(unsupported());
                }
            }
            "ins" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                accept_track_change(child)?;
            }
            _ => return Err(unsupported()),
        }
    }
    if let Some(id) = num_id {
        flow.num_id = Some(id);
        flow.ilvl = ilvl.unwrap_or(0);
    } else if ilvl.is_some_and(|n| n != 0) {
        // Official ilvl-only no-op was measured only for val=0.
        return Err(unsupported());
    }
    Ok(())
}

fn accept_tbl_pr_ex_noop(el: &Element) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    for child in el.element_children() {
        if child.local_name() != "tblPrExChange" {
            return Err(unsupported());
        }
        ignore_pr_change(child, "tblPrEx")?;
    }
    Ok(())
}

/// Official Export of these wrappers on a short Latin Hello is a no-op, except
/// `del`, which official omits entirely (no revision chrome). Official `bdo`
/// val=rtl reverses the contained characters in the same typo box; that packing
/// is applied in push_para_parts_with_fields, not invented as a glyph mirror.
fn unwrap_inline_markup(el: &Element) -> Result<Option<Vec<&Element>>, Error> {
    Ok(Some(match el.local_name() {
        "dir" => {
            // Official typo of dir=ltr/rtl on a short Latin Hello is handled
            // in push_para_parts_with_fields; unwrap here so the pre-walk
            // sees the inner run.
            let _ = accept_dir(el)?;
            el.element_children().collect()
        }
        "bdo" => {
            let _ = accept_bdo(el)?;
            el.element_children().collect()
        }
        "smartTag" | "customXml" => {
            accept_named_wrapper(el, &["uri", "element"])?;
            let pr_name = if el.local_name() == "smartTag" {
                "smartTagPr"
            } else {
                "customXmlPr"
            };
            let mut out = Vec::new();
            for child in el.element_children() {
                if child.local_name() == pr_name {
                    accept_wrapper_pr(child)?;
                } else {
                    out.push(child);
                }
            }
            out
        }
        "hyperlink" => {
            accept_hyperlink_paint(el)?;
            el.element_children().collect()
        }
        "ins" | "moveTo" | "conflictIns" | "conflictDel" => {
            accept_track_change(el)?;
            el.element_children().collect()
        }
        "del" | "moveFrom" => {
            // Official Export omits deleted and moveFrom text; markup paint is not invented.
            accept_track_change(el)?;
            Vec::new()
        }
        _ => return Ok(None),
    }))
}

fn accept_wrapper_pr(el: &Element) -> Result<(), Error> {
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    for child in el.element_children() {
        if child.local_name() != "attr" || child.element_children().next().is_some() {
            return Err(unsupported());
        }
        let mut name = false;
        let mut val = false;
        for (n, value) in child.attrs.iter() {
            match local_of(n) {
                "name" if !value.is_empty() && !name => name = true,
                "val" if !val => val = true,
                _ => return Err(unsupported()),
            }
        }
        if !name || !val {
            return Err(unsupported());
        }
    }
    Ok(())
}

fn accept_hyperlink_paint(el: &Element) -> Result<(), Error> {
    // Official Export unwraps anchor-only links and r:id+tooltip links to their
    // children. No underline or theme color is invented.
    let mut target = false;
    for (n, value) in el.attrs.iter() {
        match local_of(n) {
            "anchor" | "id" if !value.is_empty() => target = true,
            "tooltip" => {}
            _ => return Err(unsupported()),
        }
    }
    if !target {
        return Err(unsupported());
    }
    Ok(())
}

fn unwrap_block_markup(el: &Element) -> Result<Option<Vec<&Element>>, Error> {
    Ok(Some(match el.local_name() {
        "ins" | "moveTo" => {
            accept_track_change(el)?;
            block_track_paragraphs(el)?
        }
        "moveFrom" => {
            // Official Export omits block moveFrom text; markup paint is not invented.
            // Block-level del was official-unopenable and is not invented.
            accept_track_change(el)?;
            let _ = block_track_paragraphs(el)?;
            Vec::new()
        }
        _ => return Ok(None),
    }))
}

fn block_track_paragraphs<'a>(el: &'a Element) -> Result<Vec<&'a Element>, Error> {
    let kids: Vec<&'a Element> = el.element_children().collect();
    if kids.is_empty() || kids.iter().any(|child| child.local_name() != "p") {
        return Err(unsupported());
    }
    Ok(kids)
}

fn ignore_custom_xml_range(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "customXmlInsRangeStart"
        | "customXmlDelRangeStart"
        | "customXmlMoveFromRangeStart"
        | "customXmlMoveToRangeStart" => {
            let mut id = false;
            for (n, value) in el.attrs.iter() {
                match local_of(n) {
                    "id" => {
                        if id || value.is_empty() {
                            return Err(unsupported());
                        }
                        id = true;
                    }
                    "author" | "date" => {}
                    _ => return Err(unsupported()),
                }
            }
            if !id {
                return Err(unsupported());
            }
        }
        "customXmlInsRangeEnd"
        | "customXmlDelRangeEnd"
        | "customXmlMoveFromRangeEnd"
        | "customXmlMoveToRangeEnd" => {
            let mut id = false;
            for (n, value) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id || value.is_empty() {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

fn ignore_move_range(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "moveFromRangeStart" | "moveToRangeStart" => {
            let mut id = false;
            let mut name = false;
            for (n, _) in el.attrs.iter() {
                match local_of(n) {
                    "id" => id = true,
                    "name" => name = true,
                    "author" | "date" => {}
                    _ => return Err(unsupported()),
                }
            }
            if !id || !name {
                return Err(unsupported());
            }
        }
        "moveFromRangeEnd" | "moveToRangeEnd" => {
            let mut id = false;
            for (n, _) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

fn ignore_bookmark(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    match el.local_name() {
        "bookmarkStart" => {
            let mut id = false;
            let mut name = false;
            for (n, _) in el.attrs.iter() {
                match local_of(n) {
                    "id" => id = true,
                    "name" => name = true,
                    _ => return Err(unsupported()),
                }
            }
            if !id || !name {
                return Err(unsupported());
            }
        }
        "bookmarkEnd" => {
            let mut id = false;
            for (n, _) in el.attrs.iter() {
                if local_of(n) != "id" {
                    return Err(unsupported());
                }
                if id {
                    return Err(unsupported());
                }
                id = true;
            }
            if !id {
                return Err(unsupported());
            }
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}

fn ignore_proof_err(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen = false;
    for (n, v) in el.attrs.iter() {
        if local_of(n) != "type" {
            return Err(unsupported());
        }
        if seen {
            return Err(unsupported());
        }
        seen = true;
        match v.as_str() {
            "spellStart" | "spellEnd" | "gramStart" | "gramEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if !seen {
        return Err(unsupported());
    }
    Ok(())
}

fn ignore_last_rendered_page_break(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() || !el.attrs.is_empty() {
        return Err(unsupported());
    }
    Ok(())
}

fn reject_unmeasured_mirror_indents(
    line: &PendingText,
    page_index: usize,
    n_rows: usize,
) -> Result<(), Error> {
    if !line.mirror_indents {
        return Ok(());
    }
    // Official typo: short unwrapped left-aligned Hello with left/right/firstLine.
    // Odd export pages (page_index even) are typo-identical to the same indent
    // without mirrorIndents. Even pages swap left <-> right; firstLine is kept.
    // pageBreakBefore is allowed so the measured even-page Hello can start a
    // new page. Do not invent wrapping, hanging, or non-left alignment.
    let _ = page_index;
    if n_rows != 1
        || line.indent_first_delta < 0
        || !matches!(line.jc, None | Some(AlignPara::Left))
        || line.bidi
        || line.frame.is_some()
        || line.list_marker.is_some()
    {
        return Err(unsupported());
    }
    Ok(())
}

fn reject_mirror_indents_outside_body(item: &StoryItem) -> Result<(), Error> {
    let measured_body_only = match &item.para {
        StoryPara::Text(t) => {
            t.mirror_indents
                && (t.indent_twip != 0 || t.indent_right != 0 || t.indent_first_delta != 0)
        }
        StoryPara::Empty(flow) => {
            flow.mirror_indents && (flow.indent_right != 0 || flow.indent_first_delta != 0)
        }
        StoryPara::Mixed(_) | StoryPara::Image(_) | StoryPara::Table(_) => false,
    };
    if measured_body_only {
        // Official typo was a body first-page Hello only.
        return Err(unsupported());
    }
    Ok(())
}

fn parse_plain_ppr(
    ppr: &Element,
    indent: &mut i64,
    flow: &mut ParaFlow,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut mirror_indents = false;
    for child in ppr.element_children() {
        match child.local_name() {
            "ind" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    match local {
                        "left" | "start" => *indent = parse_twip(value)?,
                        "right" | "end" => {
                            let n = parse_twip(value)?;
                            if n < 0 {
                                return Err(unsupported());
                            }
                            flow.indent_right = n;
                        }
                        "firstLine" => {
                            let n = parse_twip(value)?;
                            if n < 0 || flow.indent_first_delta < 0 {
                                return Err(unsupported());
                            }
                            flow.indent_first_delta = n;
                        }
                        "hanging" => {
                            let n = parse_twip(value)?;
                            if n < 0 || flow.indent_first_delta > 0 {
                                return Err(unsupported());
                            }
                            flow.indent_first_delta = -n;
                        }
                        "leftChars" | "rightChars" | "startChars" | "endChars" | "hangingChars"
                        | "firstLineChars" => {
                            if value != "0" {
                                return Err(unsupported());
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            "spacing" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut line_val: Option<i64> = None;
                let mut line_rule: Option<String> = None;
                for (name, value) in child.attrs.iter() {
                    let local = local_of(name);
                    match local {
                        "before" => flow.before = parse_twip(value)?,
                        "after" => flow.after = parse_twip(value)?,
                        "beforeAutospacing" | "afterAutospacing" => {
                            if value != "0" {
                                return Err(unsupported());
                            }
                        }
                        "line" => {
                            let n = parse_twip(value)?;
                            if n <= 0 {
                                return Err(unsupported());
                            }
                            line_val = Some(n);
                        }
                        "lineRule" => line_rule = Some(value.to_string()),
                        _ => return Err(unsupported()),
                    }
                }
                let rule = line_rule.as_deref().unwrap_or("auto");
                flow.line = match (line_val, rule) {
                    (None, "auto") => LineSpacing::default(),
                    (Some(v), "auto") => {
                        let two_hundred_fortieths = u32::try_from(v).map_err(|_| unsupported())?;
                        if two_hundred_fortieths == 0 {
                            return Err(unsupported());
                        }
                        LineSpacing::Auto {
                            two_hundred_fortieths,
                        }
                    }
                    (Some(v), "exact") => LineSpacing::Exact(v),
                    (Some(v), "atLeast") => LineSpacing::AtLeast(v),
                    _ => return Err(unsupported()),
                };
            }
            "jc" => {
                flow.jc = Some(parse_jc_val(child.attr_local("val").unwrap_or("left"))?);
            }
            "pageBreakBefore" => {
                flow.page_break_before = parse_on_off(child, true)?;
            }
            "keepNext" => {
                flow.keep_next = parse_on_off(child, true)?;
            }
            "keepLines" => {
                flow.keep_lines = parse_on_off(child, true)?;
            }
            "widowControl" => {
                // Word 缺省开启孤行/寡行控制；显式 val="0" 关闭后仍导出。
                flow.widow_control = parse_on_off(child, true)?;
            }
            "autoSpaceDE" => {
                flow.auto_space.de = parse_on_off(child, true)?;
            }
            "autoSpaceDN" => {
                flow.auto_space.dn = parse_on_off(child, true)?;
            }
            "adjustRightInd" => {
                flow.adjust_right_ind = parse_on_off(child, true)?;
            }
            "snapToGrid" => {
                let _ = parse_on_off(child, true)?;
            }
            "wordWrap" => {
                flow.word_wrap_off = !parse_on_off(child, true)?;
            }
            "overflowPunct" | "kinsoku" | "topLinePunct" => {
                let _ = parse_on_off(child, true)?;
                flow.ea_punct_present = true;
            }
            "contextualSpacing" => {
                flow.contextual_spacing = parse_on_off(child, true)?;
            }
            "outlineLvl" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    if !(0..=8).contains(&n) {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "textAlignment" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    match value.as_str() {
                        "auto" | "baseline" => {}
                        "center" => flow.text_align = TextAlign::Center,
                        "top" => flow.text_align = TextAlign::Top,
                        "bottom" => flow.text_align = TextAlign::Bottom,
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "suppressAutoHyphens" | "suppressLineNumbers" | "suppressOverlap" => {
                let _ = parse_on_off(child, true)?;
            }
            "mirrorIndents" => {
                mirror_indents = parse_on_off(child, true)?;
            }
            "bidi" => {
                // Official bidi=off is typo-identical to omitted. On packs a
                // short unwrapped Latin Hello to the RTL start edge (physical
                // right). jc left/omitted is start; jc=right is end (physical
                // left); jc=center stays center. w:ind left/start is start
                // indent (physical right). Unmeasured stacks stay NI.
                flow.bidi = parse_on_off(child, true)?;
            }
            "pStyle" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    if value.is_empty() {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "cnfStyle" => {
                // Official body-para cnfStyle, including a firstRow bit, is a no-op
                // on a short Latin Hello. Table conditional packing is not invented.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    if value.len() != 12 || !value.bytes().all(|b| b == b'0' || b == b'1') {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "divId" => {
                // Official divId is a no-op on a short Hello without web div layout.
                // webSettings div packing is not invented.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n: i64 = value.parse().map_err(|_| unsupported())?;
                    if n < 0 {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "framePr" => {
                if flow.frame.is_some() {
                    return Err(unsupported());
                }
                flow.frame = parse_para_frame(child)?;
            }
            "pBdr" => {
                flow.pbdr = parse_para_borders(child)?;
            }
            "textDirection" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    match value.as_str() {
                        "lrTb" => {}
                        "tbRl" => flow.text_dir_tbrl = true,
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            // Paragraph-mark rPr does not paint body runs. Official color and 16 pt
            // on the mark are pixel-identical to omitted on a short Latin Hello.
            "numPr" => accept_num_pr(child, flow)?,
            "textboxTightWrap" => accept_textbox_tight_wrap(child)?,
            "shd" => flow.shd_fill = parse_para_shd(child, theme)?,
            "tabs" => accept_empty_tabs(child)?,
            "pPrChange" => {
                // Official Export ignores historic pPr; property-change packing is not invented.
                accept_track_change(child)?;
                let mut kids = child.element_children();
                let inner = kids.next().ok_or_else(unsupported)?;
                if kids.next().is_some() || inner.local_name() != "pPr" {
                    return Err(unsupported());
                }
            }
            "rPr" => {}
            "sectPr" => {}
            _ => return Err(unsupported()),
        }
    }
    flow.mirror_indents = mirror_indents;
    if mirror_indents && flow.indent_first_delta < 0 {
        // Official typo did not lock hanging plus mirrorIndents.
        return Err(unsupported());
    }
    Ok(())
}
fn parse_plain_rpr(
    rpr: &Element,
    sz: &mut u32,
    fonts: &mut RunFonts,
    color: &mut [u8; 3],
    color_set: &mut bool,
    bold: &mut bool,
    bold_set: &mut bool,
    italic: &mut bool,
    italic_set: &mut bool,
    sz_set: &mut bool,
    fonts_set: &mut bool,
    caps: &mut bool,
    spacing_twip: &mut i64,
    vert_align: &mut VertAlign,
    vanish: &mut bool,
    small_caps: &mut bool,
    w_scale_pct: &mut u32,
    highlight: &mut Option<[u8; 3]>,
    underline: &mut UnderlineKind,
    strike: &mut StrikeKind,
    em: &mut EmKind,
    outline: &mut bool,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut sz_cs: Option<u32> = None;
    let mut rtl_on = false;
    let mut cs_seen = false;
    let mut bold_cs: Option<bool> = None;
    let mut italic_cs: Option<bool> = None;
    for child in rpr.element_children() {
        match child.local_name() {
            "sz" => {
                *sz = parse_sz(child)?;
                *sz_set = true;
            }
            "szCs" => sz_cs = Some(parse_sz(child)?),
            "rFonts" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                apply_rfonts_attrs(child, fonts)?;
                *fonts_set = true;
            }
            "color" => {
                *color = parse_run_color(child, theme)?;
                *color_set = true;
            }
            "b" => {
                *bold = parse_on_off(child, true)?;
                *bold_set = true;
            }
            "bCs" => bold_cs = Some(parse_on_off(child, true)?),
            "i" => {
                *italic = parse_on_off(child, true)?;
                *italic_set = true;
            }
            "iCs" => italic_cs = Some(parse_on_off(child, true)?),
            "noProof" => {}
            "lang" => {}
            "snapToGrid" => {
                let _ = parse_on_off(child, true)?;
            }
            "rtl" => {
                // Official rtl=off is typo-identical to omitted. Official rtl=on
                // on a short Latin Hello is typo-identical to w:cs (Times New
                // Roman, 10 pt when szCs is missing).
                rtl_on = parse_on_off(child, true)?;
            }
            "cs" => {
                // Official cs=off is pixel-identical to omitted.
                fonts.cs_on = parse_on_off(child, true)?;
                cs_seen = true;
            }
            // Official outline/shadow/emboss/imprint off is pixel-identical to omitted.
            // Official outline on is a 0.14 pt unfilled glyph stroke in the run color.
            "outline" => {
                *outline = parse_on_off(child, true)?;
            }
            "shadow" | "emboss" | "imprint" => {
                if parse_on_off(child, true)? {
                    return Err(unsupported());
                }
            }
            "eastAsianLayout" => {
                // Official vert=0 combine=0 is a no-op on a short Latin Hello.
                // Combined or vertical packing is not invented.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_vert = false;
                let mut seen_combine = false;
                for (name, value) in child.attrs.iter() {
                    let off = match value.as_str() {
                        "1" | "true" | "on" => false,
                        "0" | "false" | "off" => true,
                        _ => return Err(unsupported()),
                    };
                    match local_of(name) {
                        "vert" => {
                            if seen_vert || !off {
                                return Err(unsupported());
                            }
                            seen_vert = true;
                        }
                        "combine" => {
                            if seen_combine || !off {
                                return Err(unsupported());
                            }
                            seen_combine = true;
                        }
                        _ => return Err(unsupported()),
                    }
                }
                if !seen_vert || !seen_combine {
                    return Err(unsupported());
                }
            }
            "bdr" => {
                // Official run bdr val=nil is pixel-identical to omitted.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    if value != "nil" {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            // Official Export still paints specVanish text, like webHidden.
            "specVanish" => {
                let _ = parse_on_off(child, true)?;
            }
            "effect" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    if value != "none" {
                        return Err(unsupported());
                    }
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "strike" => {
                if parse_on_off(child, true)? {
                    if *strike == StrikeKind::Double {
                        return Err(unsupported());
                    }
                    *strike = StrikeKind::Single;
                }
            }
            "dstrike" => {
                if parse_on_off(child, true)? {
                    if *strike == StrikeKind::Single {
                        return Err(unsupported());
                    }
                    *strike = StrikeKind::Double;
                }
            }
            "em" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    *em = match value.as_str() {
                        "none" => EmKind::None,
                        "dot" => EmKind::Dot,
                        "comma" => EmKind::Comma,
                        "circle" => EmKind::Circle,
                        "underDot" => EmKind::UnderDot,
                        _ => return Err(unsupported()),
                    };
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            // Official ExportAsFixedFormat still paints webHidden text.
            "webHidden" => {
                let _ = parse_on_off(child, true)?;
            }
            "vanish" => *vanish = parse_on_off(child, true)?,
            "caps" => *caps = parse_on_off(child, true)?,
            "smallCaps" => *small_caps = parse_on_off(child, true)?,
            "highlight" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    seen = true;
                    // Official typo: w:highlight typo-identical over a prior shd
                    // fill (either attribute order, including style shd + run
                    // highlight). val=none over a painted shd stays unmeasured.
                    let color = parse_highlight_color(value)?;
                    if let Some(c) = color {
                        *highlight = Some(c);
                    } else if highlight.is_some() {
                        return Err(unsupported());
                    }
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "u" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen {
                        return Err(unsupported());
                    }
                    seen = true;
                    *underline = match value.as_str() {
                        "wave" => UnderlineKind::Wave,
                        "single" => UnderlineKind::Single,
                        "double" => UnderlineKind::Double,
                        "none" => UnderlineKind::None,
                        _ => return Err(unsupported()),
                    };
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "w" => {
                let raw = child.attr_local("val").ok_or_else(unsupported)?;
                let n: u32 = raw.parse().map_err(|_| unsupported())?;
                if !(1..=600).contains(&n) {
                    return Err(unsupported());
                }
                *w_scale_pct = n;
            }
            "vertAlign" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    *vert_align = match value.as_str() {
                        "baseline" => VertAlign::Baseline,
                        "superscript" => VertAlign::Super,
                        "subscript" => VertAlign::Sub,
                        _ => return Err(unsupported()),
                    };
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "spacing" => {
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen_val = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" {
                        return Err(unsupported());
                    }
                    if seen_val {
                        return Err(unsupported());
                    }
                    seen_val = true;
                    let n = parse_twip(value)?;
                    *spacing_twip = n;
                }
                if !seen_val {
                    return Err(unsupported());
                }
            }
            "rStyle" => {
                // Official typo: a missing character style is a no-op. Measured
                // character styles are applied in apply_char_style before this
                // parse so run rPr can overlay them. Footnote/comment/DPF ids
                // stay paint-owned and are not applied from styles.xml.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen || value.is_empty() {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "wCs" => {
                // Official wCs on a short Latin Hello (cs off) is pixel-identical to omitted.
                if child.element_children().next().is_some() {
                    return Err(unsupported());
                }
                let mut seen = false;
                for (name, value) in child.attrs.iter() {
                    if local_of(name) != "val" || seen || value.is_empty() {
                        return Err(unsupported());
                    }
                    seen = true;
                }
                if !seen {
                    return Err(unsupported());
                }
            }
            "shd" => {
                // Official typo: run shd val=clear with an RGB or theme fill
                // uses the same typo line box as highlight (Hello: 72.02,
                // 72.0, 95.18, 85.46 pt). clear/nil/auto stays a no-op.
                // Paragraph and character style rPr shd typo-identical to a
                // body run shd. Official typo: highlight wins over shd
                // (either attribute order; also style highlight + run shd,
                // and style shd + run highlight).
                if let Some(color) = parse_para_shd(child, theme)? {
                    if highlight.is_none() {
                        *highlight = Some(color);
                    }
                }
            }
            "oMath" => {
                // Official oMath val=0 on a short Latin Hello is pixel-identical to omitted.
                // On packing is not invented.
                if parse_on_off(child, true)? {
                    return Err(unsupported());
                }
            }
            "rPrChange" => {
                // Official Export ignores historic rPr; property-change packing is not invented.
                accept_track_change(child)?;
                let mut kids = child.element_children();
                let inner = kids.next().ok_or_else(unsupported)?;
                if kids.next().is_some() || inner.local_name() != "rPr" {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if rtl_on {
        if cs_seen && !fonts.cs_on {
            // Official rtl on plus explicit cs=off was not measured.
            return Err(unsupported());
        }
        fonts.cs_on = true;
    }
    if fonts.cs_on {
        // Official cs on uses szCs (10 pt / sz=20 when szCs is missing, even if
        // Latin w:sz is 14 or 28 pt), the cs font slot (Times New Roman when
        // rFonts/@cs is missing; ascii/hAnsi is ignored), and bCs/iCs (Latin
        // w:b / w:i are ignored). Typo baseline is the face typo ascent at that
        // size; a baseline shift is not invented.
        *sz = sz_cs.unwrap_or(DEFAULT_CS_SZ);
        *sz_set = true;
        *bold = bold_cs.unwrap_or(false);
        *bold_set = true;
        *italic = italic_cs.unwrap_or(false);
        *italic_set = true;
        if fonts.cs.is_empty() {
            fonts.ascii = DEFAULT_CS_FONT.into();
        } else {
            fonts.ascii = fonts.cs.clone();
        }
    } else {
        if let Some(other) = bold_cs {
            if *bold_set {
                if other != *bold {
                    return Err(unsupported());
                }
            } else {
                *bold = other;
                *bold_set = true;
            }
        }
        if let Some(other) = italic_cs {
            if *italic_set {
                if other != *italic {
                    return Err(unsupported());
                }
            } else {
                *italic = other;
                *italic_set = true;
            }
        }
        if let Some(other) = sz_cs {
            if other != *sz {
                return Err(unsupported());
            }
        }
    }
    if *vert_align != VertAlign::Baseline {
        if matches!(*vert_align, VertAlign::Super | VertAlign::Sub) {
            // Official Super/Sub y-offset is a measured lookup, not every size.
            let _ = vert_align_script_shift_twip(*sz, *vert_align)?;
        } else if *sz != DEFAULT_SZ {
            return Err(unsupported());
        }
        if *caps || *spacing_twip != 0 {
            return Err(unsupported());
        }
        if *italic_set && *italic {
            return Err(unsupported());
        }
        if *bold_set && *bold {
            return Err(unsupported());
        }
    }
    if *vanish && (*caps || *spacing_twip != 0 || *vert_align != VertAlign::Baseline || *small_caps)
    {
        return Err(unsupported());
    }
    if *small_caps {
        if *caps || *spacing_twip != 0 || *vert_align != VertAlign::Baseline {
            return Err(unsupported());
        }
        if *italic_set && *italic {
            return Err(unsupported());
        }
        if *bold_set && *bold {
            return Err(unsupported());
        }
    }
    if *w_scale_pct != 100 {
        if *caps
            || *small_caps
            || *spacing_twip != 0
            || *vert_align != VertAlign::Baseline
            || *vanish
        {
            return Err(unsupported());
        }
        if *italic_set && *italic {
            return Err(unsupported());
        }
        if *bold_set && *bold {
            return Err(unsupported());
        }
    }
    if *underline == UnderlineKind::Wave {
        if *sz != DEFAULT_SZ && *sz != 28 {
            return Err(unsupported());
        }
        if *w_scale_pct != 100
            || *caps
            || *small_caps
            || *vert_align != VertAlign::Baseline
            || *vanish
        {
            return Err(unsupported());
        }
    }
    if *underline == UnderlineKind::Double && *sz != DEFAULT_SZ && *sz != 28 && *sz != 56 {
        return Err(unsupported());
    }
    // Official ExportAsFixedFormat: strike/dstrike stacked with single, double,
    // or wave underline keeps the typo origin and uses the same slots as each
    // mark alone (measured unwrapped left Hello at 11/14/16/28 pt for single,
    // 11/14/28 pt for double, 11/14 pt for wave; run color; firstLine only
    // shifts x). Do not invent a shifted stack. Extra typography stacked with
    // both marks is rejected in push_resolved_text.
    if *strike != StrikeKind::None
        && (*w_scale_pct != 100
            || *caps
            || *small_caps
            || *vert_align != VertAlign::Baseline
            || *vanish)
    {
        return Err(unsupported());
    }
    Ok(())
}

fn parse_highlight_color(val: &str) -> Result<Option<[u8; 3]>, Error> {
    // Official ExportAsFixedFormat typo-band fill mode (96 dpi). Do not
    // invent unmeasured ST_HighlightColor values or a CSS/ECMA palette
    // that differs from these official RGB (darkBlue 0,0,138 not 139;
    // darkGreen 0,99,0; lightGray 210,210,210).
    Ok(Some(match val {
        "yellow" => [255, 255, 0],
        "green" => [0, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "blue" => [0, 0, 255],
        "red" => [255, 0, 0],
        "darkBlue" => [0, 0, 138],
        "darkCyan" => [0, 138, 138],
        "darkGreen" => [0, 99, 0],
        "darkMagenta" => [128, 0, 128],
        "darkRed" => [138, 0, 0],
        "darkYellow" => [128, 128, 0],
        "darkGray" => [169, 169, 169],
        "lightGray" => [210, 210, 210],
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "none" => return Ok(None),
        _ => return Err(unsupported()),
    }))
}

fn parse_sz(el: &Element) -> Result<u32, Error> {
    let raw = el.attr_local("val").ok_or_else(unsupported)?;
    let n: u32 = raw.parse().map_err(|_| unsupported())?;
    if !(2..=3276).contains(&n) {
        return Err(unsupported());
    }
    Ok(n)
}

fn parse_twip(raw: &str) -> Result<i64, Error> {
    raw.parse().map_err(|_| unsupported())
}

fn element_text(el: &Element) -> String {
    let mut out = String::new();
    for node in &el.children {
        if let Node::Text(text) = node {
            out.push_str(text);
        }
    }
    out
}

fn local_of(name: &str) -> &str {
    name.rsplit_once(':')
        .map(|(_, local)| local)
        .unwrap_or(name)
}

fn sect_pr_change_is_plain(el: &Element) -> bool {
    if accept_track_change(el).is_err() {
        return false;
    }
    let kids: Vec<&Element> = el.element_children().collect();
    // Official Export ignores the historic sectPr; packing of those properties is not invented.
    kids.len() == 1 && kids[0].local_name() == "sectPr"
}

fn pg_borders_all_nil(el: &Element) -> bool {
    if !el.attrs.is_empty() {
        return false;
    }
    let mut seen = [false; 4];
    for side in el.element_children() {
        let idx = match side.local_name() {
            "top" => 0,
            "left" => 1,
            "bottom" => 2,
            "right" => 3,
            _ => return false,
        };
        if seen[idx] || side.element_children().next().is_some() {
            return false;
        }
        let mut seen_val = false;
        for (name, value) in side.attrs.iter() {
            if local_of(name) != "val" || seen_val || value != "nil" {
                return false;
            }
            seen_val = true;
        }
        if !seen_val {
            return false;
        }
        seen[idx] = true;
    }
    seen.iter().all(|&ok| ok)
}

fn sect_is_plain(sect: &Element, _has_text: bool) -> bool {
    sect.element_children()
        .all(|child| match child.local_name() {
            "pgSz" | "pgMar" | "type" | "formProt" | "paperSrc" | "textDirection" | "bidi"
            | "rtlGutter" | "pgNumType" | "titlePg" => true,
            // first / even / default 引用均允许；实际绘制按 titlePg / evenAndOddHeaders 选部件。
            "headerReference" | "footerReference" => matches!(
                child.attr_local("type").unwrap_or("default"),
                "default" | "even" | "first"
            ),
            "vAlign" => {
                let val = child.attr_local("val").unwrap_or("top");
                val == "top"
            }
            "cols" => parse_sect_cols_child(child).is_ok(),
            "footnotePr" | "endnotePr" => sect_note_pr_is_plain(child),
            "sectPrChange" => sect_pr_change_is_plain(child),
            "pgBorders" => parse_pg_borders(child).is_ok(),
            _ => false,
        })
}

fn parse_plain_defaults(pkg: &Package, doc_part: &str) -> Result<RunFonts, Error> {
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Err(unsupported());
    };
    let styles = xml::parse(pkg.get(&part)?)?;
    let root = &styles.root;
    let Some(defaults) = root.child_by_local("docDefaults") else {
        return Err(unsupported());
    };
    if let Some(ppr_default) = defaults.child_by_local("pPrDefault") {
        if let Some(ppr) = ppr_default.child_by_local("pPr") {
            if ppr.element_children().next().is_some() {
                return Err(unsupported());
            }
        }
        if ppr_default
            .element_children()
            .any(|el| el.local_name() != "pPr")
        {
            return Err(unsupported());
        }
    }
    let Some(rpr) = defaults
        .child_by_local("rPrDefault")
        .and_then(|el| el.child_by_local("rPr"))
    else {
        return Err(unsupported());
    };
    if rpr.child_by_local("sz").and_then(|el| el.attr_local("val")) != Some("22") {
        return Err(unsupported());
    }
    let mut fonts = RunFonts::default();
    if let Some(rfonts) = rpr.child_by_local("rFonts") {
        // 只读属性，复用 run 解析；缺省值已在 fonts 里。
        parse_plain_rpr_fonts_only(rfonts, &mut fonts)?;
    }
    let Some(normal) = root.element_children().find(|el| {
        el.local_name() == "style"
            && el.attr_local("type") == Some("paragraph")
            && el.attr_local("default") == Some("1")
    }) else {
        return Err(unsupported());
    };
    if let Some(ppr) = normal.child_by_local("pPr") {
        if ppr.element_children().next().is_some() {
            return Err(unsupported());
        }
    }
    Ok(fonts)
}

fn parse_plain_rpr_fonts_only(rfonts: &Element, fonts: &mut RunFonts) -> Result<(), Error> {
    if rfonts.element_children().next().is_some() {
        return Err(unsupported());
    }
    apply_rfonts_attrs(rfonts, fonts)
}

fn apply_rfonts_attrs(rfonts: &Element, fonts: &mut RunFonts) -> Result<(), Error> {
    let mut ascii: Option<String> = None;
    let mut h_ansi: Option<String> = None;
    for (name, value) in rfonts.attrs.iter() {
        let local = local_of(name);
        match local {
            "ascii" => {
                reject_theme_font(value)?;
                ascii = Some(value.to_string());
            }
            "hAnsi" => {
                reject_theme_font(value)?;
                h_ansi = Some(value.to_string());
            }
            "eastAsia" => {
                reject_theme_font(value)?;
                fonts.east_asia = value.to_string();
            }
            "cs" => {
                reject_theme_font(value)?;
                fonts.cs = value.to_string();
            }
            "hint" => {}
            _ => return Err(unsupported()),
        }
    }
    match (ascii, h_ansi) {
        (Some(a), Some(h)) if a != h => return Err(unsupported()),
        (Some(a), _) => fonts.ascii = a,
        (None, Some(h)) => fonts.ascii = h,
        (None, None) => {}
    }
    Ok(())
}

fn page_twip(sect: &Element, local: &str) -> Result<i64, Error> {
    let raw = sect
        .child_by_local("pgSz")
        .and_then(|el| el.attr_local(local))
        .ok_or_else(unsupported)?;
    let n: i64 = raw.parse().map_err(|_| unsupported())?;
    if n <= 0 {
        return Err(unsupported());
    }
    Ok(n)
}

fn margin(sect: &Element, local: &str) -> Result<i64, Error> {
    let Some(mar) = sect.child_by_local("pgMar") else {
        return Ok(1440);
    };
    match mar.attr_local(local) {
        None => Ok(1440),
        Some(raw) => raw.parse().map_err(|_| unsupported()),
    }
}

fn twip_px(twip: i64, dpi: RenderDpi) -> Result<u32, Error> {
    let px = dpi.twip_to_px_round(twip);
    let px = u64::try_from(px).map_err(|_| unsupported())?;
    if !(1..=MAX_PX).contains(&px) {
        return Err(unsupported());
    }
    Ok(px as u32)
}

fn place_comment_balloons(
    pages: &mut [Page],
    comments: &std::collections::HashMap<String, Result<super::comment_paint::CommentDef, ()>>,
    margin_left: i64,
    body_w: i64,
    page_w: i64,
    page_h: i64,
    margin_top: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let band_left = margin_left
        .saturating_add(body_w)
        .saturating_add(COMMENT_GAP_TWIP);
    let band_w = page_w
        .saturating_sub(band_left)
        .saturating_sub(COMMENT_PAD_TWIP);
    if band_w < 200 {
        if pages.iter().any(|p| !p.comment_anchors.is_empty()) {
            return Err(unsupported());
        }
        return Ok(());
    }
    let fonts = RunFonts::default();
    let inner_w = band_w.saturating_sub(COMMENT_PAD_TWIP * 2).max(1);
    for page in pages.iter_mut() {
        let mut seen = std::collections::HashSet::new();
        let mut items: Vec<(String, i64)> = Vec::new();
        for (id, y) in &page.comment_anchors {
            if seen.insert(id.clone()) {
                items.push((id.clone(), *y));
            }
        }
        if items.is_empty() {
            continue;
        }
        let mut y = margin_top;
        for (id, anchor_y) in items {
            let def = match comments.get(&id) {
                Some(Ok(def)) => def,
                Some(Err(())) => return Err(unsupported()),
                None => return Err(unsupported()),
            };
            y = y.max(anchor_y);
            let author = if def.author.trim().is_empty() {
                "Comment".to_string()
            } else {
                def.author.clone()
            };
            let body = def.text.clone();
            let author_rows = wrap_text_lines(
                &author,
                COMMENT_AUTHOR_SZ,
                inner_w,
                dpi,
                &fonts,
                true,
                false,
                false,
            )?;
            let text_rows = if body.trim().is_empty() {
                Vec::new()
            } else {
                wrap_text_lines(
                    &body,
                    COMMENT_TEXT_SZ,
                    inner_w,
                    dpi,
                    &fonts,
                    false,
                    false,
                    false,
                )?
            };
            let author_adv = line_advance_twip(COMMENT_AUTHOR_SZ)?;
            let text_adv = line_advance_twip(COMMENT_TEXT_SZ)?;
            let inner_h = (author_rows.len() as i64)
                .saturating_mul(author_adv)
                .saturating_add((text_rows.len() as i64).saturating_mul(text_adv))
                .max(author_adv);
            let box_h = inner_h
                .saturating_add(COMMENT_PAD_TWIP * 2)
                .max(COMMENT_MARK_TWIP);
            if y.saturating_add(box_h) > page_h.saturating_sub(COMMENT_PAD_TWIP) {
                let lifted = page_h
                    .saturating_sub(COMMENT_PAD_TWIP)
                    .saturating_sub(box_h);
                if lifted < margin_top {
                    return Err(unsupported());
                }
                y = lifted;
            }
            let box_left = band_left;
            page.fills.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: band_w,
                thickness_twip: box_h,
                color: [255, 244, 220],
            });
            let border = [200, 90, 20];
            let thick = 15i64;
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: band_w,
                thickness_twip: thick,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y.saturating_add(box_h).saturating_sub(thick),
                width_twip: band_w,
                thickness_twip: thick,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left,
                top_twip: y,
                width_twip: thick,
                thickness_twip: box_h,
                color: border,
            });
            page.rules.push(RuleBlit {
                left_twip: box_left.saturating_add(band_w).saturating_sub(thick),
                top_twip: y,
                width_twip: thick,
                thickness_twip: box_h,
                color: border,
            });
            let mut ty = y.saturating_add(COMMENT_PAD_TWIP);
            let tx = box_left.saturating_add(COMMENT_PAD_TWIP);
            for row in author_rows {
                let tw = typo_width_twip(&row, COMMENT_AUTHOR_SZ, &fonts, dpi, true, false)?
                    .saturating_add(20)
                    .max(inner_w);
                page.texts.push(TextLine {
                    text: row,
                    sz: COMMENT_AUTHOR_SZ,
                    left_twip: tx,
                    top_twip: ty,
                    body_w_twip: tw,
                    fonts: fonts.clone(),
                    color: [120, 50, 0],
                    bold: true,
                    italic: false,
                    super_script: false,
                    char_spacing_twip: 0,
                    w_scale_pct: 100,
                    underline: UnderlineKind::None,
                    strike: StrikeKind::None,

                    outline: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: AutoSpace::default(),
                });
                ty = ty.saturating_add(author_adv);
            }
            for row in text_rows {
                let tw = typo_width_twip(&row, COMMENT_TEXT_SZ, &fonts, dpi, false, false)?
                    .saturating_add(20)
                    .max(inner_w);
                page.texts.push(TextLine {
                    text: row,
                    sz: COMMENT_TEXT_SZ,
                    left_twip: tx,
                    top_twip: ty,
                    body_w_twip: tw,
                    fonts: fonts.clone(),
                    color: [0, 0, 0],
                    bold: false,
                    italic: false,
                    super_script: false,
                    char_spacing_twip: 0,
                    w_scale_pct: 100,
                    underline: UnderlineKind::None,
                    strike: StrikeKind::None,

                    outline: false,
                    justify: JustifyPaint::None,
                    justify_gap_twip: 0,
                    justify_rem: 0,
                    auto_space: AutoSpace::default(),
                });
                ty = ty.saturating_add(text_adv);
            }
            y = y.saturating_add(box_h).saturating_add(COMMENT_GAP_TWIP);
        }
    }
    Ok(())
}

fn paint_page(layout: &Layout, page: u32) -> Result<Vec<u8>, Error> {
    let idx = (page as usize).saturating_sub(1);
    let (width, height) = layout
        .page_sizes
        .get(idx)
        .copied()
        .ok_or_else(unsupported)?;
    let mut rgb = vec![255u8; (width as usize) * (height as usize) * 3];
    if let Some(page_items) = layout.pages.get(idx) {
        let header = layout.headers.get(idx);
        let footer = layout.footers.get(idx);
        for img in header
            .iter()
            .flat_map(|p| p.images.iter())
            .filter(|img| img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for img in footer
            .iter()
            .flat_map(|p| p.images.iter())
            .filter(|img| img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for img in page_items.images.iter().filter(|img| img.watermark) {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        for tbl in &page_items.tables {
            paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
        }
        for img in page_items
            .images
            .iter()
            .filter(|img| !img.front && !img.watermark)
        {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
        if let Some(header) = layout.headers.get(idx) {
            for fill in &header.fills {
                paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for tbl in &header.tables {
                paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
            }
            for img in header
                .images
                .iter()
                .filter(|img| !img.front && !img.watermark)
            {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
            for line in &header.texts {
                paint_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for line in &header.rotated_texts {
                paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for math in &header.maths {
                super::math_paint::paint_math_blit(&mut rgb, width, height, math, layout.dpi)?;
            }
        }
        if let Some(footer) = layout.footers.get(idx) {
            for fill in &footer.fills {
                paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
            }
            for tbl in &footer.tables {
                paint_table(&mut rgb, width, height, tbl, layout.dpi)?;
            }
            for img in footer
                .images
                .iter()
                .filter(|img| !img.front && !img.watermark)
            {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
            for line in &footer.texts {
                paint_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for line in &footer.rotated_texts {
                paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
            }
            for math in &footer.maths {
                super::math_paint::paint_math_blit(&mut rgb, width, height, math, layout.dpi)?;
            }
        }
        for fill in &page_items.fills {
            paint_rule(&mut rgb, width, height, fill, layout.dpi)?;
        }
        for line in &page_items.texts {
            paint_text(&mut rgb, width, height, line, layout.dpi)?;
        }
        for line in &page_items.rotated_texts {
            paint_rotated_text(&mut rgb, width, height, line, layout.dpi)?;
        }
        for math in &page_items.maths {
            super::math_paint::paint_math_blit(&mut rgb, width, height, math, layout.dpi)?;
        }
        for rule in &page_items.rules {
            paint_rule(&mut rgb, width, height, rule, layout.dpi)?;
        }
        if let Some(header) = layout.headers.get(idx) {
            for img in header.images.iter().filter(|img| img.front) {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
        }
        if let Some(footer) = layout.footers.get(idx) {
            for img in footer.images.iter().filter(|img| img.front) {
                paint_image(&mut rgb, width, height, img, layout.dpi)?;
            }
        }
        for img in page_items.images.iter().filter(|img| img.front) {
            paint_image(&mut rgb, width, height, img, layout.dpi)?;
        }
    }
    encode_png(width, height, &rgb, layout.dpi)
}

fn paint_image(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    img: &ImageBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(img.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(img.top_twip, dpi)? as i32;
    let w = img.width_px as i32;
    let h = img.height_px as i32;
    if !img.watermark && (x0 < 0 || y0 < 0 || x0 + w > page_w as i32 || y0 + h > page_h as i32) {
        return Err(unsupported());
    }
    let src_stride = (img.width_px as usize) * 4;
    let expect = src_stride
        .checked_mul(img.height_px as usize)
        .ok_or_else(unsupported)?;
    if img.rgba.len() != expect {
        return Err(unsupported());
    }
    let opaque = img.rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255);
    for row in 0..img.height_px {
        let src_off = (row as usize) * src_stride;
        let dst_y = (y0 as u32).saturating_add(row);
        let dst_off = (dst_y as usize * page_w as usize + x0 as usize) * 3;
        if opaque {
            for col in 0..img.width_px as usize {
                let s = src_off + col * 4;
                let d = dst_off + col * 3;
                rgb[d..d + 3].copy_from_slice(&img.rgba[s..s + 3]);
            }
        } else {
            for col in 0..img.width_px as usize {
                let s = src_off + col * 4;
                let a = img.rgba[s + 3];
                if a == 0 {
                    continue;
                }
                let d = dst_off + col * 3;
                if a == 255 {
                    rgb[d..d + 3].copy_from_slice(&img.rgba[s..s + 3]);
                    continue;
                }
                let c = u16::from(a);
                let inv = 255 - c;
                for k in 0..3 {
                    let src = u16::from(img.rgba[s + k]);
                    let dst = u16::from(rgb[d + k]);
                    rgb[d + k] = ((src * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
                }
            }
        }
    }
    Ok(())
}

fn paint_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let ascii = open_run_face(line.sz, dpi, &line.fonts.ascii, line.bold, line.italic)?;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let body_w = f64::from(twip_px_unclamped(line.body_w_twip, dpi)?);
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    // Trailing spaces kept on a wrapped typo line may hang past the content
    // box (official line-break space stays on the upper line). Do not fail
    // export for that hang.
    let measured = line.text.trim_end_matches(' ');
    let n_chars = measured.chars().count() as f64;
    let tw = typo_width_mixed(measured, &ascii, east.as_ref()) * scale_x
        + autospace_extra_px(measured, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars;
    if tw > body_w {
        return Err(unsupported());
    }
    let mut x = f64::from(twip_px_unclamped(line.left_twip, dpi)?);
    let y = f64::from(twip_px_unclamped(line.top_twip, dpi)?);
    if line.outline && line.justify != JustifyPaint::None {
        // Official outline+w:w measured; justify stacks stay NI.
        return Err(unsupported());
    }
    if line.outline
        && (line.underline != UnderlineKind::None || line.strike != StrikeKind::None)
        && !matches!(line.sz, DEFAULT_SZ | 28 | 32 | 36 | 40)
    {
        // Official outline plus strike/underline measured at 11/14/16/18/20 pt.
        return Err(unsupported());
    }
    if line.char_spacing_twip == 0 && line.justify == JustifyPaint::None {
        let mut buf = String::new();
        let mut current_is_ea: Option<bool> = None;
        for ch in line.text.chars() {
            let is_ea = is_east_asia_char(ch);
            if current_is_ea != Some(is_ea) && !buf.is_empty() {
                let face = if current_is_ea == Some(true) {
                    east.as_ref().unwrap_or(&ascii)
                } else {
                    &ascii
                };
                let adv = face.typo_width(&buf) * scale_x;
                if line.outline {
                    face.draw_outline(&buf, x, y, line.color, |px, py, color, cov| {
                        let sx = if (scale_x - 1.0).abs() < 1e-12 {
                            px
                        } else {
                            (x + (f64::from(px) - x) * scale_x).round() as i32
                        };
                        blend(rgb, width, height, sx, py, color, cov);
                    });
                } else {
                    face.draw_hscaled(&buf, x, y, scale_x, line.color, |px, py, color, cov| {
                        blend(rgb, width, height, px, py, color, cov);
                    });
                }
                x += adv;
                if let Some(prev) = buf.chars().last() {
                    if autospace_gap_between(prev, ch, line.auto_space) {
                        x += autospace_gap_px(line.sz, dpi);
                    }
                }
                buf.clear();
            }
            current_is_ea = Some(is_ea);
            buf.push(ch);
        }
        if !buf.is_empty() {
            let face = if current_is_ea == Some(true) {
                east.as_ref().unwrap_or(&ascii)
            } else {
                &ascii
            };
            if line.outline {
                face.draw_outline(&buf, x, y, line.color, |px, py, color, cov| {
                    let sx = if (scale_x - 1.0).abs() < 1e-12 {
                        px
                    } else {
                        (x + (f64::from(px) - x) * scale_x).round() as i32
                    };
                    blend(rgb, width, height, sx, py, color, cov);
                });
            } else {
                face.draw_hscaled(&buf, x, y, scale_x, line.color, |px, py, color, cov| {
                    blend(rgb, width, height, px, py, color, cov);
                });
            }
        }
        paint_wave_underline(rgb, width, height, line, &ascii, dpi)?;
        paint_run_bars(rgb, width, height, line, &ascii, dpi)?;
        return Ok(());
    }
    let x0 = x;
    let mut prefix = String::new();
    let chars: Vec<char> = line.text.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        let face = if is_east_asia_char(*ch) {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let extra_px = f64::from(twip_px_unclamped(
            justify_extra_twip_before(line, i, &chars),
            dpi,
        )?);
        let mut xch = x0
            + typo_width_mixed(&prefix, &ascii, east.as_ref()) * scale_x
            + autospace_extra_px(&prefix, line.sz, dpi, line.auto_space)
            + spacing_px * (i as f64)
            + extra_px;
        if let Some(prev) = prefix.chars().last() {
            if autospace_gap_between(prev, *ch, line.auto_space) {
                xch += autospace_gap_px(line.sz, dpi);
            }
        }
        let s = ch.to_string();
        if line.outline {
            // Official outline+spacing (+ optional w:w): hollow glyphs at spaced
            // advances, with the same horizontal scale as filled w:w.
            face.draw_outline(&s, xch, y, line.color, |px, py, color, cov| {
                let sx = if (scale_x - 1.0).abs() < 1e-12 {
                    px
                } else {
                    (xch + (f64::from(px) - xch) * scale_x).round() as i32
                };
                blend(rgb, width, height, sx, py, color, cov);
            });
        } else if line.w_scale_pct != 100 {
            face.draw_hscaled(&s, xch, y, scale_x, line.color, |px, py, color, cov| {
                blend(rgb, width, height, px, py, color, cov);
            });
        } else {
            face.draw(&s, xch, y, line.color, |px, py, color, cov| {
                blend(rgb, width, height, px, py, color, cov);
            });
        }
        prefix.push(*ch);
    }
    paint_wave_underline(rgb, width, height, line, &ascii, dpi)?;
    paint_run_bars(rgb, width, height, line, &ascii, dpi)?;
    Ok(())
}

fn paint_wave_underline(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    ascii: &Face,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.underline != UnderlineKind::Wave {
        return Ok(());
    }
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let n_chars = line.text.chars().count() as f64;
    let tw = typo_width_mixed(&line.text, ascii, east.as_ref()) * scale_x
        + autospace_extra_px(&line.text, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars;
    if tw <= 0.0 {
        return Ok(());
    }
    let x0 = f64::from(twip_px_unclamped(line.left_twip, dpi)?);
    let top = f64::from(twip_px_unclamped(line.top_twip, dpi)?);
    let baseline = top + ascii.typo_ascent_px();
    let dpi_f = dpi.get();
    let (mid_pt, amp_pt) = wave_slot_pt(line.sz);
    let mid = mid_pt * dpi_f / 72.0;
    let amp = amp_pt * dpi_f / 72.0;
    let y_low = baseline + mid - amp / 2.0;
    let y_high = baseline + mid + amp / 2.0;
    let period = 2.4 * dpi_f / 72.0;
    let half = period / 2.0;
    let stroke = 0.24 * dpi_f / 72.0;
    let x1 = x0 + tw;
    let mut x = x0;
    let mut low_to_high = true;
    let mut points: Vec<(f64, f64)> = Vec::new();
    points.push((x, y_low));
    while x + 0.25 < x1 {
        let dest = (x + half).min(x1);
        let tspan = half.max(1e-6);
        let (y_a, y_b) = if low_to_high {
            (y_low, y_high)
        } else {
            (y_high, y_low)
        };
        let samples = 8;
        for i in 1..=samples {
            let t = f64::from(i) / f64::from(samples) * ((dest - x) / tspan);
            // Cubic: p0=x,y_a; c1=x+half/2,y_a; c2=x+half/2,y_b; p3=x+half,y_b
            let p0x = x;
            let p0y = y_a;
            let p1x = x + half / 2.0;
            let p1y = y_a;
            let p2x = x + half / 2.0;
            let p2y = y_b;
            let p3x = x + half;
            let p3y = y_b;
            let u = 1.0 - t;
            let px =
                u * u * u * p0x + 3.0 * u * u * t * p1x + 3.0 * u * t * t * p2x + t * t * t * p3x;
            let py =
                u * u * u * p0y + 3.0 * u * u * t * p1y + 3.0 * u * t * t * p2y + t * t * t * p3y;
            points.push((px.min(x1), py));
        }
        x = dest;
        low_to_high = !low_to_high;
    }
    stroke_poly_aa(rgb, width, height, &points, line.color, stroke);
    Ok(())
}

/// Official wave slots: 11 pt Calibri mid+0.97 amp 0.74; 14 pt Calibri-leading mid+1.80 amp 0.96.
/// Other sizes interpolate those two official points (face residuals are not overfitted).

fn paint_run_bars(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &TextLine,
    ascii: &Face,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if line.strike == StrikeKind::None
        && line.underline != UnderlineKind::Single
        && line.underline != UnderlineKind::Double
    {
        return Ok(());
    }
    let spacing_px = f64::from(line.char_spacing_twip as i32) * dpi.get() / 1440.0;
    let scale_x = f64::from(line.w_scale_pct) / 100.0;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let n_chars = line.text.chars().count() as f64;
    let tw = typo_width_mixed(&line.text, ascii, east.as_ref()) * scale_x
        + autospace_extra_px(&line.text, line.sz, dpi, line.auto_space)
        + spacing_px * n_chars;
    if tw <= 0.0 {
        return Ok(());
    }
    let x0 = f64::from(twip_px_unclamped(line.left_twip, dpi)?);
    let top = f64::from(twip_px_unclamped(line.top_twip, dpi)?);
    let baseline = top + ascii.typo_ascent_px();
    let dpi_f = dpi.get();
    let x1 = x0 + tw;
    if line.strike != StrikeKind::None {
        let (mid_pt, th_pt) = strike_slot_pt(line.sz);
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        match line.strike {
            StrikeKind::Single => fill_rect_aa(
                rgb,
                width,
                height,
                x0,
                mid - th / 2.0,
                x1,
                mid + th / 2.0,
                line.color,
            ),
            StrikeKind::Double => {
                fill_rect_aa(
                    rgb,
                    width,
                    height,
                    x0,
                    mid - th - th / 2.0,
                    x1,
                    mid - th + th / 2.0,
                    line.color,
                );
                fill_rect_aa(
                    rgb,
                    width,
                    height,
                    x0,
                    mid + th - th / 2.0,
                    x1,
                    mid + th + th / 2.0,
                    line.color,
                );
            }
            StrikeKind::None => {}
        }
    }
    if line.underline == UnderlineKind::Single {
        let (mid_pt, th_pt) = underline_single_slot_pt(line.sz);
        let mid = baseline + mid_pt * dpi_f / 72.0;
        let th = th_pt * dpi_f / 72.0;
        fill_rect_aa(
            rgb,
            width,
            height,
            x0,
            mid - th / 2.0,
            x1,
            mid + th / 2.0,
            line.color,
        );
    }
    if line.underline == UnderlineKind::Double {
        let ((m1, t1), (m2, t2)) = underline_double_slots_pt(line.sz)?;
        for (mid_pt, th_pt) in [(m1, t1), (m2, t2)] {
            let mid = baseline + mid_pt * dpi_f / 72.0;
            let th = th_pt * dpi_f / 72.0;
            fill_rect_aa(
                rgb,
                width,
                height,
                x0,
                mid - th / 2.0,
                x1,
                mid + th / 2.0,
                line.color,
            );
        }
    }
    Ok(())
}

fn strike_slot_pt(sz: u32) -> (f64, f64) {
    // Official 11 pt: mid -2.40, thickness 0.72; 14 pt: mid -3.02, thickness 0.96 (from typo baseline).
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        (-2.40, 0.72)
    } else if (pt - 14.0).abs() < 0.01 {
        (-3.02, 0.96)
    } else {
        let t = (pt - 11.0) / 3.0;
        (-2.40 + t * (-0.62), 0.72 + t * 0.24)
    }
}

fn underline_single_slot_pt(sz: u32) -> (f64, f64) {
    // Official 11 pt: mid +1.58, thickness 0.72; 14 pt: mid +2.04, thickness 0.96 (from typo baseline).
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        (1.58, 0.72)
    } else if (pt - 14.0).abs() < 0.01 {
        (2.04, 0.96)
    } else {
        let t = (pt - 11.0) / 3.0;
        (1.58 + t * 0.46, 0.72 + t * 0.24)
    }
}

fn underline_double_slots_pt(sz: u32) -> Result<((f64, f64), (f64, f64)), Error> {
    // Official ExportAsFixedFormat PDF drawing fill rects, typo baseline.
    // 11 pt: mids +0.78 / +2.12, thickness 0.36 each.
    // 14 pt: mids +1.08 / +2.52, thickness 0.48 each.
    // 28 pt: mids +2.04 / +4.44, thickness 0.96 each.
    // Each bar is half the official single thickness at 11/14 pt, but the
    // two mids are not typo-identical to single or to dstrike packing, and
    // 28 pt does not follow an 11-14 linear extension. Do not invent other sizes.
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        Ok(((0.78, 0.36), (2.12, 0.36)))
    } else if (pt - 14.0).abs() < 0.01 {
        Ok(((1.08, 0.48), (2.52, 0.48)))
    } else if (pt - 28.0).abs() < 0.01 {
        Ok(((2.04, 0.96), (4.44, 0.96)))
    } else {
        Err(unsupported())
    }
}

fn fill_rect_aa(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: [u8; 3],
) {
    let (x0, x1) = if x1 >= x0 { (x0, x1) } else { (x1, x0) };
    let (y0, y1) = if y1 >= y0 { (y0, y1) } else { (y1, y0) };
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let xi0 = x0.floor() as i32;
    let yi0 = y0.floor() as i32;
    let xi1 = x1.ceil() as i32;
    let yi1 = y1.ceil() as i32;
    for y in yi0..yi1 {
        for x in xi0..xi1 {
            let ox = overlap_1d(x as f64, x as f64 + 1.0, x0, x1);
            let oy = overlap_1d(y as f64, y as f64 + 1.0, y0, y1);
            let cov = (ox * oy * 255.0).round() as i32;
            if cov > 0 {
                blend(rgb, width, height, x, y, color, cov.clamp(0, 255) as u8);
            }
        }
    }
}

fn overlap_1d(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    let lo = a0.max(b0);
    let hi = a1.min(b1);
    (hi - lo).max(0.0)
}

fn wave_slot_pt(sz: u32) -> (f64, f64) {
    let pt = f64::from(sz) / 2.0;
    if (pt - 11.0).abs() < 0.01 {
        (0.97, 0.74)
    } else if (pt - 14.0).abs() < 0.01 {
        (1.80, 0.96)
    } else {
        let t = (pt - 11.0) / 3.0;
        (0.97 + t * 0.83, 0.74 + t * 0.22)
    }
}

fn stroke_poly_aa(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    points: &[(f64, f64)],
    color: [u8; 3],
    stroke_px: f64,
) {
    if points.len() < 2 {
        return;
    }
    let radius = (stroke_px / 2.0).max(0.35);
    for w in points.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let steps = ((len * 2.0).ceil() as i32).max(1);
        for i in 0..=steps {
            let t = f64::from(i) / f64::from(steps);
            stamp_aa(rgb, width, height, x0 + dx * t, y0 + dy * t, radius, color);
        }
    }
}

fn stamp_aa(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    color: [u8; 3],
) {
    let pad = radius + 1.0;
    let x0 = (cx - pad).floor() as i32;
    let x1 = (cx + pad).ceil() as i32;
    let y0 = (cy - pad).floor() as i32;
    let y1 = (cy + pad).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((f64::from(x) + 0.5 - cx).powi(2) + (f64::from(y) + 0.5 - cy).powi(2)).sqrt();
            if d >= radius + 0.5 {
                continue;
            }
            let cov = if d <= radius - 0.5 {
                255
            } else {
                (((radius + 0.5 - d) * 255.0).round() as i32).clamp(0, 255) as u8
            };
            blend(rgb, width, height, x, y, color, cov);
        }
    }
}

fn paint_rotated_text(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    line: &RotatedTextLine,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let ascii = open_run_face(line.sz, dpi, &line.fonts.ascii, line.bold, line.italic)?;
    let east = if line.fonts.east_asia == line.fonts.ascii {
        None
    } else {
        Some(open_run_face(
            line.sz,
            dpi,
            &line.fonts.east_asia,
            line.bold,
            line.italic,
        )?)
    };
    let body_w = f64::from(twip_px_unclamped(line.body_w_twip, dpi)?);
    if typo_width_mixed(&line.text, &ascii, east.as_ref())
        + autospace_extra_px(&line.text, line.sz, dpi, AutoSpace::default())
        > body_w
    {
        return Err(unsupported());
    }
    let mut x = f64::from(twip_px_unclamped(line.origin_left_twip, dpi)?);
    let mut y = f64::from(twip_px_unclamped(line.origin_top_twip, dpi)?);
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let deg = line.escapement_deg;
    let mut paint_buf =
        |buf: &str, is_ea: Option<bool>, x: &mut f64, y: &mut f64| -> Result<(), Error> {
            if buf.is_empty() {
                return Ok(());
            }
            let face = if is_ea == Some(true) {
                east.as_ref().unwrap_or(&ascii)
            } else {
                &ascii
            };
            let adv = face.typo_width(buf);
            face.draw_cells_rotated(buf, *x, *y, deg, line.color, |px, py, color, cov| {
                blend(rgb, width, height, px, py, color, cov);
            });
            let rad = deg.to_radians();
            *x += adv * rad.cos();
            *y += adv * (-rad.sin());
            Ok(())
        };
    for ch in line.text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            paint_buf(&buf, current_is_ea, &mut x, &mut y)?;
            buf.clear();
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    paint_buf(&buf, current_is_ea, &mut x, &mut y)?;
    Ok(())
}

fn twip_px_unclamped(twip: i64, dpi: RenderDpi) -> Result<u32, Error> {
    let px = dpi.twip_to_px_round(twip);
    u32::try_from(px).map_err(|_| unsupported())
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
    let inv = 255 - c;
    for (k, src) in color.into_iter().enumerate() {
        let dst = u16::from(rgb[i + k]);
        rgb[i + k] = ((u16::from(src) * c + 127) / 255 + (dst * inv + 127) / 255) as u8;
    }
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

fn parse_page_id(id: &str) -> Result<u32, Error> {
    let Some(rest) = id.strip_prefix("page:") else {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    };
    if rest.contains('/') || rest.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    }
    let n: u32 = rest.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        )
    })?;
    if n == 0 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportPageNeedsPage,
            },
            "id",
        ));
    }
    Ok(n)
}

fn emu_twip(emu: i64) -> Result<i64, Error> {
    if emu < 0 {
        return Err(unsupported());
    }
    // 914400 EMU = 1440 twip ? /635?
    Ok(emu / 635)
}

fn emu_px(emu: i64, dpi: RenderDpi) -> Result<u32, Error> {
    if emu <= 0 {
        return Err(unsupported());
    }
    // Word 嵌入图 extent：按请求 DPI 整数截断，不是四舍五入。96 dpi 时与历史 `emu*96/914400` 一致。
    let px = (emu as i128) * (dpi.get() as i128) / 914_400;
    if px < 1 || px > MAX_PX as i128 {
        return Err(unsupported());
    }
    Ok(px as u32)
}

/// ?? `wp:inline` + ??? PNG?? extent ?????????????????
fn ac_choice_drawing(ac: &Element) -> Option<&Element> {
    for child in ac.element_children() {
        if child.local_name() == "Choice" {
            if let Some(drawing) = find_local_desc(child, "drawing") {
                return Some(drawing);
            }
        }
    }
    None
}

fn xfrm_rot_deg(root: &Element) -> Result<f64, Error> {
    let Some(xfrm) = find_local_desc(root, "xfrm") else {
        return Ok(0.0);
    };
    if parse_bool_attr(xfrm.attr_local("flipH"), false)?
        || parse_bool_attr(xfrm.attr_local("flipV"), false)?
    {
        return Err(unsupported());
    }
    let Some(raw) = xfrm.attr_local("rot") else {
        return Ok(0.0);
    };
    if raw == "0" {
        return Ok(0.0);
    }
    let units: i64 = raw.parse().map_err(|_| unsupported())?;
    Ok(units as f64 / 60_000.0)
}

fn px_to_twip(px: i64, dpi: RenderDpi) -> i64 {
    (px as f64 * 1440.0 / dpi.get()).round() as i64
}

fn blend_rgba(dst: &mut [u8], width: u32, height: u32, x: i32, y: i32, color: [u8; 3], cov: u8) {
    if cov == 0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 4;
    if cov == 255 {
        dst[i..i + 3].copy_from_slice(&color);
        dst[i + 3] = 255;
        return;
    }
    let src_a = u16::from(cov);
    let dst_a = u16::from(dst[i + 3]);
    let out_a = src_a + (dst_a * (255 - src_a) + 127) / 255;
    if out_a == 0 {
        dst[i..i + 4].fill(0);
        return;
    }
    for k in 0..3 {
        let src = u32::from(color[k]) * u32::from(src_a);
        let keep = u32::from(dst[i + k]) * u32::from(dst_a) * u32::from(255 - src_a) / 255;
        dst[i + k] = ((src + keep + u32::from(out_a) / 2) / u32::from(out_a)) as u8;
    }
    dst[i + 3] = out_a as u8;
}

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
    if u64::from(out_w).saturating_mul(u64::from(out_h)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    let mut out = vec![0u8; out_w as usize * out_h as usize * 4];
    // 逆旋转：目标像素映射回源（顺时针 θ 的逆是 -θ）。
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

fn is_word_header_part(part: &str) -> bool {
    let name = part
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(part)
        .to_ascii_lowercase();
    name.starts_with("header") && name.ends_with(".xml")
}

fn vml_style_value(style: &str, key: &str) -> Option<String> {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case(key) {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn vml_style_keys_supported(style: &str) -> Result<(), Error> {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, _)) = part.split_once(':') else {
            return Err(unsupported());
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "position" | "width" | "height" | "left" | "top" | "z-index" => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn parse_vml_pt(raw: &str, allow_zero: bool) -> Result<f64, Error> {
    let raw = raw.trim();
    let Some(num) = raw
        .strip_suffix("pt")
        .or_else(|| raw.strip_suffix("PT"))
        .or_else(|| raw.strip_suffix("Pt"))
    else {
        return Err(unsupported());
    };
    let n: f64 = num.trim().parse().map_err(|_| unsupported())?;
    if !n.is_finite() || n < 0.0 || (!allow_zero && n == 0.0) {
        return Err(unsupported());
    }
    Ok(n)
}

fn pt_to_emu_round(pt: f64) -> Result<i64, Error> {
    let emu = (pt * 12_700.0).round();
    if !emu.is_finite() || emu < 0.0 || emu > 1_000_000_000.0 {
        return Err(unsupported());
    }
    Ok(emu as i64)
}

fn first_font_family(raw: &str) -> Result<String, Error> {
    let first = raw.split(',').next().ok_or_else(unsupported)?.trim();
    let name = first.trim_matches(|c| c == '"' || c == '\'').trim();
    if name.is_empty() {
        return Err(unsupported());
    }
    Ok(name.to_string())
}

/// 页眉 `w:pict` 里带 `v:textpath` 的绝对定位文字水印。官方 ExportAsFixedFormat
/// 把无 left/top 的 100pt×50pt 形状放在页左边距与页眉顶距，勾边画出字符串，
/// 不页心居中、不旋转、不冲蚀填色。其它 VML pict 仍 NI。缺 `xmlns:v` 的包
/// 官方打不开，不强制 Export；解析器对未绑定前缀仍可读时按同一排法画。
fn parse_header_vml_textpath_watermark(
    doc_part: &str,
    pict: &Element,
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    if !is_word_header_part(doc_part) {
        return Err(unsupported());
    }
    let mut shape: Option<&Element> = None;
    for child in pict.element_children() {
        match child.local_name() {
            "shape" => {
                if shape.is_some() {
                    return Err(unsupported());
                }
                shape = Some(child);
            }
            "shapetype" | "group" | "rect" | "oval" | "line" | "imagedata" => {
                return Err(unsupported());
            }
            _ => return Err(unsupported()),
        }
    }
    let shape = shape.ok_or_else(unsupported)?;
    for (name, value) in shape.attrs.iter() {
        match local_of(name) {
            "id" | "style" | "type" => {}
            "filled" | "stroked" | "fillcolor" | "strokecolor" | "strokeweight" => {
                return Err(unsupported());
            }
            _ => {
                if !value.is_empty() {
                    return Err(unsupported());
                }
            }
        }
    }
    if let Some(typ) = shape.attr_local("type") {
        let typ = typ.trim();
        if !typ.is_empty() && typ != "#_x0000_t136" {
            return Err(unsupported());
        }
    }
    let style = shape.attr_local("style").ok_or_else(unsupported)?;
    vml_style_keys_supported(style)?;
    let pos = vml_style_value(style, "position").ok_or_else(unsupported)?;
    if !pos.eq_ignore_ascii_case("absolute") {
        return Err(unsupported());
    }
    let width_pt = parse_vml_pt(
        &vml_style_value(style, "width").ok_or_else(unsupported)?,
        false,
    )?;
    let height_pt = parse_vml_pt(
        &vml_style_value(style, "height").ok_or_else(unsupported)?,
        false,
    )?;
    let left_pt = match vml_style_value(style, "left") {
        None => 0.0,
        Some(raw) => parse_vml_pt(&raw, true)?,
    };
    let top_pt = match vml_style_value(style, "top") {
        None => 0.0,
        Some(raw) => parse_vml_pt(&raw, true)?,
    };
    let mut textpath: Option<&Element> = None;
    for child in shape.element_children() {
        match child.local_name() {
            "textpath" => {
                if textpath.is_some() {
                    return Err(unsupported());
                }
                textpath = Some(child);
            }
            _ => return Err(unsupported()),
        }
    }
    let textpath = textpath.ok_or_else(unsupported)?;
    if textpath.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in textpath.attrs.iter() {
        match local_of(name) {
            "style" | "string" => {}
            _ => return Err(unsupported()),
        }
    }
    let text = textpath.attr_local("string").ok_or_else(unsupported)?;
    if text.is_empty() {
        return Err(unsupported());
    }
    let tp_style = textpath.attr_local("style").unwrap_or("");
    for part in tp_style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, _)) = part.split_once(':') else {
            return Err(unsupported());
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "font-family" | "font-size" => {}
            _ => return Err(unsupported()),
        }
    }
    let font =
        first_font_family(&vml_style_value(tp_style, "font-family").ok_or_else(unsupported)?)?;
    let size_pt = parse_vml_pt(
        &vml_style_value(tp_style, "font-size").ok_or_else(unsupported)?,
        false,
    )?;
    let cx_emu = pt_to_emu_round(width_pt)?;
    let cy_emu = pt_to_emu_round(height_pt)?;
    let left_emu = pt_to_emu_round(left_pt)?;
    let top_emu = pt_to_emu_round(top_pt)?;
    if cx_emu <= 0 || cy_emu <= 0 {
        return Err(unsupported());
    }
    let width_px = emu_px(cx_emu, dpi)?;
    let height_px = emu_px(cy_emu, dpi)?;
    let rgba = render_vml_outlined_textpath(text, &font, size_pt, width_px, height_px, dpi)?;
    Ok(PendingFloat {
        cx_emu,
        cy_emu,
        width_px,
        height_px,
        rgba,
        wrap: FloatWrap::None,
        side: WrapSide::Both,
        dist_t: 0,
        dist_b: 0,
        dist_l: 0,
        dist_r: 0,
        behind: true,
        watermark: true,
        layout_in_cell: false,
        pos_h: FloatPosH::Offset {
            from: HFrom::Margin,
            emu: left_emu,
        },
        pos_v: FloatPosV::Offset {
            from: VFrom::Margin,
            emu: top_emu,
        },
        precede: FloatPrecede::Simple {
            full_twip: 0,
            origin_twip: 0,
            line_sz: DEFAULT_SZ,
        },
        precede_wrap: None,
        breaks_before: 0,
        polygon: None,
    })
}

fn render_vml_outlined_textpath(
    text: &str,
    font: &str,
    size_pt: f64,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Vec<u8>, Error> {
    let sz = (size_pt * 2.0).round();
    if !sz.is_finite() || sz < 1.0 || sz > 512.0 {
        return Err(unsupported());
    }
    let face = open_run_face(sz as u32, dpi, font, false, false)?;
    let natural = face.typo_width(text);
    if !natural.is_finite() || natural <= 0.0 {
        return Err(unsupported());
    }
    let src_w = natural.ceil() as u32;
    if src_w == 0 || src_w > MAX_PX as u32 || height_px == 0 {
        return Err(unsupported());
    }
    let mut src = vec![0u8; src_w as usize * height_px as usize * 4];
    // Face.draw 的 top 是 typo 行框顶（Calibri 为 2500/2048 em）。官方 textpath
    // 把 1em 字身顶对齐到形状顶，不把 typo 行距空档算进页眉。
    let typo_cell = face.cell_height().unwrap_or_else(|| face.em_box());
    let em_px = dpi.pt_to_px_font(size_pt);
    let text_top = -(typo_cell - em_px).max(0.0);
    // VML 缺省 stroke weight 0.75pt、黑色勾边、白色填充；不发明冲蚀灰或旋转。
    let stroke_px = dpi.pt_to_px_font(0.75).max(0.75);
    const DIRS: [(f64, f64); 16] = [
        (1.0, 0.0),
        (0.92387953251, 0.38268343236),
        (0.70710678118, 0.70710678118),
        (0.38268343236, 0.92387953251),
        (0.0, 1.0),
        (-0.38268343236, 0.92387953251),
        (-0.70710678118, 0.70710678118),
        (-0.92387953251, 0.38268343236),
        (-1.0, 0.0),
        (-0.92387953251, -0.38268343236),
        (-0.70710678118, -0.70710678118),
        (-0.38268343236, -0.92387953251),
        (0.0, -1.0),
        (0.38268343236, -0.92387953251),
        (0.70710678118, -0.70710678118),
        (0.92387953251, -0.38268343236),
    ];
    for (cx, cy) in DIRS {
        let dx = cx * stroke_px;
        let dy = cy * stroke_px;
        face.draw(text, dx, text_top + dy, [0, 0, 0], |px, py, color, cov| {
            blend_rgba(&mut src, src_w, height_px, px, py, color, cov);
        });
    }
    face.draw(
        text,
        0.0,
        text_top,
        [255, 255, 255],
        |px, py, color, cov| {
            blend_rgba(&mut src, src_w, height_px, px, py, color, cov);
        },
    );
    // 白色填充打成透明，只留黑色勾边（含抗锯齿）。
    for px in src.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let lum = u16::from(px[0]).min(u16::from(px[1])).min(u16::from(px[2]));
        let stroke_a = u16::from(a) * (255 - lum) / 255;
        if stroke_a == 0 {
            px.fill(0);
        } else {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = stroke_a as u8;
        }
    }
    if src_w == width_px {
        return Ok(src);
    }
    // 自然宽度超出形状时压进形状宽度（官方 100pt 盒刚好装满 DRAFT）；不拉高。
    if (src_w as f64) <= f64::from(width_px) {
        let mut out = vec![0u8; width_px as usize * height_px as usize * 4];
        for y in 0..height_px as usize {
            let s = y * src_w as usize * 4;
            let d = y * width_px as usize * 4;
            out[d..d + src_w as usize * 4].copy_from_slice(&src[s..s + src_w as usize * 4]);
        }
        return Ok(out);
    }
    Ok(scale_rgba_x(&src, src_w, height_px, width_px))
}

fn scale_rgba_x(src: &[u8], src_w: u32, height: u32, dst_w: u32) -> Vec<u8> {
    let mut out = vec![0u8; dst_w as usize * height as usize * 4];
    let sw = f64::from(src_w);
    let dw = f64::from(dst_w);
    for y in 0..height as usize {
        for x in 0..dst_w as usize {
            let sx = (x as f64 + 0.5) * sw / dw - 0.5;
            let x0 = sx.floor();
            let t = sx - x0;
            let i0 = x0.clamp(0.0, sw - 1.0) as usize;
            let i1 = (i0 + 1).min(src_w as usize - 1);
            let s0 = (y * src_w as usize + i0) * 4;
            let s1 = (y * src_w as usize + i1) * 4;
            let d = (y * dst_w as usize + x) * 4;
            for k in 0..4 {
                let v = (1.0 - t) * f64::from(src[s0 + k]) + t * f64::from(src[s1 + k]);
                out[d + k] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn render_text_watermark(
    drawing: &Element,
    frame: &Element,
    dpi: RenderDpi,
) -> Result<(i64, i64, u32, u32, Vec<u8>), Error> {
    if !super::watermark::is_watermark_drawing(drawing) {
        return Err(unsupported());
    }
    let wsp = find_local_desc(frame, "wsp").ok_or_else(unsupported)?;
    let content = find_local_desc(wsp, "txbxContent").ok_or_else(unsupported)?;
    let mut paras = 0u32;
    let mut text = String::new();
    let mut sz = DEFAULT_SZ;
    let mut fonts = RunFonts::default();
    let mut color = [0xc0u8, 0xc0, 0xc0];
    let mut color_set = false;
    let mut bold = false;
    let mut bold_set = false;
    let mut italic = false;
    let mut italic_set = false;
    let mut sz_set = false;
    let mut fonts_set = false;
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    let mut saw_rpr = false;
    for child in content.element_children() {
        match child.local_name() {
            "p" => {
                paras = paras.saturating_add(1);
                if paras > 1 {
                    return Err(unsupported());
                }
                for pchild in child.element_children() {
                    match pchild.local_name() {
                        "pPr" => {
                            for pp in pchild.element_children() {
                                match pp.local_name() {
                                    "rPr" => {
                                        parse_plain_rpr(
                                            pp,
                                            &mut sz,
                                            &mut fonts,
                                            &mut color,
                                            &mut color_set,
                                            &mut bold,
                                            &mut bold_set,
                                            &mut italic,
                                            &mut italic_set,
                                            &mut sz_set,
                                            &mut fonts_set,
                                            &mut caps,
                                            &mut spacing_twip,
                                            &mut vert_align,
                                            &mut vanish,
                                            &mut small_caps,
                                            &mut w_scale_pct,
                                            &mut highlight,
                                            &mut underline,
                                            &mut strike,
                                            &mut em,
                                            &mut outline,
                                            None,
                                        )?;
                                        if em != EmKind::None || fonts.cs_on {
                                            return Err(unsupported());
                                        }
                                        saw_rpr = true;
                                    }
                                    "jc" | "spacing" | "ind" => {}
                                    _ => return Err(unsupported()),
                                }
                            }
                        }
                        "r" => {
                            for rchild in pchild.element_children() {
                                match rchild.local_name() {
                                    "rPr" => {
                                        parse_plain_rpr(
                                            rchild,
                                            &mut sz,
                                            &mut fonts,
                                            &mut color,
                                            &mut color_set,
                                            &mut bold,
                                            &mut bold_set,
                                            &mut italic,
                                            &mut italic_set,
                                            &mut sz_set,
                                            &mut fonts_set,
                                            &mut caps,
                                            &mut spacing_twip,
                                            &mut vert_align,
                                            &mut vanish,
                                            &mut small_caps,
                                            &mut w_scale_pct,
                                            &mut highlight,
                                            &mut underline,
                                            &mut strike,
                                            &mut em,
                                            &mut outline,
                                            None,
                                        )?;
                                        if em != EmKind::None || fonts.cs_on {
                                            return Err(unsupported());
                                        }
                                        saw_rpr = true;
                                    }
                                    "t" => text.push_str(&element_text(rchild)),
                                    "br" | "cr" | "tab" => return Err(unsupported()),
                                    _ => return Err(unsupported()),
                                }
                            }
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    let _ = saw_rpr;
    if vert_align != VertAlign::Baseline
        || vanish
        || small_caps
        || w_scale_pct != 100
        || highlight.is_some()
        || underline != UnderlineKind::None
        || strike != StrikeKind::None
        || em != EmKind::None
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if text.is_empty() {
        return Err(unsupported());
    }
    let extent = frame.child_by_local("extent").ok_or_else(unsupported)?;
    let cx: i64 = extent
        .attr_local("cx")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let cy: i64 = extent
        .attr_local("cy")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let width_px = emu_px(cx, dpi)?;
    let height_px = emu_px(cy, dpi)?;
    if width_px == 0 || height_px == 0 {
        return Err(unsupported());
    }
    if u64::from(width_px).saturating_mul(u64::from(height_px)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
    let ascii = open_run_face(sz, dpi, &fonts.ascii, bold, italic)?;
    let east = if text.chars().any(is_east_asia_char) {
        Some(open_run_face(sz, dpi, &fonts.east_asia, bold, italic)?)
    } else {
        None
    };
    let typo_w = typo_width_mixed(&text, &ascii, east.as_ref());
    let line_h = f64::from(twip_px_unclamped(line_advance_twip(sz)?, dpi)?);
    let mut x = ((f64::from(width_px) - typo_w) / 2.0).max(0.0);
    let y = ((f64::from(height_px) - line_h) / 2.0).max(0.0);
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let mut flush = |buf: &mut String, is_ea: bool, x: &mut f64| {
        if buf.is_empty() {
            return;
        }
        let face = if is_ea {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let adv = face.typo_width(buf);
        face.draw(buf, *x, y, color, |px, py, color, cov| {
            blend_rgba(&mut rgba, width_px, height_px, px, py, color, cov);
        });
        *x += adv;
        buf.clear();
    };
    for ch in text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    if !buf.is_empty() {
        flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
    }
    let rot = xfrm_rot_deg(wsp)?;
    if rot != 0.0 {
        let (rw, rh, rotated) = rotate_rgba(&rgba, width_px, height_px, rot)?;
        return Ok((cx, cy, rw, rh, rotated));
    }
    Ok((cx, cy, width_px, height_px, rgba))
}

fn parse_drawing(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    dpi: RenderDpi,
) -> Result<DrawnPic, Error> {
    let children: Vec<&Element> = drawing.element_children().collect();
    if children.len() != 1 {
        return Err(unsupported());
    }
    match children[0].local_name() {
        "inline" => {
            let frame = decode_pic_frame(pkg, doc_part, drawing, children[0], dpi, false)?;
            Ok(DrawnPic::Inline {
                cx_emu: frame.0,
                cy_emu: frame.1,
                width_px: frame.2,
                height_px: frame.3,
                rgba: frame.4,
            })
        }
        "anchor" => Ok(DrawnPic::Float(parse_anchor(
            pkg,
            doc_part,
            drawing,
            children[0],
            dpi,
        )?)),
        _ => Err(unsupported()),
    }
}

/// Word-hosted c:chart in wp:inline/anchor, painted through the existing
/// chart path (ChartHost::Slide / read_chart_hosted). Do not use the Excel
/// rounded-frame reader (`read_frame_with`) and do not invent plotArea
/// manualLayout. Official Word Export of the demo col/doughnut charts has
/// no Excel rounded frame; a light gray official-PDF outline and font
/// face residuals are not overfitted.
fn try_decode_hosted_chart(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(data) = find_local_desc(frame, "graphicData") else {
        return Ok(None);
    };
    let uri = data
        .attr("uri")
        .or_else(|| data.attr_local("uri"))
        .unwrap_or("")
        .trim_end_matches('/');
    if uri == crate::chart::CHARTEX_NS {
        return Err(unsupported());
    }
    let chart = data.child_by_local("chart");
    if uri != crate::chart::CHART_NS && chart.is_none() {
        return Ok(None);
    }
    let chart = chart.ok_or_else(unsupported)?;
    let rid = chart
        .attr_local("id")
        .filter(|s| !s.is_empty())
        .ok_or_else(unsupported)?;
    let part = opc::resolve_id(pkg, doc_part, rid).map_err(|_| unsupported())?;
    let bytes = pkg.get(&part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let theme = pkg.get("/word/theme/theme1.xml").ok();
    let png = crate::xlsx::render_clustered_chart_at(&doc.root, width_px, height_px, theme, dpi)
        .map_err(|_| unsupported())?;
    let (w, h, rgba) = decode_png(&png)?;
    if w != width_px || h != height_px {
        return Err(unsupported());
    }
    Ok(Some(rgba))
}

/// Word-hosted dgm diagram in wp:inline/anchor. Official Word 16 Export of
/// cache-less cycle and list SmartArt (1..=8 visible nodes) is usable: 5:3
/// rectangles in a measured grid (last row centered), theme accent1 fill,
/// lt1/white text, no arrows, no ellipses, and no visible outer frame (the
/// 0.14 pt PDF hairline is not painted at 96 dpi). Do not reuse the PPT
/// circular-ellipse+arrow fallback, and do not invent an SVG rasterizer or
/// official-blank output. Official org typo was blank, so org stays NI; more
/// than 8 nodes stay NI. A present-but-unpaintable diagram fails the page
/// (do not silently skip). 4-node packing stays on the originally measured
/// word_cycle4_boxes path.
fn try_decode_hosted_smartart(
    pkg: &Package,
    doc_part: &str,
    frame: &Element,
    width_px: u32,
    height_px: u32,
    dpi: RenderDpi,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(data) = find_local_desc(frame, "graphicData") else {
        return Ok(None);
    };
    let uri = data
        .attr("uri")
        .or_else(|| data.attr_local("uri"))
        .unwrap_or("");
    if !crate::smartart::is_diagram_uri(uri) {
        return Ok(None);
    }
    let ids = crate::smartart::rel_ids(frame);
    let dm = ids.dm.filter(|s| !s.is_empty()).ok_or_else(unsupported)?;
    let data_part = opc::resolve_id(pkg, doc_part, &dm).map_err(|_| unsupported())?;
    let bytes = pkg.get(&data_part).map_err(|_| unsupported())?;
    let doc = crate::xml::parse(bytes).map_err(|_| unsupported())?;
    let texts = diagram_visible_texts(&doc.root);
    if texts.is_empty() {
        return Err(unsupported());
    }
    let layout = ids
        .lo
        .as_deref()
        .and_then(|lo| crate::smartart::unique_id_of(pkg, doc_part, lo))
        .as_deref()
        .and_then(crate::smartart::family_of);
    if !matches!(
        layout,
        Some(crate::smartart::LayoutKind::Cycle) | Some(crate::smartart::LayoutKind::List)
    ) || !(1..=8).contains(&texts.len())
    {
        return Err(unsupported());
    }
    if width_px == 0 || height_px == 0 {
        return Err(unsupported());
    }
    if u64::from(width_px).saturating_mul(u64::from(height_px)) > MAX_PX.saturating_mul(MAX_PX) {
        return Err(unsupported());
    }
    let boxes =
        word_cycle_boxes(texts.len(), width_px as i32, height_px as i32).ok_or_else(unsupported)?;
    if boxes.len() != texts.len() {
        return Err(unsupported());
    }
    let fill =
        crate::theme::ops::scheme_slot_rgb(pkg, doc_part, "accent1").unwrap_or([0x15, 0x60, 0x82]);
    let text_color =
        crate::theme::ops::scheme_slot_rgb(pkg, doc_part, "lt1").unwrap_or([255, 255, 255]);
    let fonts = word_diagram_fonts(pkg);
    let mut rgba = vec![0u8; width_px as usize * height_px as usize * 4];
    for (text, (bx, by, bw, bh)) in texts.iter().zip(boxes) {
        fill_rect_rgba(
            &mut rgba,
            width_px,
            height_px,
            bx,
            by,
            bx + bw,
            by + bh,
            fill,
        );
        if !text.is_empty() {
            paint_word_cycle_node_text(
                &mut rgba, width_px, height_px, dpi, bx, by, bw, bh, text, &fonts, text_color,
            )?;
        }
    }
    Ok(Some(rgba))
}

fn diagram_visible_texts(root: &Element) -> Vec<String> {
    let Some(lst) = crate::xml::find_by_local(root, "ptLst") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for pt in lst.element_children() {
        if pt.local_name() != "pt" {
            continue;
        }
        let typ = pt.attr_local("type").unwrap_or("node");
        if typ != "node" && typ != "asst" {
            continue;
        }
        let text = pt
            .child_by_local("t")
            .map(collect_diagram_t)
            .unwrap_or_default();
        out.push(text);
    }
    out
}

fn collect_diagram_t(t: &Element) -> String {
    let mut out = String::new();
    for n in &t.children {
        if let Node::Element(e) = n {
            collect_diagram_t_br(e, &mut out);
        }
    }
    out
}

fn collect_diagram_t_br(el: &Element, out: &mut String) {
    match el.local_name() {
        "t" => {
            out.push_str(&el.text_content());
            return;
        }
        "br" => out.push('\n'),
        _ => {}
    }
    for n in &el.children {
        if let Node::Element(e) = n {
            collect_diagram_t_br(e, out);
        }
    }
}

fn word_diagram_fonts(pkg: &Package) -> RunFonts {
    let mut fonts = RunFonts::default();
    let Ok(bytes) = pkg.get("/word/theme/theme1.xml") else {
        return fonts;
    };
    let Ok(doc) = xml::parse(bytes) else {
        return fonts;
    };
    let Some(minor) = find_local_desc(&doc.root, "minorFont") else {
        return fonts;
    };
    if let Some(latin) = minor
        .child_by_local("latin")
        .and_then(|e| e.attr_local("typeface"))
    {
        if reject_theme_font(latin).is_ok() {
            fonts.ascii = latin.to_string();
        }
    }
    if let Some(ea) = minor
        .child_by_local("ea")
        .and_then(|e| e.attr_local("typeface"))
    {
        if reject_theme_font(ea).is_ok() {
            fonts.east_asia = ea.to_string();
        }
    }
    fonts
}

/// Official typo of Word-hosted cycle and list diagrams (1..=8 nodes, no
/// drawing cache): 5:3 rectangles, gap = node_h/6 on both axes, choose the
/// (cols, rows=ceil(n/cols)) grid that fits and has the largest node area,
/// filling height or width, and center a short last row in the object width.
/// 4-node packing stays on the originally measured word_cycle4_boxes path
/// (including its 4x1 fill-width candidate).
fn word_cycle_boxes(n: usize, w: i32, h: i32) -> Option<Vec<(i32, i32, i32, i32)>> {
    if n == 4 {
        return word_cycle4_boxes(w, h);
    }
    if n == 0 || n > 8 || w <= 0 || h <= 0 {
        return None;
    }
    let n_i = i32::try_from(n).ok()?;
    let w = w as f64;
    let h = h as f64;
    let mut best: Option<(f64, f64, f64, f64, f64, i32, i32)> = None;
    let consider = |nw: f64,
                    nh: f64,
                    gap: f64,
                    pad_x: f64,
                    pad_y: f64,
                    cols: i32,
                    rows: i32,
                    best: &mut Option<(f64, f64, f64, f64, f64, i32, i32)>| {
        if nw <= 1.0 || nh <= 1.0 || gap < 0.0 {
            return;
        }
        if pad_x < -0.51 || pad_y < -0.51 {
            return;
        }
        let area = nw * nh;
        if best
            .as_ref()
            .map(|(bnw, bnh, _, _, _, _, _)| area > bnw * bnh + 0.5)
            .unwrap_or(true)
        {
            *best = Some((nw, nh, gap, pad_x.max(0.0), pad_y.max(0.0), cols, rows));
        }
    };
    for cols in 1..=n_i {
        let rows = (n_i + cols - 1) / cols;
        // Fill height: nh = 6h/(7R-1), gap = nh/6.
        {
            let nh = 6.0 * h / f64::from(7 * rows - 1);
            let gap = nh / 6.0;
            let nw = nh * 5.0 / 3.0;
            let total_w = f64::from(cols) * nw + f64::from(cols - 1) * gap;
            consider(nw, nh, gap, (w - total_w) / 2.0, 0.0, cols, rows, &mut best);
        }
        // Fill width: nw = 10w/(11C-1), gap = nh/6.
        {
            let nw = 10.0 * w / f64::from(11 * cols - 1);
            let nh = nw * 3.0 / 5.0;
            let gap = nh / 6.0;
            let total_h = f64::from(rows) * nh + f64::from(rows - 1) * gap;
            consider(nw, nh, gap, 0.0, (h - total_h) / 2.0, cols, rows, &mut best);
        }
    }
    let (nw, nh, gap, pad_x, pad_y, cols, rows) = best?;
    let mut out = Vec::with_capacity(n);
    let mut placed = 0usize;
    for r in 0..rows {
        let remaining = n - placed;
        let count = remaining.min(cols as usize);
        let count_i = i32::try_from(count).ok()?;
        let row_w = f64::from(count_i) * nw + f64::from((count_i - 1).max(0)) * gap;
        let xorg = if count_i < cols {
            (w - row_w) / 2.0
        } else {
            pad_x
        };
        let y0 = pad_y + f64::from(r) * (nh + gap);
        for c in 0..count_i {
            let x0 = xorg + f64::from(c) * (nw + gap);
            let x = x0.round() as i32;
            let y = y0.round() as i32;
            let rw = ((x0 + nw).round() as i32 - x).max(1);
            let rh = ((y0 + nh).round() as i32 - y).max(1);
            out.push((x, y, rw, rh));
            placed += 1;
        }
    }
    Some(out)
}

/// Official-measured packing for a 4-node Word cycle with no drawing cache:
/// each node is a 5:3 rectangle, gap = node_h/6, and the grid (2x2 fill-height,
/// 2x2 fill-width, 1x4 fill-height, or 4x1 fill-width) that fits and yields
/// the largest node area is used. Measured on official Export of 576x259,
/// 576x576, 259x576, and 480x288 fixtures.
fn word_cycle4_boxes(w: i32, h: i32) -> Option<Vec<(i32, i32, i32, i32)>> {
    let w = w as f64;
    let h = h as f64;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let mut best: Option<(f64, f64, f64, f64, f64, i32, i32)> = None;
    let consider = |nw: f64,
                    nh: f64,
                    gap: f64,
                    pad_x: f64,
                    pad_y: f64,
                    cols: i32,
                    rows: i32,
                    best: &mut Option<(f64, f64, f64, f64, f64, i32, i32)>| {
        if nw <= 1.0 || nh <= 1.0 || gap < 0.0 {
            return;
        }
        if pad_x < -0.51 || pad_y < -0.51 {
            return;
        }
        let area = nw * nh;
        if best
            .as_ref()
            .map(|(bnw, bnh, _, _, _, _, _)| area > bnw * bnh + 0.5)
            .unwrap_or(true)
        {
            *best = Some((nw, nh, gap, pad_x.max(0.0), pad_y.max(0.0), cols, rows));
        }
    };
    // 2x2, fill height: node_h = 6h/13, gap = h/13.
    {
        let gap = h / 13.0;
        let nh = 6.0 * h / 13.0;
        let nw = nh * 5.0 / 3.0;
        let pad_x = (w - (2.0 * nw + gap)) / 2.0;
        consider(nw, nh, gap, pad_x, 0.0, 2, 2, &mut best);
    }
    // 2x2, fill width: node_w = 10w/21, gap = w/21.
    {
        let gap = w / 21.0;
        let nw = 10.0 * w / 21.0;
        let nh = nw * 3.0 / 5.0;
        let pad_y = (h - (2.0 * nh + gap)) / 2.0;
        consider(nw, nh, gap, 0.0, pad_y, 2, 2, &mut best);
    }
    // 1x4, fill height: node_h = 2h/9, gap = h/27.
    {
        let gap = h / 27.0;
        let nh = 2.0 * h / 9.0;
        let nw = nh * 5.0 / 3.0;
        let pad_x = (w - nw) / 2.0;
        consider(nw, nh, gap, pad_x, 0.0, 1, 4, &mut best);
    }
    // 4x1, fill width: node_w = 2w/9, gap = w/27.
    {
        let gap = w / 27.0;
        let nw = 2.0 * w / 9.0;
        let nh = nw * 3.0 / 5.0;
        let pad_y = (h - nh) / 2.0;
        consider(nw, nh, gap, 0.0, pad_y, 4, 1, &mut best);
    }
    let (nw, nh, gap, pad_x, pad_y, cols, rows) = best?;
    let mut out = Vec::with_capacity(4);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = pad_x + f64::from(c) * (nw + gap);
            let y0 = pad_y + f64::from(r) * (nh + gap);
            let x = x0.round() as i32;
            let y = y0.round() as i32;
            let rw = ((x0 + nw).round() as i32 - x).max(1);
            let rh = ((y0 + nh).round() as i32 - y).max(1);
            out.push((x, y, rw, rh));
        }
    }
    Some(out)
}

fn fill_rect_rgba(
    dst: &mut [u8],
    width: u32,
    height: u32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [u8; 3],
) {
    let x1 = x1.max(0);
    let y1 = y1.max(0);
    let x2 = x2.min(width as i32);
    let y2 = y2.min(height as i32);
    if x2 <= x1 || y2 <= y1 {
        return;
    }
    for y in y1..y2 {
        for x in x1..x2 {
            let i = (y as usize * width as usize + x as usize) * 4;
            dst[i..i + 3].copy_from_slice(&color);
            dst[i + 3] = 255;
        }
    }
}

fn paint_word_cycle_node_text(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    text: &str,
    fonts: &RunFonts,
    color: [u8; 3],
) -> Result<(), Error> {
    if bw <= 0 || bh <= 0 || text.is_empty() {
        return Ok(());
    }
    // Official Latin 48 pt in a 119 px node is 0.4 * node_h points. Shrink
    // to stay inside the rectangle; face/size residuals (DengXian vs library
    // default, official 40 pt 微软雅黑 on two-character nodes) are not overfitted.
    let mut sz = ((0.8 * f64::from(bh)).round() as u32).max(2);
    if sz % 2 == 1 {
        sz += 1;
    }
    let pad = ((0.08 * f64::from(bw.min(bh))).round() as i32).max(2);
    let inner_w = f64::from((bw - pad * 2).max(1));
    let inner_h = f64::from((bh - pad * 2).max(1));
    let mut ascii = open_run_face(sz, dpi, &fonts.ascii, false, false)?;
    let mut east = if fonts.east_asia == fonts.ascii {
        None
    } else {
        Some(open_run_face(sz, dpi, &fonts.east_asia, false, false)?)
    };
    let metrics = |ascii: &Face, east: Option<&Face>| -> (f64, f64) {
        let tw = typo_width_mixed(text, ascii, east);
        let face = text
            .chars()
            .next()
            .map(|ch| face_for_char(ch, ascii, east))
            .unwrap_or(ascii);
        let body = face.typo_ascent_px() + face.descent();
        (tw, body)
    };
    let (mut tw, mut body) = metrics(&ascii, east.as_ref());
    while sz > 4 && (tw > inner_w || body > inner_h) {
        sz -= 2;
        ascii = open_run_face(sz, dpi, &fonts.ascii, false, false)?;
        east = if fonts.east_asia == fonts.ascii {
            None
        } else {
            Some(open_run_face(sz, dpi, &fonts.east_asia, false, false)?)
        };
        let m = metrics(&ascii, east.as_ref());
        tw = m.0;
        body = m.1;
    }
    let face0 = text
        .chars()
        .next()
        .map(|ch| face_for_char(ch, &ascii, east.as_ref()))
        .unwrap_or(&ascii);
    let ascent = face0.typo_ascent_px();
    let descent = face0.descent();
    let mut x = f64::from(bx) + (f64::from(bw) - tw) / 2.0;
    // Face::draw takes typo top (baseline = top + ascent). Official text is
    // vertically centered in the node; the previous y used the baseline
    // formula, which shifted CJK glyphs down by one ascent and the next
    // node's fill clipped them. Measured on official 4-node cycle typo.
    let y = f64::from(by) + (f64::from(bh) - (ascent + descent)) / 2.0;
    let mut buf = String::new();
    let mut current_is_ea: Option<bool> = None;
    let mut flush = |buf: &mut String, is_ea: bool, x: &mut f64| {
        let face = if is_ea {
            east.as_ref().unwrap_or(&ascii)
        } else {
            &ascii
        };
        let adv = face.typo_width(buf);
        face.draw(buf, *x, y, color, |px, py, color, cov| {
            blend_rgba(rgba, width, height, px, py, color, cov);
        });
        *x += adv;
        buf.clear();
    };
    for ch in text.chars() {
        let is_ea = is_east_asia_char(ch);
        if current_is_ea != Some(is_ea) && !buf.is_empty() {
            flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
        }
        current_is_ea = Some(is_ea);
        buf.push(ch);
    }
    if !buf.is_empty() {
        flush(&mut buf, current_is_ea.unwrap_or(false), &mut x);
    }
    Ok(())
}

fn decode_pic_frame(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    frame: &Element,
    dpi: RenderDpi,
    allow_dist: bool,
) -> Result<(i64, i64, u32, u32, Vec<u8>), Error> {
    let extent = frame.child_by_local("extent").ok_or_else(unsupported)?;
    let cx: i64 = extent
        .attr_local("cx")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let cy: i64 = extent
        .attr_local("cy")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let width_px = emu_px(cx, dpi)?;
    let height_px = emu_px(cy, dpi)?;
    if !allow_dist {
        for key in ["distT", "distB", "distL", "distR"] {
            if let Some(v) = frame.attr_local(key) {
                if v != "0" {
                    return Err(unsupported());
                }
            }
        }
    }
    if let Some(rgba) = try_decode_hosted_chart(pkg, doc_part, frame, width_px, height_px, dpi)? {
        return Ok((cx, cy, width_px, height_px, rgba));
    }
    if let Some(rgba) = try_decode_hosted_smartart(pkg, doc_part, frame, width_px, height_px, dpi)?
    {
        return Ok((cx, cy, width_px, height_px, rgba));
    }
    let pic = find_local_desc(frame, "pic").ok_or_else(unsupported)?;
    let blip_fill = pic.child_by_local("blipFill").ok_or_else(unsupported)?;
    if blip_fill.child_by_local("tile").is_some() || fill_rect_moves(blip_fill) {
        return Err(unsupported());
    }
    let blip = blip_fill.child_by_local("blip").ok_or_else(unsupported)?;
    let alpha_mod = blip_alpha_mod(blip)?;
    let rid = super::picture::blip_embed(drawing).ok_or_else(unsupported)?;
    if super::picture::blip_link(drawing).is_some() && super::picture::blip_embed(drawing).is_none()
    {
        return Err(unsupported());
    }
    let media = super::picture::resolve_embed(pkg, doc_part, &rid)?;
    let bytes = pkg.get(&media)?;
    let (mut sw, mut sh, mut rgba) = decode_png(bytes)?;
    if let Some((sx, sy, cw, ch)) = src_rect_window(blip_fill, sw, sh)? {
        rgba = crop_rgba(&rgba, sw, sh, sx, sy, cw, ch)?;
        sw = cw;
        sh = ch;
    }
    let mut rgba = if sw == width_px && sh == height_px {
        rgba
    } else {
        scale_rgba(&rgba, sw, sh, width_px, height_px)?
    };
    if let Some(amt) = alpha_mod {
        apply_alpha_mod(&mut rgba, amt);
    }
    Ok((cx, cy, width_px, height_px, rgba))
}

fn parse_bool_attr(raw: Option<&str>, default: bool) -> Result<bool, Error> {
    match raw {
        None => Ok(default),
        Some("1") | Some("true") | Some("on") => Ok(true),
        Some("0") | Some("false") | Some("off") => Ok(false),
        Some(_) => Err(unsupported()),
    }
}

fn parse_dist_attr(frame: &Element, name: &str, default_emu: i64) -> Result<i64, Error> {
    let emu: i64 = match frame.attr_local(name) {
        None => default_emu,
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
    };
    if emu < 0 {
        return Err(unsupported());
    }
    emu_twip(emu)
}

fn parse_anchor(
    pkg: &Package,
    doc_part: &str,
    drawing: &Element,
    anchor: &Element,
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    if parse_bool_attr(anchor.attr_local("simplePos"), false)? {
        return Err(unsupported());
    }
    let (mut cx_emu, mut cy_emu, mut width_px, mut height_px, mut rgba, watermark) =
        if find_local_desc(anchor, "pic").is_some() {
            let frame = decode_pic_frame(pkg, doc_part, drawing, anchor, dpi, true)?;
            (
                frame.0,
                frame.1,
                frame.2,
                frame.3,
                frame.4,
                super::watermark::is_watermark_drawing(drawing),
            )
        } else {
            let frame = render_text_watermark(drawing, anchor, dpi)?;
            (frame.0, frame.1, frame.2, frame.3, frame.4, true)
        };
    if find_local_desc(anchor, "pic").is_some() {
        let rot = xfrm_rot_deg(anchor)?;
        if rot != 0.0 {
            let (rw, rh, rotated) = rotate_rgba(&rgba, width_px, height_px, rot)?;
            width_px = rw;
            height_px = rh;
            rgba = rotated;
        }
    }
    let _ = (&mut cx_emu, &mut cy_emu);
    let mut wrap = None;
    let mut side = WrapSide::Both;
    let mut polygon = None;
    for child in anchor.element_children() {
        match child.local_name() {
            "simplePos" | "positionH" | "positionV" | "extent" | "effectExtent" | "docPr"
            | "cNvGraphicFramePr" | "graphic" => {}
            "sizeRelH" | "sizeRelV" => return Err(unsupported()),
            "wrapPolygon" => return Err(unsupported()),
            name => {
                if let Some(kind) = wrap_kind_from_local(name) {
                    if wrap.is_some() {
                        return Err(unsupported());
                    }
                    if matches!(name, "wrapTight" | "wrapThrough") {
                        polygon = parse_wrap_polygon(child)?;
                    } else if child.child_by_local("wrapPolygon").is_some() {
                        return Err(unsupported());
                    }
                    wrap = Some(kind);
                    if matches!(kind, FloatWrap::Square) {
                        side = parse_wrap_side(child)?;
                    }
                } else {
                    return Err(unsupported());
                }
            }
        }
    }
    let wrap = wrap.ok_or_else(unsupported)?;
    let behind = parse_bool_attr(anchor.attr_local("behindDoc"), false)?;
    Ok(PendingFloat {
        cx_emu,
        cy_emu,
        width_px,
        height_px,
        rgba,
        wrap,
        side,
        watermark,
        dist_t: parse_dist_attr(anchor, "distT", 0)?,
        dist_b: parse_dist_attr(anchor, "distB", 0)?,
        dist_l: parse_dist_attr(anchor, "distL", 0)?,
        dist_r: parse_dist_attr(anchor, "distR", 0)?,
        behind,
        layout_in_cell: parse_bool_attr(anchor.attr_local("layoutInCell"), true)?,
        pos_h: parse_pos_h(anchor)?,
        pos_v: parse_pos_v(anchor)?,
        precede: FloatPrecede::Simple {
            full_twip: 0,
            origin_twip: 0,
            line_sz: DEFAULT_SZ,
        },
        precede_wrap: None,
        breaks_before: 0,
        polygon,
    })
}

fn parse_wrap_polygon_pt(el: &Element) -> Result<(i64, i64), Error> {
    let x: i64 = el
        .attr_local("x")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    let y: i64 = el
        .attr_local("y")
        .ok_or_else(unsupported)?
        .parse()
        .map_err(|_| unsupported())?;
    Ok((x, y))
}

/// Official Word 16 maps wrapPolygon into a 0..=21600 space scaled to the
/// picture box. Coordinates outside that range (including raw-EMU rectangles)
/// stay unsupported; their official packing is not a 21600 scale.
fn parse_wrap_polygon(wrap_el: &Element) -> Result<Option<Vec<(i64, i64)>>, Error> {
    let Some(poly) = wrap_el.child_by_local("wrapPolygon") else {
        return Ok(None);
    };
    let mut pts = Vec::new();
    let mut seen_start = false;
    for child in poly.element_children() {
        match child.local_name() {
            "start" => {
                if seen_start || !pts.is_empty() {
                    return Err(unsupported());
                }
                seen_start = true;
                pts.push(parse_wrap_polygon_pt(child)?);
            }
            "lineTo" => {
                if !seen_start {
                    return Err(unsupported());
                }
                pts.push(parse_wrap_polygon_pt(child)?);
            }
            _ => return Err(unsupported()),
        }
    }
    if pts.len() < 3 {
        return Err(unsupported());
    }
    for &(x, y) in &pts {
        if !(0..=WRAP_POLYGON_SPACE).contains(&x) || !(0..=WRAP_POLYGON_SPACE).contains(&y) {
            return Err(unsupported());
        }
    }
    if pts.last() == pts.first() {
        pts.pop();
        if pts.len() < 3 {
            return Err(unsupported());
        }
    }
    Ok(Some(pts))
}

fn wrap_kind_from_local(name: &str) -> Option<FloatWrap> {
    match name {
        "wrapSquare" => Some(FloatWrap::Square),
        "wrapTopAndBottom" => Some(FloatWrap::TopAndBottom),
        "wrapTight" | "wrapThrough" => Some(FloatWrap::Square),
        "wrapNone" => Some(FloatWrap::None),
        _ => None,
    }
}

fn parse_wrap_side(el: &Element) -> Result<WrapSide, Error> {
    match el.attr_local("wrapText") {
        None | Some("bothSides") => Ok(WrapSide::Both),
        Some("left") => Ok(WrapSide::Left),
        Some("right") => Ok(WrapSide::Right),
        Some("largest") => Ok(WrapSide::Largest),
        Some(_) => Err(unsupported()),
    }
}

fn uses_line_from(pos: &FloatPosV) -> bool {
    matches!(
        pos,
        FloatPosV::Offset {
            from: VFrom::Line,
            ..
        } | FloatPosV::Align {
            from: VFrom::Line,
            ..
        }
    )
}

fn uses_character_from(pos: &FloatPosH) -> bool {
    matches!(
        pos,
        FloatPosH::Offset {
            from: HFrom::Character,
            ..
        } | FloatPosH::Align {
            from: HFrom::Character,
            ..
        }
    )
}

fn precede_needs_body_wrap(precede: FloatPrecede, body_w: i64) -> bool {
    matches!(precede, FloatPrecede::Simple { full_twip, .. } if full_twip > body_w)
}

/// Official typo of a wrapped character origin: default unindented left Latin,
/// plus left-only indent (first/rest boxes equal; width = body − left inset).
/// firstLine/hanging, right indent, non-left jc, and wordWrap=off stay NI.
fn reject_unmeasured_wrapped_character(
    floats: &[PendingFloat],
    line: &PendingText,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    margin_left: i64,
    body_w: i64,
) -> Result<(), Error> {
    let needs_wrap = floats
        .iter()
        .any(|img| uses_character_from(&img.pos_h) && precede_needs_body_wrap(img.precede, body_w));
    if !needs_wrap {
        return Ok(());
    }
    let inset = first_left.saturating_sub(margin_left);
    if first_left != rest_left
        || first_w != rest_w
        || first_w != body_w.saturating_sub(inset)
        || line.indent_first_delta != 0
        || line.word_wrap_off
        || matches!(
            line.jc,
            Some(AlignPara::Center)
                | Some(AlignPara::Right)
                | Some(AlignPara::Both)
                | Some(AlignPara::Distribute)
        )
    {
        return Err(unsupported());
    }
    Ok(())
}

fn attach_precede(
    mut img: PendingFloat,
    parts: &[InlinePart],
    dpi: RenderDpi,
) -> Result<PendingFloat, Error> {
    let (precede, precede_wrap) = precede_of_parts(parts, dpi)?;
    img.precede = precede;
    img.precede_wrap = precede_wrap;
    img.breaks_before = 0;
    for part in parts {
        if let InlinePart::Text { text, .. } = part {
            img.breaks_before = img.breaks_before.saturating_add(
                text.chars()
                    .filter(|ch| *ch == '\u{0c}' || *ch == '\u{0e}')
                    .count() as u32,
            );
        }
    }
    Ok(img)
}

fn precede_of_parts(
    parts: &[InlinePart],
    dpi: RenderDpi,
) -> Result<(FloatPrecede, Option<FloatPrecedeWrap>), Error> {
    let mut texts: Vec<(String, u32, &RunFonts, bool, bool)> = Vec::new();
    let mut had_tab = false;
    for part in parts {
        match part {
            InlinePart::Text {
                text,
                sz,
                fonts,
                bold,
                italic,
                ..
            } => {
                if text.contains('\t') {
                    had_tab = true;
                }
                let visible = typo_last_line_for_precede(text);
                if !visible.is_empty() {
                    texts.push((visible, *sz, fonts, *bold, *italic));
                }
            }
            InlinePart::CommentStart { .. }
            | InlinePart::CommentEnd { .. }
            | InlinePart::CommentRef { .. } => {}
            InlinePart::Image { .. }
            | InlinePart::Math { .. }
            | InlinePart::Ruby { .. }
            | InlinePart::NoteRef { .. }
            | InlinePart::Field { .. }
            | InlinePart::Control { .. } => return Ok((FloatPrecede::Complex, None)),
        }
    }
    if texts.is_empty() {
        return Ok((
            FloatPrecede::Simple {
                full_twip: 0,
                origin_twip: 0,
                line_sz: DEFAULT_SZ,
            },
            None,
        ));
    }
    let mut full_twip = 0i64;
    for (text, sz, fonts, bold, italic) in &texts {
        full_twip =
            full_twip.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
    }
    let (last_text, last_sz, last_fonts, last_bold, last_italic) = &texts[texts.len() - 1];
    let mut last_chars = last_text.chars();
    let last = last_chars.next_back();
    let prefix: String = last_chars.collect();
    let origin_twip = if last.is_none() {
        0
    } else if prefix.is_empty() {
        let mut before = 0i64;
        for (text, sz, fonts, bold, italic) in &texts[..texts.len() - 1] {
            before = before.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
        }
        before
    } else {
        let mut before = 0i64;
        for (text, sz, fonts, bold, italic) in &texts[..texts.len() - 1] {
            before = before.saturating_add(typo_width_twip(text, *sz, fonts, dpi, *bold, *italic)?);
        }
        before.saturating_add(typo_width_twip(
            &prefix,
            *last_sz,
            last_fonts,
            dpi,
            *last_bold,
            *last_italic,
        )?)
    };
    let wrap = if had_tab {
        None
    } else {
        precede_wrap_of(&texts)
    };
    Ok((
        FloatPrecede::Simple {
            full_twip,
            origin_twip,
            line_sz: *last_sz,
        },
        wrap,
    ))
}

fn precede_wrap_of(texts: &[(String, u32, &RunFonts, bool, bool)]) -> Option<FloatPrecedeWrap> {
    let (_first_text, first_sz, first_fonts, first_bold, first_italic) = texts.first()?;
    if first_fonts.cs_on {
        return None;
    }
    for (text, sz, fonts, bold, italic) in texts {
        if *sz != *first_sz
            || fonts.ascii != first_fonts.ascii
            || fonts.east_asia != first_fonts.east_asia
            || fonts.cs != first_fonts.cs
            || fonts.cs_on
            || *bold != *first_bold
            || *italic != *first_italic
        {
            return None;
        }
        let _ = text;
    }
    let mut joined = String::new();
    for (text, _, _, _, _) in texts {
        joined.push_str(text);
    }
    if joined.is_empty() {
        return None;
    }
    Some(FloatPrecedeWrap {
        text: joined,
        sz: *first_sz,
        fonts: (*first_fonts).clone(),
        bold: *first_bold,
        italic: *first_italic,
    })
}

fn parse_pos_h(anchor: &Element) -> Result<FloatPosH, Error> {
    let el = anchor.child_by_local("positionH").ok_or_else(unsupported)?;
    let from = match el.attr_local("relativeFrom") {
        Some("page") => HFrom::Page,
        Some("margin") | Some("column") => HFrom::Margin,
        Some("character") => HFrom::Character,
        _ => return Err(unsupported()),
    };
    parse_h_mode(el, from)
}

fn parse_pos_v(anchor: &Element) -> Result<FloatPosV, Error> {
    let el = anchor.child_by_local("positionV").ok_or_else(unsupported)?;
    let from = match el.attr_local("relativeFrom") {
        Some("page") => VFrom::Page,
        Some("margin") => VFrom::Margin,
        Some("paragraph") => VFrom::Paragraph,
        Some("line") => VFrom::Line,
        _ => return Err(unsupported()),
    };
    parse_v_mode(el, from)
}

fn parse_h_mode(el: &Element, from: HFrom) -> Result<FloatPosH, Error> {
    let mut offset = None;
    let mut align = None;
    for child in el.element_children() {
        match child.local_name() {
            "posOffset" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                let raw = element_text(child);
                offset = Some(raw.parse::<i64>().map_err(|_| unsupported())?);
            }
            "align" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                align = Some(match element_text(child).as_str() {
                    "left" => AlignH::Left,
                    "center" => AlignH::Center,
                    "right" => AlignH::Right,
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    match (offset, align) {
        (Some(emu), None) => Ok(FloatPosH::Offset { from, emu }),
        (None, Some(align)) => Ok(FloatPosH::Align { from, align }),
        _ => Err(unsupported()),
    }
}

fn parse_v_mode(el: &Element, from: VFrom) -> Result<FloatPosV, Error> {
    let mut offset = None;
    let mut align = None;
    for child in el.element_children() {
        match child.local_name() {
            "posOffset" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                let raw = element_text(child);
                offset = Some(raw.parse::<i64>().map_err(|_| unsupported())?);
            }
            "align" => {
                if offset.is_some() || align.is_some() {
                    return Err(unsupported());
                }
                align = Some(match element_text(child).as_str() {
                    "top" => AlignV::Top,
                    "center" => AlignV::Center,
                    "bottom" => AlignV::Bottom,
                    _ => return Err(unsupported()),
                });
            }
            _ => return Err(unsupported()),
        }
    }
    match (offset, align) {
        (Some(emu), None) => Ok(FloatPosV::Offset { from, emu }),
        (None, Some(align)) => Ok(FloatPosV::Align { from, align }),
        _ => Err(unsupported()),
    }
}

fn resolve_pos_h(
    pos: &FloatPosH,
    width_twip: i64,
    page_w: i64,
    margin_left: i64,
    body_w: i64,
    content_left: i64,
    content_w: i64,
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let (origin, span) = match pos {
        FloatPosH::Offset { from, .. } | FloatPosH::Align { from, .. } => match from {
            HFrom::Page => (0, page_w),
            HFrom::Margin => (margin_left, body_w),
            // Official Export: character is a point. Origin is the typo x of the
            // last character before the anchor, or the line start when there is
            // no preceding text. When precede typo wraps in the content width
            // (body minus measured left indent), the origin is the last-character
            // typo origin of that first-pass wrap (without this float). Text wrap
            // around the placed float does not move the origin; do not iterate it.
            // Official left=720 shifts content_left and keeps the same relative
            // origin_off inside that content box.
            HFrom::Character => {
                let origin_off = character_origin_twip(precede, precede_wrap, content_w, dpi)?;
                (content_left.saturating_add(origin_off), 0)
            }
        },
    };
    match pos {
        FloatPosH::Offset { emu, .. } => Ok(origin.saturating_add(emu_twip(*emu)?)),
        FloatPosH::Align { align, .. } => Ok(match align {
            AlignH::Left => origin,
            AlignH::Center => origin.saturating_add((span.saturating_sub(width_twip)) / 2),
            AlignH::Right => origin.saturating_add(span.saturating_sub(width_twip)),
        }),
    }
}

/// Official ExportAsFixedFormat: `positionV=line` uses the typo line box that
/// contains the character origin. When precede wraps in the same content width
/// as the character H origin, that is the last wrap row (the character sits after
/// the precede text). First-line (no wrap) stays at `para_top`. Mixed-style
/// precede without `precede_wrap` stays NI — do not invent a later-line origin.
fn line_from_box(
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    content_w: i64,
    para_top: i64,
    dpi: RenderDpi,
) -> Result<(i64, i64), Error> {
    match precede {
        FloatPrecede::Complex => Err(unsupported()),
        FloatPrecede::Simple {
            full_twip,
            line_sz,
            ..
        } => {
            let span = line_advance_twip(line_sz)?;
            if full_twip <= content_w {
                return Ok((para_top, span));
            }
            let wrap = precede_wrap.ok_or_else(unsupported)?;
            let rows = wrap_text_lines(
                &wrap.text,
                wrap.sz,
                content_w,
                dpi,
                &wrap.fonts,
                wrap.bold,
                wrap.italic,
                false,
            )?;
            if rows.is_empty() {
                return Err(unsupported());
            }
            let line_index = u64::try_from(rows.len().saturating_sub(1)).map_err(|_| unsupported())?;
            let origin = para_top.saturating_add(line_offset_twip(line_index, line_sz)?);
            Ok((origin, span))
        }
    }
}

fn character_origin_twip(
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    body_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    match precede {
        FloatPrecede::Complex => Err(unsupported()),
        FloatPrecede::Simple {
            full_twip,
            origin_twip,
            ..
        } => {
            if full_twip <= body_w {
                return Ok(origin_twip);
            }
            let wrap = precede_wrap.ok_or_else(unsupported)?;
            let rows = wrap_text_lines(
                &wrap.text,
                wrap.sz,
                body_w,
                dpi,
                &wrap.fonts,
                wrap.bold,
                wrap.italic,
                false,
            )?;
            let last = rows.last().ok_or_else(unsupported)?;
            let mut chars = last.chars();
            let Some(_) = chars.next_back() else {
                return Err(unsupported());
            };
            let prefix: String = chars.collect();
            typo_width_twip(&prefix, wrap.sz, &wrap.fonts, dpi, wrap.bold, wrap.italic)
        }
    }
}

fn resolve_pos_v(
    pos: &FloatPosV,
    height_twip: i64,
    page_h: i64,
    margin_top: i64,
    body_h: i64,
    para_top: i64,
    precede: FloatPrecede,
    precede_wrap: Option<&FloatPrecedeWrap>,
    content_w: i64,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    match pos {
        FloatPosV::Offset { from, emu } => {
            let origin = match from {
                VFrom::Page => 0,
                VFrom::Margin => margin_top,
                VFrom::Paragraph => para_top,
                VFrom::Line => {
                    line_from_box(precede, precede_wrap, content_w, para_top, dpi)?.0
                }
            };
            Ok(origin.saturating_add(emu_twip(*emu)?))
        }
        FloatPosV::Align { from, align } => {
            let (origin, span) = match from {
                VFrom::Page => (0, page_h),
                VFrom::Margin => (margin_top, body_h),
                // Official ExportAsFixedFormat paints paragraph center/bottom
                // at the same origin as top. Do not invent a paragraph-height shift.
                VFrom::Paragraph => (para_top, 0),
                // Official typo line box of the wrap row that holds the character
                // origin (same content-width first-pass wrap as character H).
                VFrom::Line => line_from_box(precede, precede_wrap, content_w, para_top, dpi)?,
            };
            Ok(match from {
                VFrom::Paragraph => origin,
                _ => match align {
                    AlignV::Top => origin,
                    AlignV::Center => origin.saturating_add((span.saturating_sub(height_twip)) / 2),
                    AlignV::Bottom => origin.saturating_add(span.saturating_sub(height_twip)),
                },
            })
        }
    }
}

fn place_floats(
    floats: &[PendingFloat],
    para_top: i64,
    page: &mut Page,
    page_index: usize,
    wrap_boxes: &mut Vec<WrapBox>,
    page_w: i64,
    page_h: i64,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    content_left: i64,
    content_w: i64,
    dpi: RenderDpi,
    want_breaks: u32,
) -> Result<(), Error> {
    for img in floats {
        if img.breaks_before != want_breaks {
            continue;
        }
        let w_twip = emu_twip(img.cx_emu)?;
        let h_twip = emu_twip(img.cy_emu)?;
        if w_twip <= 0 || h_twip <= 0 {
            return Err(unsupported());
        }
        let left = resolve_pos_h(
            &img.pos_h,
            w_twip,
            page_w,
            margin_left,
            body_w,
            content_left,
            content_w,
            img.precede,
            img.precede_wrap.as_ref(),
            dpi,
        )?;
        let mut top = resolve_pos_v(
            &img.pos_v,
            h_twip,
            page_h,
            margin_top,
            body_h,
            para_top,
            img.precede,
            img.precede_wrap.as_ref(),
            content_w,
            dpi,
        )?;
        // Official square (and other wrapping) first-line line-center/bottom stay
        // at the paragraph origin; wrapNone may go above it. Do not invent a
        // later-line clamp.
        if uses_line_from(&img.pos_v) && !matches!(img.wrap, FloatWrap::None) && top < para_top {
            top = para_top;
        }
        if left < 0 || top < 0 {
            return Err(unsupported());
        }
        let ext_w_px = i64::from(emu_px(img.cx_emu, dpi)?);
        let ext_h_px = i64::from(emu_px(img.cy_emu, dpi)?);
        let mut left = left;
        let mut top = top;
        let dw = i64::from(img.width_px) - ext_w_px;
        let dh = i64::from(img.height_px) - ext_h_px;
        if dw != 0 || dh != 0 {
            left = left.saturating_sub(px_to_twip(dw / 2, dpi));
            top = top.saturating_sub(px_to_twip(dh / 2, dpi));
        }
        let right = left.saturating_add(px_to_twip(i64::from(img.width_px), dpi));
        let bottom = top.saturating_add(px_to_twip(i64::from(img.height_px), dpi));
        if (left < 0 || top < 0 || right > page_w || bottom > page_h) && !img.watermark {
            return Err(unsupported());
        }
        page.images.push(ImageBlit {
            left_twip: left,
            top_twip: top,
            width_px: img.width_px,
            height_px: img.height_px,
            rgba: img.rgba.clone(),
            front: !img.behind,
            watermark: img.watermark,
        });
        if img.wrap != FloatWrap::None {
            wrap_boxes.push(WrapBox {
                page: page_index,
                left,
                top,
                right,
                bottom,
                dist_t: img.dist_t,
                dist_b: img.dist_b,
                dist_l: img.dist_l,
                dist_r: img.dist_r,
                mode: img.wrap,
                side: img.side,
                polygon: img.polygon.clone(),
            });
        }
    }
    Ok(())
}

fn current_page(pages: &[Page]) -> usize {
    pages.len().saturating_sub(1)
}

fn top_and_bottom_bump(boxes: &[WrapBox], page: usize, line_y: i64, line_h: i64) -> Option<i64> {
    let mut bump = None;
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::TopAndBottom)
    {
        let top = b.top.saturating_sub(b.dist_t);
        let bot = b.bottom.saturating_add(b.dist_b);
        if line_y < bot && line_y.saturating_add(line_h) > top {
            bump = Some(bump.map_or(bot, |n: i64| n.max(bot)));
        }
    }
    bump
}

fn square_bottom_bump(boxes: &[WrapBox], page: usize, line_y: i64, line_h: i64) -> Option<i64> {
    let mut bump = None;
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::Square)
    {
        let top = b.top.saturating_sub(b.dist_t);
        let bot = b.bottom.saturating_add(b.dist_b);
        if line_y < bot && line_y.saturating_add(line_h) > top {
            bump = Some(bump.map_or(bot, |n: i64| n.max(bot)));
        }
    }
    bump
}

fn poly_x_range(pts: &[(i64, i64)], y0: f64, y1: f64) -> Option<(f64, f64)> {
    if y1 < y0 || pts.len() < 3 {
        return None;
    }
    let mut xs: Vec<f64> = Vec::new();
    let n = pts.len();
    for i in 0..n {
        let (x1, y1p) = (pts[i].0 as f64, pts[i].1 as f64);
        let (x2, y2p) = (pts[(i + 1) % n].0 as f64, pts[(i + 1) % n].1 as f64);
        let ymin = y1p.min(y2p);
        let ymax = y1p.max(y2p);
        if ymax < y0 || ymin > y1 {
            continue;
        }
        if y1p == y2p {
            xs.push(x1);
            xs.push(x2);
            continue;
        }
        if y1p >= y0 && y1p <= y1 {
            xs.push(x1);
        }
        if y2p >= y0 && y2p <= y1 {
            xs.push(x2);
        }
        let x_at = |y: f64| x1 + (x2 - x1) * (y - y1p) / (y2p - y1p);
        if y0 > ymin && y0 < ymax {
            xs.push(x_at(y0));
        }
        if y1 > ymin && y1 < ymax {
            xs.push(x_at(y1));
        }
    }
    if xs.is_empty() {
        return None;
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !min_x.is_finite() || !max_x.is_finite() {
        return None;
    }
    Some((min_x, max_x))
}

/// Official packing: the typo-line exclusion is the union of the picture box
/// and the polygon silhouette expanded by distL/R. The polygon cannot shrink
/// the exclusion inside the picture box.
fn polygon_blocked(b: &WrapBox, line_y: i64, line_h: i64) -> (i64, i64) {
    let img_l = b.left;
    let img_r = b.right;
    let img_t = b.top;
    let img_b = b.bottom;
    let Some(pts) = b.polygon.as_deref() else {
        return (
            img_l.saturating_sub(b.dist_l),
            img_r.saturating_add(b.dist_r),
        );
    };
    let h = (img_b - img_t) as f64;
    let w = (img_r - img_l) as f64;
    if h <= 0.0 || w <= 0.0 {
        return (img_l, img_r);
    }
    let y0 = ((line_y - img_t) as f64 / h) * (WRAP_POLYGON_SPACE as f64);
    let y1 = ((line_y.saturating_add(line_h) - img_t) as f64 / h) * (WRAP_POLYGON_SPACE as f64);
    let y0c = y0.max(0.0);
    let y1c = y1.min(WRAP_POLYGON_SPACE as f64);
    let Some((px0, px1)) = poly_x_range(pts, y0c, y1c) else {
        return (img_l, img_r);
    };
    let to_twip = |px: f64| img_l + ((px / (WRAP_POLYGON_SPACE as f64)) * w).round() as i64;
    let l = to_twip(px0).saturating_sub(b.dist_l).min(img_l);
    let r = to_twip(px1).saturating_add(b.dist_r).max(img_r);
    (l, r)
}

fn square_gaps(
    boxes: &[WrapBox],
    page: usize,
    line_y: i64,
    line_h: i64,
    content_left: i64,
    content_right: i64,
) -> Vec<(i64, i64)> {
    let mut blocked: Vec<(i64, i64)> = Vec::new();
    let mut sides: Vec<(WrapSide, i64, i64)> = Vec::new();
    for b in boxes
        .iter()
        .filter(|b| b.page == page && b.mode == FloatWrap::Square)
    {
        let top = b.top.saturating_sub(b.dist_t);
        let bot = b.bottom.saturating_add(b.dist_b);
        if line_y >= bot || line_y.saturating_add(line_h) <= top {
            continue;
        }
        let (l, r) =
            if b.polygon.is_some() && line_y < b.bottom && line_y.saturating_add(line_h) > b.top {
                polygon_blocked(b, line_y, line_h)
            } else {
                (
                    b.left.saturating_sub(b.dist_l),
                    b.right.saturating_add(b.dist_r),
                )
            };
        blocked.push((l, r));
        sides.push((b.side, l, r));
    }
    if blocked.is_empty() {
        let w = content_right.saturating_sub(content_left);
        return if w > 0 {
            vec![(content_left, w)]
        } else {
            Vec::new()
        };
    }
    blocked.sort_by_key(|p| p.0);
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (l, r) in blocked {
        if let Some(last) = merged.last_mut() {
            if l <= last.1 {
                last.1 = last.1.max(r);
                continue;
            }
        }
        merged.push((l, r));
    }
    let mut gaps: Vec<(i64, i64)> = Vec::new();
    let mut cursor = content_left;
    for (l, r) in merged {
        if l > cursor {
            let w = l - cursor;
            if w > 0 {
                gaps.push((cursor, w));
            }
        }
        cursor = cursor.max(r);
    }
    if content_right > cursor {
        gaps.push((cursor, content_right - cursor));
    }
    for (side, l, r) in &sides {
        match side {
            WrapSide::Both => {}
            WrapSide::Left => gaps.retain(|(x, w)| x.saturating_add(*w) <= *l),
            WrapSide::Right => gaps.retain(|(x, _)| *x >= *r),
            WrapSide::Largest => {}
        }
    }
    if sides.iter().any(|(s, _, _)| *s == WrapSide::Largest) && gaps.len() > 1 {
        if let Some(best) = gaps.iter().copied().max_by_key(|(_, w)| *w) {
            gaps = vec![best];
        }
    }
    gaps
}

fn typo_last_line_for_precede(text: &str) -> String {
    let last = text
        .rsplit(['\n', '\u{0c}', '\u{0e}'])
        .next()
        .unwrap_or(text);
    last.replace('\t', "")
}

enum FloatSegBreak {
    Hard,
    Page,
}

fn float_text_sections(text: &str) -> Result<Vec<(String, Option<FloatSegBreak>)>, Error> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let br = match ch {
            '\n' => Some(FloatSegBreak::Hard),
            '\u{0c}' | '\u{0e}' => Some(FloatSegBreak::Page),
            _ => None,
        };
        if let Some(kind) = br {
            if cur.is_empty() {
                return Err(unsupported());
            }
            out.push((std::mem::take(&mut cur), Some(kind)));
        } else {
            cur.push(ch);
        }
    }
    if cur.is_empty() {
        return Err(unsupported());
    }
    out.push((cur, None));
    Ok(out)
}

fn typo_special(line: &PendingText) -> bool {
    line.char_spacing_twip != 0
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.vert_align != VertAlign::Baseline
        || line.w_scale_pct != 100
}

fn pending_typo_width(line: &PendingText, text: &str, dpi: RenderDpi) -> Result<i64, Error> {
    if line.w_scale_pct != 100 {
        typo_width_twip_scaled(
            text,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.w_scale_pct,
        )
    } else if line.char_spacing_twip != 0 {
        typo_width_spaced(
            text,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
            line.char_spacing_twip,
        )
    } else {
        typo_width_twip(text, line.sz, &line.fonts, dpi, line.bold, line.italic)
    }
}

fn push_pending_float_text(
    page: &mut Page,
    line: &PendingText,
    text: &str,
    gx: i64,
    gw: i64,
    y: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        return Err(unsupported());
    }
    let measured = text.trim_end_matches(' ');
    if line.bidi {
        // Official bidi plus float wrap was not measured.
        return Err(unsupported());
    }
    let left_twip = align_text_left(
        gx,
        gw,
        if measured.is_empty() { text } else { measured },
        line.sz,
        &line.fonts,
        dpi,
        line.bold,
        line.italic,
        line.jc,
    )?;
    let (paint_sz, top_twip) = if line.vert_align == VertAlign::Baseline {
        (line.sz, y)
    } else {
        let paint_sz = super_sz(line.sz);
        (
            paint_sz,
            vert_align_top_twip(
                y,
                line.sz,
                paint_sz,
                line.vert_align,
                &line.fonts,
                dpi,
                line.bold,
                line.italic,
            )?,
        )
    };
    page.texts.push(TextLine {
        text: text.to_string(),
        sz: paint_sz,
        left_twip,
        top_twip,
        body_w_twip: gw,
        fonts: line.fonts.clone(),
        color: line.color,
        bold: line.bold,
        italic: line.italic,
        super_script: false,
        char_spacing_twip: line.char_spacing_twip,
        w_scale_pct: line.w_scale_pct,
        underline: UnderlineKind::None,
        strike: StrikeKind::None,

        outline: false,
        justify: JustifyPaint::None,
        justify_gap_twip: 0,
        justify_rem: 0,
        auto_space: line.auto_space,
    });
    Ok(())
}

fn mixed_text_allows_unwrapped_float(mixed: &PendingMixed) -> Result<(), Error> {
    if mixed.indent_twip != 0 || mixed.word_wrap_off {
        // Official first/hanging/right or left indent plus mixed+float, and
        // wordWrap off plus float, were not measured.
        return Err(unsupported());
    }
    if mixed.parts.is_empty() {
        return Err(unsupported());
    }
    let mut saw_small = false;
    for part in &mixed.parts {
        match part {
            InlinePart::Text {
                text,
                char_spacing_twip,
                has_no_break_hyphen,
                has_soft_hyphen,
                vert_align,
                w_scale_pct,
                highlight,
                underline,
                strike,
                ..
            } => {
                if text.contains('\t')
                    || text.contains('\n')
                    || text.contains('\u{0c}')
                    || text.contains('\u{0e}')
                {
                    return Err(unsupported());
                }
                if *char_spacing_twip != 0
                    || *has_no_break_hyphen
                    || *has_soft_hyphen
                    || *w_scale_pct != 100
                    || *underline != UnderlineKind::None
                    || *strike != StrikeKind::None
                    || highlight.is_some()
                {
                    return Err(unsupported());
                }
                match *vert_align {
                    VertAlign::Baseline => {}
                    VertAlign::SameBaseline => saw_small = true,
                    VertAlign::Super | VertAlign::Sub => return Err(unsupported()),
                }
            }
            _ => return Err(unsupported()),
        }
    }
    if !saw_small {
        // Unwrapped smallCaps is the official-exported mixed+float case.
        return Err(unsupported());
    }
    Ok(())
}

fn layout_mixed_with_floats(
    mixed: &PendingMixed,
    floats: &[PendingFloat],
    wrap_boxes: &mut Vec<WrapBox>,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    page_bottom: i64,
    dpi: RenderDpi,
    n_cols: i64,
) -> Result<(), Error> {
    if n_cols > 1 {
        return Err(unsupported());
    }
    mixed_text_allows_unwrapped_float(mixed)?;
    let adv = line_advance_spaced(DEFAULT_SZ, mixed.line)?;
    let first_lead = mixed.before_twip.max(0);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        page_bottom,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    let page_index = current_page(pages);
    place_floats(
        floats,
        *y,
        pages.last_mut().ok_or_else(unsupported)?,
        page_index,
        wrap_boxes,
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
    let first_left = margin_left;
    let first_w = body_w;
    let gaps = prepare_float_typo_line(
        wrap_boxes,
        pages,
        y,
        at_page_top,
        true,
        first_left,
        first_left,
        first_w,
        first_w,
        margin_top,
        page_bottom,
        adv,
    )?;
    let (gx, gw) = gaps[0];
    let lines = wrap_mixed_lines(mixed, gx, gw, dpi)?;
    if lines.len() != 1 {
        // Official wrapping of smallCaps plus float wrap was not measured.
        return Err(unsupported());
    }
    let line = &lines[0];
    place_mixed_line(pages.last_mut().ok_or_else(unsupported)?, line, *y, dpi)?;
    *y = y.saturating_add(line.height_twip);
    *at_page_top = false;
    *y = y.saturating_add(mixed.after_twip.max(0));
    Ok(())
}

fn layout_text_with_floats(
    line: &PendingText,
    floats: &[PendingFloat],
    wrap_boxes: &mut Vec<WrapBox>,
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    margin_left: i64,
    margin_top: i64,
    body_w: i64,
    body_h: i64,
    page_w: i64,
    page_h: i64,
    page_bottom: i64,
    dpi: RenderDpi,
    n_cols: i64,
) -> Result<(), Error> {
    if matches!(line.jc, Some(AlignPara::Both) | Some(AlignPara::Distribute)) {
        return Err(unsupported());
    }
    if line.list_marker.is_some() {
        // Numbering plus float wrap was not official-exported.
        return Err(unsupported());
    }
    let special = typo_special(line);
    if n_cols > 1 && (line.text.contains('\u{0c}') || line.text.contains('\u{0e}')) {
        // Official page or column break plus float wrap inside a multi-column
        // section was not measured.
        return Err(unsupported());
    }
    if special
        && (line.text.contains('\n')
            || line.text.contains('\t')
            || line.text.contains('\u{0c}')
            || line.text.contains('\u{0e}'))
    {
        // Official spacing, hyphen, vertAlign, or w:w plus a break or tab
        // was not measured with float wrap.
        return Err(unsupported());
    }
    let (first_left, rest_left, first_w, rest_w) = indent_boxes_of(line, margin_left, body_w)?;
    reject_unmeasured_wrapped_character(
        floats,
        line,
        first_left,
        rest_left,
        first_w,
        rest_w,
        margin_left,
        body_w,
    )?;
    let adv = text_line_advance_twip(line)?;
    let first_lead = line.before_twip.max(0);
    ensure_space(
        pages,
        y,
        at_page_top,
        margin_top,
        page_bottom,
        first_lead.saturating_add(adv),
    )?;
    *y = y.saturating_add(first_lead);
    let mut first_typo = true;
    let page_index = current_page(pages);
    place_floats(
        floats,
        *y,
        pages.last_mut().ok_or_else(unsupported)?,
        page_index,
        wrap_boxes,
        page_w,
        page_h,
        margin_left,
        margin_top,
        body_w,
        body_h,
        first_left,
        first_w,
        dpi,
        0,
    )?;
    let mapped = if n_cols <= 1 {
        line.text.replace('\u{0e}', "\u{0c}")
    } else {
        line.text.clone()
    };
    let sections = float_text_sections(&mapped)?;
    let mut breaks_done = 0u32;
    for (seg, br) in sections {
        if special {
            layout_special_or_tab_with_floats(
                line,
                &seg,
                true,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        } else if seg.contains('\t') {
            layout_special_or_tab_with_floats(
                line,
                &seg,
                false,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        } else {
            layout_plain_segment_with_floats(
                line,
                &seg,
                wrap_boxes,
                pages,
                y,
                at_page_top,
                first_left,
                rest_left,
                first_w,
                rest_w,
                &mut first_typo,
                margin_top,
                page_bottom,
                adv,
                dpi,
            )?;
        }
        if let Some(FloatSegBreak::Page) = br {
            start_new_page(pages, y, at_page_top, margin_top);
            first_typo = false;
            breaks_done = breaks_done.saturating_add(1);
            let page_index = current_page(pages);
            place_floats(
                floats,
                *y,
                pages.last_mut().ok_or_else(unsupported)?,
                page_index,
                wrap_boxes,
                page_w,
                page_h,
                margin_left,
                margin_top,
                body_w,
                body_h,
                first_left,
                first_w,
                dpi,
                breaks_done,
            )?;
        } else if let Some(FloatSegBreak::Hard) = br {
            first_typo = false;
        }
    }
    *y = y.saturating_add(line.after_twip.max(0));
    Ok(())
}

fn prepare_float_typo_line(
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_typo: bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
) -> Result<Vec<(i64, i64)>, Error> {
    let mut stalled = 0u32;
    loop {
        ensure_space(pages, y, at_page_top, margin_top, page_bottom, adv)?;
        let page_index = current_page(pages);
        if let Some(bump) = top_and_bottom_bump(wrap_boxes, page_index, *y, adv) {
            if bump > *y {
                *y = bump;
                *at_page_top = false;
                stalled = 0;
                continue;
            }
        }
        let (line_left, line_right) = if first_typo {
            (first_left, first_left.saturating_add(first_w))
        } else {
            (rest_left, rest_left.saturating_add(rest_w))
        };
        let gaps = square_gaps(wrap_boxes, page_index, *y, adv, line_left, line_right);
        if gaps.is_empty() {
            if let Some(bump) = square_bottom_bump(wrap_boxes, page_index, *y, adv) {
                if bump > *y {
                    *y = bump;
                    *at_page_top = false;
                    stalled = 0;
                    continue;
                }
            }
            stalled += 1;
            if stalled > 2 {
                return Err(unsupported());
            }
            return Err(unsupported());
        }
        return Ok(gaps);
    }
}

fn layout_special_or_tab_with_floats(
    line: &PendingText,
    seg: &str,
    special: bool,
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    first_typo: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    if seg.is_empty() {
        return Err(unsupported());
    }
    let gaps = prepare_float_typo_line(
        wrap_boxes,
        pages,
        y,
        at_page_top,
        *first_typo,
        first_left,
        rest_left,
        first_w,
        rest_w,
        margin_top,
        page_bottom,
        adv,
    )?;
    let (gx, gw) = gaps[0];
    if special {
        let w = pending_typo_width(line, seg, dpi)?;
        if w > gw {
            // Wrapping plus spacing, hyphen marks, vertAlign, or w:w was not official-exported.
            return Err(unsupported());
        }
        push_pending_float_text(
            pages.last_mut().ok_or_else(unsupported)?,
            line,
            seg,
            gx,
            gw,
            *y,
            dpi,
        )?;
    } else {
        let origin = if *first_typo { first_left } else { rest_left };
        if gx < origin {
            return Err(unsupported());
        }
        let typo_left = origin.max(gx);
        let content_right = gx.saturating_add(gw);
        let segs = tab_segments(
            seg,
            typo_left,
            origin,
            content_right,
            line.tab_stop_twip,
            line.sz,
            &line.fonts,
            dpi,
            line.bold,
            line.italic,
        )?;
        let page = pages.last_mut().ok_or_else(unsupported)?;
        for (x, text) in segs {
            page.texts.push(TextLine {
                text,
                sz: line.sz,
                left_twip: x,
                top_twip: *y,
                body_w_twip: gw,
                fonts: line.fonts.clone(),
                color: line.color,
                bold: line.bold,
                italic: line.italic,
                super_script: false,
                char_spacing_twip: 0,
                w_scale_pct: line.w_scale_pct,
                underline: UnderlineKind::None,
                strike: StrikeKind::None,

                outline: false,
                justify: JustifyPaint::None,
                justify_gap_twip: 0,
                justify_rem: 0,
                auto_space: line.auto_space,
            });
        }
    }
    *first_typo = false;
    *y = y.saturating_add(adv);
    *at_page_top = false;
    Ok(())
}

fn layout_plain_segment_with_floats(
    line: &PendingText,
    seg: &str,
    wrap_boxes: &[WrapBox],
    pages: &mut Vec<Page>,
    y: &mut i64,
    at_page_top: &mut bool,
    first_left: i64,
    rest_left: i64,
    first_w: i64,
    rest_w: i64,
    first_typo: &mut bool,
    margin_top: i64,
    page_bottom: i64,
    adv: i64,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let mut rest = seg.to_string();
    let mut stalled = 0u32;
    while !rest.is_empty() {
        let gaps = prepare_float_typo_line(
            wrap_boxes,
            pages,
            y,
            at_page_top,
            *first_typo,
            first_left,
            rest_left,
            first_w,
            rest_w,
            margin_top,
            page_bottom,
            adv,
        )?;
        let mut consumed = false;
        for (gx, gw) in gaps {
            if rest.is_empty() {
                break;
            }
            match fit_text_chunk(&rest, line.sz, &line.fonts, gw, dpi, line.bold, line.italic)? {
                Some((prefix, tail)) if !prefix.is_empty() => {
                    push_pending_float_text(
                        pages.last_mut().ok_or_else(unsupported)?,
                        line,
                        &prefix,
                        gx,
                        gw,
                        *y,
                        dpi,
                    )?;
                    rest = tail.trim_start().to_string();
                    consumed = true;
                }
                _ => {}
            }
        }
        if !consumed {
            stalled += 1;
            if stalled > 2 {
                return Err(unsupported());
            }
            let page_index = current_page(pages);
            if let Some(bump) = square_bottom_bump(wrap_boxes, page_index, *y, adv) {
                if bump > *y {
                    *y = bump;
                    *at_page_top = false;
                    continue;
                }
            }
            return Err(unsupported());
        }
        stalled = 0;
        *first_typo = false;
        *y = y.saturating_add(adv);
        *at_page_top = false;
    }
    Ok(())
}

fn sample_rgba(src: &[u8], src_w: u32, src_h: u32, x: i64, y: i64) -> [f64; 4] {
    let x = x.clamp(0, i64::from(src_w) - 1) as usize;
    let y = y.clamp(0, i64::from(src_h) - 1) as usize;
    let i = (y * src_w as usize + x) * 4;
    [
        f64::from(src[i]),
        f64::from(src[i + 1]),
        f64::from(src[i + 2]),
        f64::from(src[i + 3]),
    ]
}

/// 双线性把源 RGBA 缩到 extent 像素。尺寸以截断后的 extent 为准。
fn scale_rgba(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dest_w: u32,
    dest_h: u32,
) -> Result<Vec<u8>, Error> {
    if dest_w == 0
        || dest_h == 0
        || u64::from(dest_w) > MAX_PX
        || u64::from(dest_h) > MAX_PX
        || src_w == 0
        || src_h == 0
    {
        return Err(unsupported());
    }
    let expect = (src_w as usize)
        .checked_mul(src_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    if src_w == dest_w && src_h == dest_h {
        return Ok(src.to_vec());
    }
    let mut dest = vec![0u8; (dest_w as usize) * (dest_h as usize) * 4];
    let sw = f64::from(src_w);
    let sh = f64::from(src_h);
    let dw = f64::from(dest_w);
    let dh = f64::from(dest_h);
    for y in 0..dest_h {
        let sy = (f64::from(y) + 0.5) * sh / dh - 0.5;
        let y0 = sy.floor() as i64;
        let fy = sy - y0 as f64;
        let y1 = y0 + 1;
        for x in 0..dest_w {
            let sx = (f64::from(x) + 0.5) * sw / dw - 0.5;
            let x0 = sx.floor() as i64;
            let fx = sx - x0 as f64;
            let x1 = x0 + 1;
            let c00 = sample_rgba(src, src_w, src_h, x0, y0);
            let c10 = sample_rgba(src, src_w, src_h, x1, y0);
            let c01 = sample_rgba(src, src_w, src_h, x0, y1);
            let c11 = sample_rgba(src, src_w, src_h, x1, y1);
            let o = (y as usize * dest_w as usize + x as usize) * 4;
            for c in 0..4 {
                let v0 = c00[c] + (c10[c] - c00[c]) * fx;
                let v1 = c01[c] + (c11[c] - c01[c]) * fx;
                dest[o + c] = (v0 + (v1 - v0) * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Ok(dest)
}

fn crop_rgba(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    sx: u32,
    sy: u32,
    sw: u32,
    sh: u32,
) -> Result<Vec<u8>, Error> {
    if sx.checked_add(sw).is_none_or(|end| end > src_w)
        || sy.checked_add(sh).is_none_or(|end| end > src_h)
        || sw == 0
        || sh == 0
    {
        return Err(unsupported());
    }
    let expect = (src_w as usize)
        .checked_mul(src_h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(unsupported)?;
    if src.len() != expect {
        return Err(unsupported());
    }
    if sx == 0 && sy == 0 && sw == src_w && sh == src_h {
        return Ok(src.to_vec());
    }
    let mut dest = Vec::with_capacity((sw as usize) * (sh as usize) * 4);
    for row in 0..sh {
        let i = (((sy + row) as usize) * (src_w as usize) + sx as usize) * 4;
        dest.extend_from_slice(&src[i..i + (sw as usize) * 4]);
    }
    Ok(dest)
}

/// 裁剪四边落到整像素时，返回源图上的窗口。没有裁剪或全 0 时返回 `None`。
/// 半像素百分比或空窗口让整页失败。与 PPT `source_window` / `percent_px` 同一套算法。
fn src_rect_window(
    blip_fill: &Element,
    image_w: u32,
    image_h: u32,
) -> Result<Option<(u32, u32, u32, u32)>, Error> {
    let Some(rect) = blip_fill.child_by_local("srcRect") else {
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
    let left = percent_px(l, image_w).ok_or_else(unsupported)?;
    let top = percent_px(t, image_h).ok_or_else(unsupported)?;
    let right = percent_px(r, image_w).ok_or_else(unsupported)?;
    let bottom = percent_px(b, image_h).ok_or_else(unsupported)?;
    let Some(src_w) = image_w.checked_sub(left).and_then(|w| w.checked_sub(right)) else {
        return Err(unsupported());
    };
    let Some(src_h) = image_h.checked_sub(top).and_then(|h| h.checked_sub(bottom)) else {
        return Err(unsupported());
    };
    if src_w == 0 || src_h == 0 {
        return Err(unsupported());
    }
    Ok(Some((left, top, src_w, src_h)))
}

fn percent_attr(el: &Element, name: &str) -> Result<i64, Error> {
    match el.attr_local(name) {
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
        rect.attr_local(name)
            .is_some_and(|raw| raw.parse::<i64>().ok() != Some(0))
    })
}

/// 空或 amt=100000 的 `a:alphaModFix` 视为无操作并返回 None。
/// 0..=100000 的其它 amt 返回该比例，由调用方按已有 8 位 src-over 乘到像素 alpha。
/// 非法 amt、多个 alphaModFix、或其它 alpha 效果仍 NI。
fn blip_alpha_mod(blip: &Element) -> Result<Option<u32>, Error> {
    let mut amt: Option<u32> = None;
    for el in blip.element_children() {
        let n = el.local_name();
        if n == "alphaModFix" {
            if amt.is_some() || el.element_children().next().is_some() {
                return Err(unsupported());
            }
            match el.attr_local("amt") {
                None | Some("100000") => amt = Some(100_000),
                Some(raw) => {
                    let v: i64 = raw.parse().map_err(|_| unsupported())?;
                    if !(0..=100_000).contains(&v) {
                        return Err(unsupported());
                    }
                    amt = Some(v as u32);
                }
            }
            continue;
        }
        if n == "alpha" || n.contains("alpha") {
            return Err(unsupported());
        }
    }
    Ok(amt.filter(|&v| v != 100_000))
}

fn apply_alpha_mod(rgba: &mut [u8], amt: u32) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        px[3] = ((a * amt + 50_000) / 100_000).min(255) as u8;
    }
}

fn find_local_desc<'a>(root: &'a Element, local: &str) -> Option<&'a Element> {
    if root.local_name() == local {
        return Some(root);
    }
    for child in root.element_children() {
        if let Some(found) = find_local_desc(child, local) {
            return Some(found);
        }
    }
    None
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().map_err(|_| unsupported())?;
    let info = reader.info();
    let w = info.width;
    let h = info.height;
    if !(1..=MAX_PX).contains(&(w as u64)) || !(1..=MAX_PX).contains(&(h as u64)) {
        return Err(unsupported());
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|_| unsupported())?;
    let data = &buf[..frame.buffer_size()];
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    match frame.color_type {
        png::ColorType::Rgb => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for chunk in data.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        png::ColorType::Rgba => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            rgba.extend_from_slice(data);
        }
        png::ColorType::Grayscale => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for &g in data {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if frame.bit_depth != png::BitDepth::Eight {
                return Err(unsupported());
            }
            for chunk in data.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
        }
        _ => return Err(unsupported()),
    }
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return Err(unsupported());
    }
    Ok((w, h, rgba))
}

/// 空单元格自动行高（仅 DEFAULT_SZ / 空单元格路径）。
/// Word COM：默认表 Top/Bottom padding=0、Left/Right=5.4pt(=108twip)；空单元格段落
/// Font=11、SpaceBefore=0，LineSpacing≈13.9pt（≈278–279 twip）。
/// TTF 单倍 `line_advance(22)=268` twip；与 Word 单元格行框差 **11 twip（0.55pt）**。
/// 96dpi PDF 横线累计验证 2–5 行：114/132/151/170/188/207。非 Calibri11 空行不走此常数。
fn empty_auto_row_twip() -> Result<i64, Error> {
    Ok(line_advance_twip(DEFAULT_SZ)?.saturating_add(11))
}

/// 单元格行框：默认 11 磅走已对照过的空单元格自动行高（TTF 单倍 + 11 twip）；其它字号用 TTF 单倍。
fn parse_tbl_cell_mar(
    el: &Element,
    top: &mut i64,
    left: &mut i64,
    bottom: &mut i64,
    right: &mut i64,
) -> Result<(), Error> {
    for side in el.element_children() {
        let raw = side.attr_local("w").ok_or_else(unsupported)?;
        let n = parse_twip(raw)?;
        if n < 0 {
            return Err(unsupported());
        }
        let ty = side.attr_local("type").unwrap_or("dxa");
        if ty != "dxa" {
            return Err(unsupported());
        }
        match side.local_name() {
            "top" => *top = n,
            "left" | "start" => *left = n,
            "bottom" => *bottom = n,
            "right" | "end" => *right = n,
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn inner_cell_width(col_w: i64, table: &PendingTable, indent: i64) -> Result<i64, Error> {
    let inner = col_w
        .saturating_sub(table.margin_left.max(0))
        .saturating_sub(table.margin_right.max(0))
        .saturating_sub(indent.max(0));
    if inner <= 0 {
        return Err(unsupported());
    }
    Ok(inner)
}

fn default_empty_after_nested_table(paras: &[CellPara], i: usize, flow: &ParaFlow) -> bool {
    // Official typo, 2x2 host with 0-margin borderless 720-twip nested
    // tables (depths 1–10, innermost empty or "A"): the required empty
    // paragraph immediately after a nested table does not add a typo line.
    // Leading empty before the table still keeps its line. Unmeasured
    // trailing typography (spacing, indent, shd, frame, borders, numbering)
    // stays uncollapsed.
    if i == 0 || !matches!(paras[i - 1], CellPara::Table(_)) {
        return false;
    }
    flow.before == 0
        && flow.after == 0
        && flow.line == LineSpacing::default()
        && flow.indent_first_delta == 0
        && flow.indent_right == 0
        && flow.shd_fill.is_none()
        && flow.pbdr.is_none()
        && flow.frame.is_none()
        && flow.num_id.is_none()
}

fn cell_paras_height(
    paras: &[CellPara],
    col_w: i64,
    table: &PendingTable,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let mut height = 0i64;
    for (i, para) in paras.iter().enumerate() {
        match para {
            CellPara::Empty(flow) => {
                if default_empty_after_nested_table(paras, i, flow) {
                    continue;
                }
                height = height
                    .saturating_add(flow.before.max(0))
                    .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                    .saturating_add(flow.after.max(0));
            }
            CellPara::Text(line) => {
                if line.bidi {
                    return Err(unsupported());
                }
                let inner = inner_cell_width(col_w, table, 0)?;
                let (_, _, first_w, rest_w) = indent_boxes_of(line, 0, inner)?;
                let rows = wrap_text_lines_var(
                    &line.text,
                    line.sz,
                    first_w,
                    rest_w,
                    dpi,
                    &line.fonts,
                    line.bold,
                    line.italic,
                    line.word_wrap_off,
                )?;
                reject_if_word_wrap_off(line.word_wrap_off, &line.text, &rows)?;
                reject_bidi_wrap(line, &rows)?;
                let n = i64::try_from(rows.len()).map_err(|_| unsupported())?;
                if n <= 0 {
                    return Err(unsupported());
                }
                height = height
                    .saturating_add(line.before_twip.max(0))
                    .saturating_add(cell_line_box_spaced(line.sz, line.line)?.saturating_mul(n))
                    .saturating_add(line.after_twip.max(0));
            }
            CellPara::Image(img) => {
                height = height.saturating_add(cell_image_para_height(img, col_w, table)?);
            }
            CellPara::InCellFloat { flow, img } => {
                // Official layoutInCell square left/top: image sits at the inline
                // cell origin, and the row also keeps the empty paragraph line box.
                let _ = inner_cell_width(col_w, table, img.indent_twip)?;
                let h = emu_twip(img.cy_emu)?;
                if h <= 0 {
                    return Err(unsupported());
                }
                height = height
                    .saturating_add(flow.before.max(0))
                    .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                    .saturating_add(h)
                    .saturating_add(flow.after.max(0));
            }
            CellPara::Mixed(mixed) => {
                height = height.saturating_add(cell_mixed_para_height(mixed, col_w, table, dpi)?);
            }
            CellPara::Table(inner) => {
                height = height.saturating_add(cell_nested_table_height(inner, col_w, table, dpi)?);
            }
        }
    }
    Ok(height)
}

fn table_row_heights(table: &PendingTable, dpi: RenderDpi) -> Result<Vec<i64>, Error> {
    if table.rows.is_empty() || table.col_widths.is_empty() {
        return Err(unsupported());
    }
    let n_cols = table.col_widths.len();
    let n_rows = table.rows.len();
    let merges = &table.merges;
    let mut heights = Vec::with_capacity(n_rows);
    for (ri, row) in table.rows.iter().enumerate() {
        let mut content = 0i64;
        let mut saw_unmerged = false;
        let mut ci = 0usize;
        for cell in &row.cells {
            let c0 = ci;
            let c1 = ci + cell.grid_span as usize;
            if c1 > n_cols {
                return Err(unsupported());
            }
            if cell.v_merge.is_none() {
                saw_unmerged = true;
                let w = col_span_width(&table.col_widths, c0, c1)?;
                let h = cell_paras_height(&cell.paras, w, table, dpi)?;
                content = content.max(h);
            }
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
        if !saw_unmerged {
            content = cell_line_box_spaced(DEFAULT_SZ, LineSpacing::default())?;
        }
        let with_mar = content
            .saturating_add(table.margin_top.max(0))
            .saturating_add(table.margin_bottom.max(0));
        let height = match row.height {
            RowHeight::Auto => with_mar,
            RowHeight::AtLeast(n) => with_mar.max(n),
            RowHeight::Exact(n) => n,
        };
        if height <= 0 {
            return Err(unsupported());
        }
        heights.push(height);
        let _ = ri;
    }
    for m in merges {
        if m.r1 <= m.r0 + 1 {
            continue;
        }
        let origin = origin_cell_at(&table.rows, m.r0, m.c0)?;
        let w = col_span_width(&table.col_widths, m.c0, m.c1)?;
        let need = cell_paras_height(&origin.paras, w, table, dpi)?
            .saturating_add(table.margin_top.max(0))
            .saturating_add(table.margin_bottom.max(0));
        let sum_h = row_span_height(&heights, m.r0, m.r1)?;
        if need > sum_h {
            if let Some(idx) = (m.r0..m.r1)
                .rev()
                .find(|&i| !matches!(table.rows[i].height, RowHeight::Exact(_)))
            {
                heights[idx] = heights[idx].saturating_add(need - sum_h);
            }
        }
    }
    Ok(heights)
}

fn cell_image_para_height(
    img: &PendingImage,
    col_w: i64,
    table: &PendingTable,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, table, img.indent_twip)?;
    let w = emu_twip(img.cx_emu)?;
    let h = emu_twip(img.cy_emu)?;
    if w > content_w || w <= 0 || h <= 0 {
        return Err(unsupported());
    }
    Ok(img
        .before_twip
        .max(0)
        .saturating_add(h)
        .saturating_add(img.after_twip.max(0)))
}

fn cell_mixed_para_height(
    mixed: &PendingMixed,
    col_w: i64,
    table: &PendingTable,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, table, mixed.indent_twip)?;
    let lines = wrap_mixed_lines(mixed, 0, content_w, dpi)?;
    let mut h = mixed
        .before_twip
        .max(0)
        .saturating_add(mixed.after_twip.max(0));
    for line in &lines {
        h = h.saturating_add(mixed_line_cell_height(line, mixed.line)?);
    }
    Ok(h)
}

fn cell_nested_table_height(
    inner: &PendingTable,
    col_w: i64,
    outer: &PendingTable,
    dpi: RenderDpi,
) -> Result<i64, Error> {
    let content_w = inner_cell_width(col_w, outer, inner.indent_twip)?;
    let inner_w: i64 = inner.col_widths.iter().copied().sum();
    if inner_w <= 0 || inner_w > content_w {
        return Err(unsupported());
    }
    let row_h = table_row_heights(inner, dpi)?;
    let table_h: i64 = row_h.iter().copied().sum();
    if table_h <= 0 {
        return Err(unsupported());
    }
    Ok(table_h)
}

fn mixed_line_cell_height(line: &MixedLine, spacing: LineSpacing) -> Result<i64, Error> {
    let mut h = line.height_twip;
    for seg in &line.segs {
        if let MixedSeg::Text { line_sz, .. } = seg {
            h = h.max(cell_line_box_spaced(*line_sz, spacing)?);
        }
    }
    Ok(h.max(1))
}

fn place_table_cells(
    table: &PendingTable,
    table_left: i64,
    table_top: i64,
    row_heights: &[i64],
    dpi: RenderDpi,
    page: &mut Page,
) -> Result<(), Error> {
    let n_cols = table.col_widths.len();
    for m in &table.merges {
        let origin = origin_cell_at(&table.rows, m.r0, m.c0)?;
        if matches!(origin.v_merge, Some(VMerge::Continue)) {
            continue;
        }
        let col_w = col_span_width(&table.col_widths, m.c0, m.c1)?;
        let span_h = row_span_height(row_heights, m.r0, m.r1)?;
        let cell_left = table_left.saturating_add(
            table.col_widths[..m.c0]
                .iter()
                .copied()
                .fold(0i64, i64::saturating_add),
        );
        let cell_top = table_top.saturating_add(
            row_heights[..m.r0]
                .iter()
                .copied()
                .fold(0i64, i64::saturating_add),
        );
        let cell_bottom = cell_top.saturating_add(span_h);
        let content_h = cell_paras_height(&origin.paras, col_w, table, dpi)?;
        let inner_h = span_h
            .saturating_sub(table.margin_top.max(0))
            .saturating_sub(table.margin_bottom.max(0));
        let extra = (inner_h.saturating_sub(content_h)).max(0);
        let shift = match origin.v_align {
            VAlign::Top => 0,
            VAlign::Center => extra / 2,
            VAlign::Bottom => extra,
        };
        let mut y = cell_top
            .saturating_add(table.margin_top.max(0))
            .saturating_add(shift);
        for (i, para) in origin.paras.iter().enumerate() {
            match para {
                CellPara::Empty(flow) => {
                    if default_empty_after_nested_table(&origin.paras, i, flow) {
                        continue;
                    }
                    y = y
                        .saturating_add(flow.before.max(0))
                        .saturating_add(cell_line_box_spaced(DEFAULT_SZ, flow.line)?)
                        .saturating_add(flow.after.max(0));
                }
                CellPara::Text(line) => {
                    if line.bidi {
                        return Err(unsupported());
                    }
                    let inner = inner_cell_width(col_w, table, 0)?;
                    let origin_left = cell_left.saturating_add(table.margin_left.max(0));
                    let (first_left, rest_left, first_w, rest_w) =
                        indent_boxes_of(line, origin_left, inner)?;
                    let rows = wrap_text_lines_var(
                        &line.text,
                        line.sz,
                        first_w,
                        rest_w,
                        dpi,
                        &line.fonts,
                        line.bold,
                        line.italic,
                        line.word_wrap_off,
                    )?;
                    reject_if_word_wrap_off(line.word_wrap_off, &line.text, &rows)?;
                    reject_bidi_wrap(line, &rows)?;
                    let adv = cell_line_box_spaced(line.sz, line.line)?;
                    y = y.saturating_add(line.before_twip.max(0));
                    let n_rows = rows.len();
                    for (i, row_text) in rows.into_iter().enumerate() {
                        if y.saturating_add(adv) > cell_bottom {
                            break;
                        }
                        let (base_left, content_w) = if i == 0 {
                            (first_left, first_w)
                        } else {
                            (rest_left, rest_w)
                        };
                        let text_w = typo_width_twip(
                            &row_text,
                            line.sz,
                            &line.fonts,
                            dpi,
                            line.bold,
                            line.italic,
                        )?;
                        let left_twip = match line.jc.unwrap_or(AlignPara::Left) {
                            AlignPara::Left | AlignPara::Both | AlignPara::Distribute => base_left,
                            AlignPara::Center => base_left
                                .saturating_add(((content_w.saturating_sub(text_w)) / 2).max(0)),
                            AlignPara::Right => {
                                base_left.saturating_add(content_w.saturating_sub(text_w).max(0))
                            }
                        };
                        let measured = row_text.trim_end_matches(' ');
                        let typo_w = if measured.is_empty() {
                            0
                        } else {
                            typo_width_twip(
                                measured,
                                line.sz,
                                &line.fonts,
                                dpi,
                                line.bold,
                                line.italic,
                            )?
                        };
                        let last_typo = i + 1 == n_rows;
                        let (justify, justify_gap_twip, justify_rem) =
                            justify_plan(&row_text, line.jc, last_typo, content_w, typo_w)?;
                        page.texts.push(TextLine {
                            text: row_text,
                            sz: line.sz,
                            left_twip,
                            top_twip: y,
                            body_w_twip: content_w,
                            fonts: line.fonts.clone(),
                            color: line.color,
                            bold: line.bold,
                            italic: line.italic,
                            super_script: false,
                            char_spacing_twip: 0,
                            w_scale_pct: line.w_scale_pct,
                            underline: UnderlineKind::None,
                            strike: StrikeKind::None,
                            outline: false,
                            justify,
                            justify_gap_twip,
                            justify_rem,
                            auto_space: line.auto_space,
                        });
                        y = y.saturating_add(adv);
                    }
                    y = y.saturating_add(line.after_twip.max(0));
                }
                CellPara::Image(img) => {
                    let _ = inner_cell_width(col_w, table, img.indent_twip)?;
                    let h = emu_twip(img.cy_emu)?;
                    y = y.saturating_add(img.before_twip.max(0));
                    if y.saturating_add(h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(table.margin_left.max(0))
                            .saturating_add(img.indent_twip.max(0));
                        page.images.push(ImageBlit {
                            left_twip,
                            top_twip: y,
                            width_px: img.width_px,
                            height_px: img.height_px,
                            rgba: img.rgba.clone(),
                            front: false,
                            watermark: false,
                        });
                    }
                    y = y.saturating_add(h).saturating_add(img.after_twip.max(0));
                }
                CellPara::InCellFloat { flow, img } => {
                    let _ = inner_cell_width(col_w, table, img.indent_twip)?;
                    let h = emu_twip(img.cy_emu)?;
                    let line = cell_line_box_spaced(DEFAULT_SZ, flow.line)?;
                    y = y.saturating_add(flow.before.max(0));
                    if y.saturating_add(h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(table.margin_left.max(0))
                            .saturating_add(img.indent_twip.max(0));
                        page.images.push(ImageBlit {
                            left_twip,
                            top_twip: y,
                            width_px: img.width_px,
                            height_px: img.height_px,
                            rgba: img.rgba.clone(),
                            front: false,
                            watermark: false,
                        });
                    }
                    y = y
                        .saturating_add(line)
                        .saturating_add(h)
                        .saturating_add(flow.after.max(0));
                }
                CellPara::Mixed(mixed) => {
                    let content_w = inner_cell_width(col_w, table, mixed.indent_twip)?;
                    let left_base = cell_left
                        .saturating_add(table.margin_left.max(0))
                        .saturating_add(mixed.indent_twip.max(0));
                    let lines = wrap_mixed_lines(mixed, left_base, content_w, dpi)?;
                    y = y.saturating_add(mixed.before_twip.max(0));
                    for line in lines {
                        let h = mixed_line_cell_height(&line, mixed.line)?;
                        if y.saturating_add(h) > cell_bottom {
                            break;
                        }
                        let placed = MixedLine {
                            height_twip: h,
                            segs: line.segs,
                            shd_fill: line.shd_fill,
                            shd_left_twip: line.shd_left_twip,
                            shd_width_twip: line.shd_width_twip,
                            auto_space: line.auto_space,
                        };
                        place_mixed_line(page, &placed, y, dpi)?;
                        y = y.saturating_add(h);
                    }
                    y = y.saturating_add(mixed.after_twip.max(0));
                }
                CellPara::Table(inner) => {
                    let content_w = inner_cell_width(col_w, table, inner.indent_twip)?;
                    let inner_w: i64 = inner.col_widths.iter().copied().sum();
                    if inner_w <= 0 || inner_w > content_w {
                        return Err(unsupported());
                    }
                    let row_h = table_row_heights(inner, dpi)?;
                    let table_h: i64 = row_h.iter().copied().sum();
                    if table_h <= 0 {
                        return Err(unsupported());
                    }
                    if y.saturating_add(table_h) <= cell_bottom && y >= 0 {
                        let left_twip = cell_left
                            .saturating_add(table.margin_left.max(0))
                            .saturating_add(inner.indent_twip.max(0));
                        page.tables.push(TableBlit {
                            left_twip,
                            top_twip: y,
                            col_widths: inner.col_widths.clone(),
                            row_heights: row_h.clone(),
                            fills: inner.fills.clone(),
                            borders: inner.borders,
                            merges: inner.merges.clone(),
                            cell_borders: inner.cell_borders.clone(),
                        });
                        place_table_cells(inner, left_twip, y, &row_h, dpi, page)?;
                    }
                    y = y.saturating_add(table_h);
                }
            }
        }
        let _ = n_cols;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
struct TableLook {
    first_row: bool,
    last_row: bool,
    first_column: bool,
    last_column: bool,
    no_h_band: bool,
    no_v_band: bool,
}

impl TableLook {
    /// Word 缺省 tblLook 常为 04A0：firstRow + firstColumn + noVBand。
    fn word_default() -> Self {
        Self {
            first_row: true,
            last_row: false,
            first_column: true,
            last_column: false,
            no_h_band: false,
            no_v_band: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum FillSpec {
    #[default]
    Unset,
    Auto,
    Solid([u8; 3]),
}

#[derive(Clone, Debug, Default)]
struct CellStyleBits {
    fill: FillSpec,
    bold: Option<bool>,
    italic: Option<bool>,
    color: Option<[u8; 3]>,
    sz: Option<u32>,
    fonts: Option<RunFonts>,
    jc: Option<AlignPara>,
}

#[derive(Clone, Debug)]
struct TableStyleDef {
    whole: CellStyleBits,
    first_row: CellStyleBits,
    last_row: CellStyleBits,
    first_col: CellStyleBits,
    last_col: CellStyleBits,
    band1_h: CellStyleBits,
    band2_h: CellStyleBits,
    band1_v: CellStyleBits,
    band2_v: CellStyleBits,
    nw: CellStyleBits,
    ne: CellStyleBits,
    sw: CellStyleBits,
    se: CellStyleBits,
    borders: Option<BorderSet>,
    row_band_size: u32,
    col_band_size: u32,
}

impl Default for TableStyleDef {
    fn default() -> Self {
        Self {
            whole: CellStyleBits::default(),
            first_row: CellStyleBits::default(),
            last_row: CellStyleBits::default(),
            first_col: CellStyleBits::default(),
            last_col: CellStyleBits::default(),
            band1_h: CellStyleBits::default(),
            band2_h: CellStyleBits::default(),
            band1_v: CellStyleBits::default(),
            band2_v: CellStyleBits::default(),
            nw: CellStyleBits::default(),
            ne: CellStyleBits::default(),
            sw: CellStyleBits::default(),
            se: CellStyleBits::default(),
            borders: None,
            row_band_size: 1,
            col_band_size: 1,
        }
    }
}

fn overlay_bits(dst: &mut CellStyleBits, src: &CellStyleBits) {
    match src.fill {
        FillSpec::Unset => {}
        other => dst.fill = other,
    }
    if src.bold.is_some() {
        dst.bold = src.bold;
    }
    if src.color.is_some() {
        dst.color = src.color;
    }
    if src.sz.is_some() {
        dst.sz = src.sz;
    }
    if src.fonts.is_some() {
        dst.fonts = src.fonts.clone();
    }
    if src.jc.is_some() {
        dst.jc = src.jc;
    }
}

fn resolve_cell_style(
    def: &TableStyleDef,
    look: TableLook,
    r: usize,
    c: usize,
    n_rows: usize,
    n_cols: usize,
) -> CellStyleBits {
    let mut bits = def.whole.clone();
    let row_band = def.row_band_size.max(1) as usize;
    let col_band = def.col_band_size.max(1) as usize;
    if !look.no_h_band && n_rows > 0 {
        let start = if look.first_row { 1 } else { 0 };
        let end = if look.last_row && n_rows > start {
            n_rows - 1
        } else {
            n_rows
        };
        if r >= start && r < end && end > start {
            let band = (r - start) / row_band;
            if band.is_multiple_of(2) {
                overlay_bits(&mut bits, &def.band1_h);
            } else {
                overlay_bits(&mut bits, &def.band2_h);
            }
        }
    }
    if !look.no_v_band && n_cols > 0 {
        let start = if look.first_column { 1 } else { 0 };
        let end = if look.last_column && n_cols > start {
            n_cols - 1
        } else {
            n_cols
        };
        if c >= start && c < end && end > start {
            let band = (c - start) / col_band;
            if band.is_multiple_of(2) {
                overlay_bits(&mut bits, &def.band1_v);
            } else {
                overlay_bits(&mut bits, &def.band2_v);
            }
        }
    }
    // Official Word: firstCol/lastCol first, then firstRow/lastRow wins the corner
    // when no explicit nw/ne/sw/se tblStylePr is present.
    if look.first_column && c == 0 {
        overlay_bits(&mut bits, &def.first_col);
    }
    if look.last_column && n_cols > 0 && c + 1 == n_cols {
        overlay_bits(&mut bits, &def.last_col);
    }
    if look.first_row && r == 0 {
        overlay_bits(&mut bits, &def.first_row);
    }
    if look.last_row && n_rows > 0 && r + 1 == n_rows {
        overlay_bits(&mut bits, &def.last_row);
    }
    if look.first_row && look.first_column && r == 0 && c == 0 {
        overlay_bits(&mut bits, &def.nw);
    }
    if look.first_row && look.last_column && r == 0 && n_cols > 0 && c + 1 == n_cols {
        overlay_bits(&mut bits, &def.ne);
    }
    if look.last_row && look.first_column && n_rows > 0 && r + 1 == n_rows && c == 0 {
        overlay_bits(&mut bits, &def.sw);
    }
    if look.last_row
        && look.last_column
        && n_rows > 0
        && n_cols > 0
        && r + 1 == n_rows
        && c + 1 == n_cols
    {
        overlay_bits(&mut bits, &def.se);
    }
    bits
}

fn parse_tbl_look(el: &Element) -> Result<TableLook, Error> {
    let from_val = |raw: &str| -> Result<TableLook, Error> {
        let bits = u32::from_str_radix(raw, 16).map_err(|_| unsupported())?;
        Ok(TableLook {
            first_row: bits & 0x0020 != 0,
            last_row: bits & 0x0040 != 0,
            first_column: bits & 0x0080 != 0,
            last_column: bits & 0x0100 != 0,
            no_h_band: bits & 0x0200 != 0,
            no_v_band: bits & 0x0400 != 0,
        })
    };
    let has_flag = el.attrs.iter().any(|(name, _)| {
        matches!(
            local_of(name),
            "firstRow" | "lastRow" | "firstColumn" | "lastColumn" | "noHBand" | "noVBand"
        )
    });
    if has_flag {
        let on = |key: &str, default: bool| -> Result<bool, Error> {
            match el.attr_local(key) {
                None => Ok(default),
                Some(v) => match v {
                    "1" | "true" | "on" => Ok(true),
                    "0" | "false" | "off" => Ok(false),
                    _ => Err(unsupported()),
                },
            }
        };
        Ok(TableLook {
            first_row: on("firstRow", true)?,
            last_row: on("lastRow", false)?,
            first_column: on("firstColumn", true)?,
            last_column: on("lastColumn", false)?,
            no_h_band: on("noHBand", false)?,
            no_v_band: on("noVBand", true)?,
        })
    } else if let Some(val) = el.attr_local("val") {
        from_val(val)
    } else {
        Ok(TableLook::word_default())
    }
}

fn attr_has_theme(el: &Element) -> bool {
    el.attrs
        .iter()
        .any(|(name, _)| local_of(name).starts_with("theme"))
}

/// Official typo: when the package has a theme, `themeColor` wins over `val`
/// (Office default hlink 0000FF / folHlink 800080, typo-identical to the
/// same color written without themeColor). themeTint/themeShade use the same
/// HSL exact-fraction formula as themeFillTint/themeFillShade. When both tint
/// and shade are present, tint wins (either attribute order). A themeless
/// package is not given a host default theme. tint/shade without themeColor
/// stay NI.
fn parse_run_color(el: &Element, theme: Option<(&Package, &str)>) -> Result<[u8; 3], Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in el.attrs.iter() {
        if !matches!(
            local_of(name),
            "val" | "color" | "themeColor" | "themeTint" | "themeShade"
        ) {
            return Err(unsupported());
        }
    }
    let tint = el.attr_local("themeTint");
    let shade = el.attr_local("themeShade");
    if let Some(name) = el.attr_local("themeColor") {
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        let slot = theme_fill_slot(name).ok_or_else(unsupported)?;
        let mut rgb =
            crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?;
        if let Some(raw) = tint {
            rgb = theme_fill_tint(rgb, parse_uchar_hex(raw)?);
        } else if let Some(raw) = shade {
            rgb = theme_fill_shade(rgb, parse_uchar_hex(raw)?);
        }
        return Ok(rgb);
    }
    if tint.is_some() || shade.is_some() {
        return Err(unsupported());
    }
    let val = el.attr_local("val").unwrap_or("auto");
    if val.eq_ignore_ascii_case("auto") {
        Ok([0, 0, 0])
    } else {
        parse_rgb_hex(val)
    }
}

fn theme_fill_slot(name: &str) -> Option<&'static str> {
    Some(match name {
        "dk1" | "dark1" | "text1" => "dk1",
        "lt1" | "light1" | "background1" => "lt1",
        "dk2" | "dark2" | "text2" => "dk2",
        "lt2" | "light2" | "background2" => "lt2",
        "accent1" => "accent1",
        "accent2" => "accent2",
        "accent3" => "accent3",
        "accent4" => "accent4",
        "accent5" => "accent5",
        "accent6" => "accent6",
        "hlink" | "hyperlink" => "hlink",
        "folHlink" | "followedHyperlink" => "folHlink",
        _ => return None,
    })
}

fn parse_uchar_hex(raw: &str) -> Result<u8, Error> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 2 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(unsupported());
    }
    u8::from_str_radix(s, 16).map_err(|_| unsupported())
}

/// Exact rational a/b in lowest terms, denominator > 0.
#[derive(Clone, Copy)]
struct Frac {
    n: i128,
    d: i128,
}

fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

impl Frac {
    fn new(n: i128, d: i128) -> Self {
        assert!(d != 0);
        let (mut n, mut d) = (n, d);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd_i128(n, d);
        Self { n: n / g, d: d / g }
    }

    fn from_u8_over_255(v: u8) -> Self {
        Self::new(i128::from(v), 255)
    }

    fn zero() -> Self {
        Self { n: 0, d: 1 }
    }

    fn one() -> Self {
        Self { n: 1, d: 1 }
    }

    fn add(self, o: Self) -> Self {
        Self::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }

    fn sub(self, o: Self) -> Self {
        Self::new(self.n * o.d - o.n * self.d, self.d * o.d)
    }

    fn mul(self, o: Self) -> Self {
        Self::new(self.n * o.n, self.d * o.d)
    }

    fn rem_one(self) -> Self {
        Self::new(self.n.rem_euclid(self.d), self.d)
    }

    fn cmp(self, o: Self) -> std::cmp::Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }

    fn le(self, o: Self) -> bool {
        self.cmp(o) != std::cmp::Ordering::Greater
    }

    fn lt(self, o: Self) -> bool {
        self.cmp(o) == std::cmp::Ordering::Less
    }

    fn max(self, o: Self) -> Self {
        if self.lt(o) {
            o
        } else {
            self
        }
    }

    fn min(self, o: Self) -> Self {
        if self.lt(o) {
            self
        } else {
            o
        }
    }

    fn clamp01(self) -> Self {
        self.max(Self::zero()).min(Self::one())
    }

    /// Word-measured typo: truncate (floor for non-negative) of channel*255.
    fn trunc_times_255(self) -> u8 {
        let n = self.n * 255;
        let q = if n >= 0 {
            n / self.d
        } else {
            -((n.abs() + self.d - 1) / self.d)
        };
        q.clamp(0, 255) as u8
    }
}

/// Official typo (ECMA-376 17.18.40, exact rationals, channel truncate):
/// HSL L' = L * (shade/255). shade=FF is identity; 00 is black.
fn theme_fill_shade(rgb: [u8; 3], shade: u8) -> [u8; 3] {
    let (h, lum, sat) = rgb_to_hsl_exact(rgb);
    hsl_to_rgb_trunc(h, lum.mul(Frac::from_u8_over_255(shade)), sat)
}

/// Official typo: HSL L' = L * t + (1-t), t = tint/255. tint=FF is identity; 00 is white.
fn theme_fill_tint(rgb: [u8; 3], tint: u8) -> [u8; 3] {
    let (h, lum, sat) = rgb_to_hsl_exact(rgb);
    let t = Frac::from_u8_over_255(tint);
    hsl_to_rgb_trunc(h, lum.mul(t).add(Frac::one().sub(t)), sat)
}

fn rgb_to_hsl_exact(rgb: [u8; 3]) -> (Frac, Frac, Frac) {
    let rf = Frac::from_u8_over_255(rgb[0]);
    let gf = Frac::from_u8_over_255(rgb[1]);
    let bf = Frac::from_u8_over_255(rgb[2]);
    let hi = rf.max(gf).max(bf);
    let lo = rf.min(gf).min(bf);
    let lum = hi.add(lo).mul(Frac::new(1, 2));
    if hi.cmp(lo) == std::cmp::Ordering::Equal {
        return (Frac::zero(), lum, Frac::zero());
    }
    let span = hi.sub(lo);
    let sat = if lum.le(Frac::new(1, 2)) {
        let den = hi.add(lo);
        Frac::new(span.n * den.d, span.d * den.n)
    } else {
        let den = Frac::new(2, 1).sub(hi).sub(lo);
        Frac::new(span.n * den.d, span.d * den.n)
    };
    let hue = if hi.cmp(rf) == std::cmp::Ordering::Equal {
        Frac::new((gf.n * bf.d - bf.n * gf.d) * span.d, gf.d * bf.d * span.n)
    } else if hi.cmp(gf) == std::cmp::Ordering::Equal {
        Frac::new(2, 1).add(Frac::new(
            (bf.n * rf.d - rf.n * bf.d) * span.d,
            bf.d * rf.d * span.n,
        ))
    } else {
        Frac::new(4, 1).add(Frac::new(
            (rf.n * gf.d - gf.n * rf.d) * span.d,
            rf.d * gf.d * span.n,
        ))
    };
    (hue.mul(Frac::new(1, 6)).rem_one(), lum, sat)
}

fn hue_to_channel(m1: Frac, m2: Frac, hue: Frac) -> Frac {
    let hue = hue.rem_one();
    let sixth = Frac::new(1, 6);
    let half = Frac::new(1, 2);
    let two_thirds = Frac::new(2, 3);
    if hue.lt(sixth) {
        m1.add(m2.sub(m1).mul(Frac::new(6, 1)).mul(hue))
    } else if hue.lt(half) {
        m2
    } else if hue.lt(two_thirds) {
        m1.add(m2.sub(m1).mul(two_thirds.sub(hue)).mul(Frac::new(6, 1)))
    } else {
        m1
    }
}

fn hsl_to_rgb_trunc(h: Frac, lum: Frac, s: Frac) -> [u8; 3] {
    let lum = lum.clamp01();
    let channels = if s.cmp(Frac::zero()) == std::cmp::Ordering::Equal {
        [lum, lum, lum]
    } else {
        let half = Frac::new(1, 2);
        let m2 = if lum.le(half) {
            lum.mul(Frac::one().add(s))
        } else {
            lum.add(s).sub(lum.mul(s))
        };
        let m1 = lum.mul(Frac::new(2, 1)).sub(m2);
        [
            hue_to_channel(m1, m2, h.add(Frac::new(1, 3))),
            hue_to_channel(m1, m2, h),
            hue_to_channel(m1, m2, h.sub(Frac::new(1, 3))),
        ]
    };
    [
        channels[0].trunc_times_255(),
        channels[1].trunc_times_255(),
        channels[2].trunc_times_255(),
    ]
}

fn parse_theme_fill(
    pkg: &Package,
    doc_part: &str,
    shd: &Element,
) -> Result<Option<[u8; 3]>, Error> {
    let Some(name) = shd.attr_local("themeFill") else {
        return Ok(None);
    };
    let tint = shd.attr_local("themeFillTint");
    let shade = shd.attr_local("themeFillShade");
    let slot = theme_fill_slot(name).ok_or_else(unsupported)?;
    let rgb = crate::theme::ops::scheme_slot_rgb(pkg, doc_part, slot).ok_or_else(unsupported)?;
    // Official typo: when both tint and shade are present, tint wins
    // (either attribute order) on cells, paragraph shd, and run colors.
    if let Some(raw) = tint {
        return Ok(Some(theme_fill_tint(rgb, parse_uchar_hex(raw)?)));
    }
    if let Some(raw) = shade {
        return Ok(Some(theme_fill_shade(rgb, parse_uchar_hex(raw)?)));
    }
    Ok(Some(rgb))
}

fn parse_style_fill(pkg: &Package, doc_part: &str, shd: &Element) -> Result<FillSpec, Error> {
    if let Some(rgb) = parse_theme_fill(pkg, doc_part, shd)? {
        return Ok(FillSpec::Solid(rgb));
    }
    if attr_has_theme(shd) {
        return Err(unsupported());
    }
    let val = shd.attr_local("val").unwrap_or("clear");
    let fill = shd.attr_local("fill").unwrap_or("auto");
    match val {
        "nil" | "none" => Ok(FillSpec::Auto),
        "clear" | "solid" => {
            if fill.eq_ignore_ascii_case("auto") {
                Ok(FillSpec::Auto)
            } else {
                Ok(FillSpec::Solid(parse_rgb_hex(fill)?))
            }
        }
        _ => Err(unsupported()),
    }
}

fn parse_border_edge(el: &Element) -> Result<BorderEdge, Error> {
    if attr_has_theme(el) {
        return Err(unsupported());
    }
    let val = el.attr_local("val").unwrap_or("nil");
    match val {
        "nil" | "none" => Ok(BorderEdge::off()),
        "single" => {
            let color = el.attr_local("color").unwrap_or("auto");
            let rgb = if color.eq_ignore_ascii_case("auto") || color.eq_ignore_ascii_case("000000")
            {
                [0, 0, 0]
            } else {
                parse_rgb_hex(color)?
            };
            let sz = el.attr_local("sz").unwrap_or("4");
            let sz_eighths: i64 = sz.parse().map_err(|_| unsupported())?;
            // Official 96 dpi single borders at sz=4 (1/2 pt) and sz=6 (3/4 pt)
            // are both ~1 px. Thickness beyond the 1 px line is table-line AA
            // and is not invented.
            if sz_eighths <= 0 {
                return Err(unsupported());
            }
            Ok(BorderEdge {
                on: true,
                color: rgb,
            })
        }
        _ => Err(unsupported()),
    }
}

fn parse_border_set(el: &Element) -> Result<BorderSet, Error> {
    let mut set = BorderSet::all_off();
    for b in el.element_children() {
        let edge = parse_border_edge(b)?;
        match b.local_name() {
            "top" => set.top = edge,
            "left" | "start" => set.left = edge,
            "bottom" => set.bottom = edge,
            "right" | "end" => set.right = edge,
            "insideH" => set.inside_h = edge,
            "insideV" => set.inside_v = edge,
            "tl2br" | "tr2bl" => {
                if edge.on {
                    return Err(unsupported());
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(set)
}

fn parse_style_rpr(rpr: &Element, bits: &mut CellStyleBits) -> Result<(), Error> {
    let mut sz = bits.sz.unwrap_or(DEFAULT_SZ);
    let mut fonts = bits.fonts.clone().unwrap_or_default();
    let mut color = bits.color.unwrap_or([0, 0, 0]);
    let mut color_set = bits.color.is_some();
    let mut bold = bits.bold.unwrap_or(false);
    let mut bold_set = bits.bold.is_some();
    let mut italic = bits.italic.unwrap_or(false);
    let mut italic_set = bits.italic.is_some();
    let mut sz_set = bits.sz.is_some();
    let mut fonts_set = bits.fonts.is_some();
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    parse_plain_rpr(
        rpr,
        &mut sz,
        &mut fonts,
        &mut color,
        &mut color_set,
        &mut bold,
        &mut bold_set,
        &mut italic,
        &mut italic_set,
        &mut sz_set,
        &mut fonts_set,
        &mut caps,
        &mut spacing_twip,
        &mut vert_align,
        &mut vanish,
        &mut small_caps,
        &mut w_scale_pct,
        &mut highlight,
        &mut underline,
        &mut strike,
        &mut em,
        &mut outline,
        None,
    )?;
    if caps
        || spacing_twip != 0
        || vert_align != VertAlign::Baseline
        || vanish
        || small_caps
        || w_scale_pct != 100
        || highlight.is_some()
        || underline != UnderlineKind::None
        || strike != StrikeKind::None
        || em != EmKind::None
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if bold_set {
        bits.bold = Some(bold);
    }
    if italic_set {
        bits.italic = Some(italic);
    }
    if color_set {
        bits.color = Some(color);
    }
    // 样式里出现 sz / rFonts 即覆盖。
    let mut saw_sz = false;
    let mut saw_fonts = false;
    for child in rpr.element_children() {
        match child.local_name() {
            "sz" | "szCs" => saw_sz = true,
            "rFonts" => saw_fonts = true,
            _ => {}
        }
    }
    if saw_sz {
        bits.sz = Some(sz);
    }
    if saw_fonts {
        bits.fonts = Some(fonts);
    }
    Ok(())
}

fn parse_style_ppr_jc(ppr: &Element, bits: &mut CellStyleBits) -> Result<(), Error> {
    if let Some(jc) = ppr.child_by_local("jc") {
        bits.jc = Some(parse_jc_val(jc.attr_local("val").unwrap_or("left"))?);
    }
    Ok(())
}

fn parse_jc_val(val: &str) -> Result<AlignPara, Error> {
    match val {
        "left" | "start" => Ok(AlignPara::Left),
        "center" => Ok(AlignPara::Center),
        "right" | "end" => Ok(AlignPara::Right),
        "both" => Ok(AlignPara::Both),
        "distribute" => Ok(AlignPara::Distribute),
        _ => Err(unsupported()),
    }
}

fn apply_style_pr(
    pkg: &Package,
    doc_part: &str,
    el: &Element,
    bits: &mut CellStyleBits,
    mut borders: Option<&mut Option<BorderSet>>,
    apply_fill: bool,
) -> Result<(), Error> {
    match el.local_name() {
        "tblPr" => {
            for p in el.element_children() {
                match p.local_name() {
                    "tblBorders" => {
                        if let Some(slot) = borders.as_mut() {
                            **slot = Some(parse_border_set(p)?);
                        }
                    }
                    "shd" => {
                        let fill = parse_style_fill(pkg, doc_part, p)?;
                        if apply_fill {
                            bits.fill = fill;
                        }
                    }
                    "tblStyleRowBandSize"
                    | "tblStyleColBandSize"
                    | "tblW"
                    | "tblInd"
                    | "tblLayout"
                    | "tblCellMar"
                    | "jc"
                    | "tblLook"
                    | "tblOverlap" => {}
                    _ => {}
                }
            }
        }
        "tcPr" => {
            for p in el.element_children() {
                match p.local_name() {
                    "shd" => {
                        let fill = parse_style_fill(pkg, doc_part, p)?;
                        if apply_fill {
                            bits.fill = fill;
                        }
                    }
                    "tcBorders" => {
                        // 条件单元格边框本切片不画，避免假称完整；有 theme 时仍 NI。
                        if p.element_children().any(attr_has_theme) {
                            return Err(unsupported());
                        }
                    }
                    "tcW" | "tcMar" | "vAlign" | "cnfStyle" | "gridSpan" | "vMerge" | "noWrap"
                    | "textDirection" | "tcFitText" | "hideMark" => {}
                    _ => {}
                }
            }
        }
        "pPr" => parse_style_ppr_jc(el, bits)?,
        "rPr" => parse_style_rpr(el, bits)?,
        "trPr" => {}
        _ => {}
    }
    Ok(())
}

fn apply_table_style_el(
    pkg: &Package,
    doc_part: &str,
    def: &mut TableStyleDef,
    style: &Element,
) -> Result<(), Error> {
    for child in style.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "rsid" | "aliases" => {}
            "tblPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "tblStyleRowBandSize" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n == 0 {
                                return Err(unsupported());
                            }
                            def.row_band_size = n;
                        }
                        "tblStyleColBandSize" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n == 0 {
                                return Err(unsupported());
                            }
                            def.col_band_size = n;
                        }
                        "tblBorders" => def.borders = Some(parse_border_set(p)?),
                        "shd" => def.whole.fill = parse_style_fill(pkg, doc_part, p)?,
                        _ => {}
                    }
                }
            }
            "trPr" => {}
            "tcPr" => apply_style_pr(
                pkg,
                doc_part,
                child,
                &mut def.whole,
                Some(&mut def.borders),
                true,
            )?,
            "pPr" => apply_style_pr(pkg, doc_part, child, &mut def.whole, None, true)?,
            "rPr" => apply_style_pr(pkg, doc_part, child, &mut def.whole, None, true)?,
            "tblStylePr" => {
                let ty = child.attr_local("type").ok_or_else(unsupported)?;
                let is_whole = ty == "wholeTable";
                let bits = match ty {
                    "wholeTable" => &mut def.whole,
                    "firstRow" => &mut def.first_row,
                    "lastRow" => &mut def.last_row,
                    "firstCol" | "firstColumn" => &mut def.first_col,
                    "lastCol" | "lastColumn" => &mut def.last_col,
                    "band1Horz" => &mut def.band1_h,
                    "band2Horz" => &mut def.band2_h,
                    "band1Vert" => &mut def.band1_v,
                    "band2Vert" => &mut def.band2_v,
                    "nwCell" => &mut def.nw,
                    "neCell" => &mut def.ne,
                    "swCell" => &mut def.sw,
                    "seCell" => &mut def.se,
                    _ => return Err(unsupported()),
                };
                for p in child.element_children() {
                    if is_whole {
                        // Official typo: tblStylePr type=wholeTable does not paint
                        // cell fill; style-root tcPr and firstRow/etc. do.
                        // Still parse shd so unmeasured attrs stay NI.
                        apply_style_pr(pkg, doc_part, p, bits, Some(&mut def.borders), false)?;
                    } else {
                        apply_style_pr(pkg, doc_part, p, bits, None, true)?;
                    }
                }
            }
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn load_table_style(pkg: &Package, doc_part: &str, style_id: &str) -> Result<TableStyleDef, Error> {
    let part = styles::styles_part(pkg, doc_part)?.ok_or_else(unsupported)?;
    let doc = xml::parse(pkg.get(&part)?)?;
    let mut chain: Vec<&Element> = Vec::new();
    let mut cur = style_id.to_string();
    for _ in 0..16 {
        let el = styles::find_style(&doc.root, &cur).ok_or_else(unsupported)?;
        if el.attr_local("type") != Some("table") {
            return Err(unsupported());
        }
        if chain
            .iter()
            .any(|s| s.attr_local("styleId") == Some(cur.as_str()))
        {
            return Err(unsupported());
        }
        chain.push(el);
        match el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
        {
            Some(base) if !base.is_empty() => cur = base.to_string(),
            _ => break,
        }
    }
    chain.reverse();
    let mut def = TableStyleDef::default();
    for el in chain {
        apply_table_style_el(pkg, doc_part, &mut def, el)?;
    }
    Ok(def)
}

fn apply_style_to_cell(cell: &mut PendingCellBuild, bits: &CellStyleBits) {
    if cell.fill.is_none() {
        match bits.fill {
            FillSpec::Solid(rgb) => cell.fill = Some(rgb),
            FillSpec::Auto | FillSpec::Unset => {}
        }
    }
    for para in &mut cell.paras {
        match para {
            CellPara::Text(text) => {
                if !text.bold_set {
                    if let Some(bold) = bits.bold {
                        text.bold = bold;
                    }
                }
                if !text.italic_set {
                    if let Some(italic) = bits.italic {
                        text.italic = italic;
                    }
                }
                if !text.color_set {
                    if let Some(color) = bits.color {
                        text.color = color;
                    }
                }
                if !text.sz_set {
                    if let Some(sz) = bits.sz {
                        text.sz = sz;
                    }
                }
                if !text.fonts_set {
                    if let Some(fonts) = bits.fonts.clone() {
                        text.fonts = fonts;
                    }
                }
                if text.jc.is_none() {
                    text.jc = bits.jc;
                }
            }
            CellPara::Mixed(mixed) => {
                for part in &mut mixed.parts {
                    if let InlinePart::Text {
                        bold,
                        bold_set,
                        italic,
                        italic_set,
                        color,
                        color_set,
                        sz,
                        sz_set,
                        fonts,
                        fonts_set,
                        ..
                    }
                    | InlinePart::Field {
                        bold,
                        bold_set,
                        italic,
                        italic_set,
                        color,
                        color_set,
                        sz,
                        sz_set,
                        fonts,
                        fonts_set,
                        ..
                    } = part
                    {
                        if !*bold_set {
                            if let Some(v) = bits.bold {
                                *bold = v;
                            }
                        }
                        if !*italic_set {
                            if let Some(v) = bits.italic {
                                *italic = v;
                            }
                        }
                        if !*color_set {
                            if let Some(v) = bits.color {
                                *color = v;
                            }
                        }
                        if !*sz_set {
                            if let Some(v) = bits.sz {
                                *sz = v;
                            }
                        }
                        if !*fonts_set {
                            if let Some(v) = bits.fonts.clone() {
                                *fonts = v;
                            }
                        }
                    }
                }
            }
            CellPara::Empty(_)
            | CellPara::Image(_)
            | CellPara::InCellFloat { .. }
            | CellPara::Table(_) => {}
        }
    }
}

/// 把每行的单元格映射到网格列，校验 gridSpan 之和，并解析 vMerge 延续到 restart。
fn normalize_merges(rows: &[PendingRowBuild], n_cols: usize) -> Result<Vec<MergeRect>, Error> {
    if rows.is_empty() || n_cols == 0 {
        return Err(unsupported());
    }
    let n_rows = rows.len();
    let mut owner: Vec<Vec<Option<(usize, usize)>>> = vec![vec![None; n_cols]; n_rows];
    let mut starts: Vec<(usize, usize, usize)> = Vec::new(); // r0, c0, c1
    for (ri, row) in rows.iter().enumerate() {
        let mut ci = 0usize;
        for cell in &row.cells {
            let span = cell.grid_span as usize;
            if span == 0 || ci + span > n_cols {
                return Err(unsupported());
            }
            let c0 = ci;
            let c1 = ci + span;
            match cell.v_merge {
                Some(VMerge::Continue) => {
                    if cell_has_visible_text(&cell.paras) {
                        return Err(unsupported());
                    }
                    if ri == 0 {
                        return Err(unsupported());
                    }
                    let (or, oc) = owner[ri - 1][c0].ok_or_else(unsupported)?;
                    let origin = origin_cell_at(rows, or, oc)?;
                    if origin.grid_span as usize != span {
                        return Err(unsupported());
                    }
                    if origin.v_merge == Some(VMerge::Continue) {
                        return Err(unsupported());
                    }
                    for c in c0..c1 {
                        if owner[ri][c].is_some() {
                            return Err(unsupported());
                        }
                        // 延续必须与上一行同一 origin 且列对齐。
                        if owner[ri - 1][c] != Some((or, oc)) {
                            return Err(unsupported());
                        }
                        owner[ri][c] = Some((or, oc));
                    }
                }
                Some(VMerge::Restart) | None => {
                    for c in c0..c1 {
                        if owner[ri][c].is_some() {
                            return Err(unsupported());
                        }
                        owner[ri][c] = Some((ri, c0));
                    }
                    starts.push((ri, c0, c1));
                }
            }
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
    }
    if owner.iter().any(|row| row.iter().any(|c| c.is_none())) {
        return Err(unsupported());
    }
    let mut merges = Vec::new();
    for (r0, c0, c1) in starts {
        let mut r1 = r0 + 1;
        for r in r0 + 1..n_rows {
            if (c0..c1).all(|c| owner[r][c] == Some((r0, c0))) {
                r1 = r + 1;
            } else {
                break;
            }
        }
        merges.push(MergeRect { r0, c0, r1, c1 });
    }
    Ok(merges)
}

fn origin_cell_at(
    rows: &[PendingRowBuild],
    r: usize,
    c: usize,
) -> Result<&PendingCellBuild, Error> {
    let row = rows.get(r).ok_or_else(unsupported)?;
    let mut ci = 0usize;
    for cell in &row.cells {
        let next = ci + cell.grid_span as usize;
        if ci == c {
            return Ok(cell);
        }
        ci = next;
    }
    Err(unsupported())
}

fn origin_cell_at_mut(
    rows: &mut [PendingRowBuild],
    r: usize,
    c: usize,
) -> Result<&mut PendingCellBuild, Error> {
    let row = rows.get_mut(r).ok_or_else(unsupported)?;
    let mut ci = 0usize;
    for cell in &mut row.cells {
        let next = ci + cell.grid_span as usize;
        if ci == c {
            return Ok(cell);
        }
        ci = next;
    }
    Err(unsupported())
}

fn cell_has_visible_text(paras: &[CellPara]) -> bool {
    paras.iter().any(|p| match p {
        CellPara::Text(t) => !t.text.is_empty(),
        CellPara::Empty(_) => false,
        CellPara::Image(_)
        | CellPara::InCellFloat { .. }
        | CellPara::Mixed(_)
        | CellPara::Table(_) => true,
    })
}

fn merge_covers_h(merges: &[MergeRect], y_index: usize, col: usize) -> bool {
    merges
        .iter()
        .any(|m| m.r0 < y_index && y_index < m.r1 && m.c0 <= col && col < m.c1)
}

fn merge_covers_v(merges: &[MergeRect], x_index: usize, row: usize) -> bool {
    merges
        .iter()
        .any(|m| m.c0 < x_index && x_index < m.c1 && m.r0 <= row && row < m.r1)
}

fn col_span_width(col_widths: &[i64], c0: usize, c1: usize) -> Result<i64, Error> {
    if c1 <= c0 || c1 > col_widths.len() {
        return Err(unsupported());
    }
    Ok(col_widths[c0..c1]
        .iter()
        .copied()
        .fold(0i64, i64::saturating_add))
}

fn row_span_height(row_heights: &[i64], r0: usize, r1: usize) -> Result<i64, Error> {
    if r1 <= r0 || r1 > row_heights.len() {
        return Err(unsupported());
    }
    Ok(row_heights[r0..r1]
        .iter()
        .copied()
        .fold(0i64, i64::saturating_add))
}

const MAX_TABLE_NEST: u32 = 10;

fn parse_cell_borders(el: &Element) -> Result<CellBorderSides, Error> {
    let mut sides = CellBorderSides::default();
    for c in el.element_children() {
        match c.local_name() {
            "top" => sides.top = Some(parse_border_edge(c)?),
            "left" | "start" => sides.left = Some(parse_border_edge(c)?),
            "bottom" => sides.bottom = Some(parse_border_edge(c)?),
            "right" | "end" => sides.right = Some(parse_border_edge(c)?),
            "insideH" | "insideV" => {
                // 格内内框不是正交四边；官方未单独测量开边，开则仍 NI，nil/none 忽略。
                if parse_border_edge(c)?.on {
                    return Err(unsupported());
                }
            }
            "tl2br" | "tr2bl" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    Ok(sides)
}

/// 官方 Export：hMerge continue 不单独占列；若某列在每一行都是 continue，则去掉该列宽。
/// restart 后的 continue 在仍保留的列上并入锚格的 gridSpan。继续格的填色与文字丢弃。
fn apply_hmerge_layout(
    rows: &mut Vec<PendingRowBuild>,
    col_widths: &mut Vec<i64>,
) -> Result<(), Error> {
    let n_cols = col_widths.len();
    if n_cols == 0 || rows.is_empty() {
        return Err(unsupported());
    }
    let mut occupy: Vec<Vec<(usize, usize, Option<VMerge>)>> = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let mut ci = 0usize;
        let mut rec = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            if cell.grid_span == 0 {
                return Err(unsupported());
            }
            if cell.h_merge.is_some() && cell.grid_span != 1 {
                return Err(unsupported());
            }
            let c0 = ci;
            let c1 = ci + cell.grid_span as usize;
            if c1 > n_cols {
                return Err(unsupported());
            }
            rec.push((c0, c1, cell.h_merge));
            ci = c1;
        }
        if ci != n_cols {
            return Err(unsupported());
        }
        occupy.push(rec);
    }
    let mut phantom = vec![true; n_cols];
    for rec in &occupy {
        for &(c0, c1, h) in rec {
            for c in c0..c1 {
                if h != Some(VMerge::Continue) {
                    phantom[c] = false;
                }
            }
        }
    }
    for (ri, row) in rows.iter_mut().enumerate() {
        let rec = &occupy[ri];
        let mut new_cells = Vec::new();
        let mut i = 0usize;
        while i < row.cells.len() {
            let (c0, c1, h) = rec[i];
            if h == Some(VMerge::Continue) {
                if (c0..c1).any(|c| !phantom[c]) {
                    return Err(unsupported());
                }
                i += 1;
                continue;
            }
            let mut end = c1;
            let mut j = i + 1;
            while j < row.cells.len() {
                let (_, jc1, jh) = rec[j];
                if jh != Some(VMerge::Continue) {
                    break;
                }
                end = jc1;
                j += 1;
            }
            let kept = (c0..end).filter(|&c| !phantom[c]).count();
            if kept == 0 {
                return Err(unsupported());
            }
            let mut cell = row.cells[i].clone();
            cell.grid_span = kept as u32;
            cell.h_merge = None;
            new_cells.push(cell);
            i = j;
        }
        if new_cells.is_empty() {
            return Err(unsupported());
        }
        row.cells = new_cells;
    }
    let new_widths: Vec<i64> = col_widths
        .iter()
        .copied()
        .enumerate()
        .filter(|(c, _)| !phantom[*c])
        .map(|(_, w)| w)
        .collect();
    if new_widths.is_empty() {
        return Err(unsupported());
    }
    *col_widths = new_widths;
    Ok(())
}

fn merge_covering(merges: &[MergeRect], r: usize, c: usize) -> Option<MergeRect> {
    merges
        .iter()
        .copied()
        .find(|m| m.r0 <= r && r < m.r1 && m.c0 <= c && c < m.c1)
}

fn inherit_or(explicit: Option<BorderEdge>, inherited: BorderEdge) -> BorderEdge {
    explicit.unwrap_or(inherited)
}

fn or_on(a: BorderEdge, b: BorderEdge) -> BorderEdge {
    if a.on {
        a
    } else {
        b
    }
}

/// 没有邻格的那一侧不贡献（不要把表边再 OR 进空侧，否则格上 nil 打不掉外边）。
fn contrib(explicit: Option<BorderEdge>, has_cell: bool, inherited: BorderEdge) -> BorderEdge {
    if has_cell {
        inherit_or(explicit, inherited)
    } else {
        BorderEdge::off()
    }
}

fn resolved_h_edge(tbl: &TableBlit, y_index: usize, col: usize) -> BorderEdge {
    let n_rows = tbl.row_heights.len();
    let inherited = if y_index == 0 {
        tbl.borders.top
    } else if y_index == n_rows {
        tbl.borders.bottom
    } else {
        tbl.borders.inside_h
    };
    let above = if y_index > 0 {
        merge_covering(&tbl.merges, y_index - 1, col).and_then(|m| {
            if m.r1 == y_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|row| row.get(m.c0).copied().flatten())
                    .and_then(|s| s.bottom)
            } else {
                None
            }
        })
    } else {
        None
    };
    let below = if y_index < n_rows {
        merge_covering(&tbl.merges, y_index, col).and_then(|m| {
            if m.r0 == y_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|row| row.get(m.c0).copied().flatten())
                    .and_then(|s| s.top)
            } else {
                None
            }
        })
    } else {
        None
    };
    or_on(
        contrib(above, y_index > 0, inherited),
        contrib(below, y_index < n_rows, inherited),
    )
}

fn resolved_v_edge(tbl: &TableBlit, x_index: usize, row: usize) -> BorderEdge {
    let n_cols = tbl.col_widths.len();
    let inherited = if x_index == 0 {
        tbl.borders.left
    } else if x_index == n_cols {
        tbl.borders.right
    } else {
        tbl.borders.inside_v
    };
    let left = if x_index > 0 {
        merge_covering(&tbl.merges, row, x_index - 1).and_then(|m| {
            if m.c1 == x_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|r| r.get(m.c0).copied().flatten())
                    .and_then(|s| s.right)
            } else {
                None
            }
        })
    } else {
        None
    };
    let right = if x_index < n_cols {
        merge_covering(&tbl.merges, row, x_index).and_then(|m| {
            if m.c0 == x_index {
                tbl.cell_borders
                    .get(m.r0)
                    .and_then(|r| r.get(m.c0).copied().flatten())
                    .and_then(|s| s.left)
            } else {
                None
            }
        })
    } else {
        None
    };
    or_on(
        contrib(left, x_index > 0, inherited),
        contrib(right, x_index < n_cols, inherited),
    )
}

/// Official packing: tblW type=pct is fiftieths of a percent of the
/// section content width (5000 = 100%). Columns keep their relative
/// widths; the last column absorbs the remainder. jc=center shifts the
/// table by (content_width - table_width) / 2. tblInd plus center was
/// not measured.
fn table_cols_and_left(
    table: &PendingTable,
    margin_left: i64,
    body_w: i64,
) -> Result<(i64, Vec<i64>), Error> {
    let mut cols = table.col_widths.clone();
    let sum: i64 = cols.iter().copied().sum();
    if sum <= 0 {
        return Err(unsupported());
    }
    if let Some(pct) = table.width_pct {
        if pct <= 0 || body_w <= 0 {
            return Err(unsupported());
        }
        let target = body_w.saturating_mul(pct) / 5000;
        if target <= 0 {
            return Err(unsupported());
        }
        if target != sum {
            let mut acc = 0i64;
            let last = cols.len().saturating_sub(1);
            for (i, col) in cols.iter_mut().enumerate() {
                if i == last {
                    *col = target.saturating_sub(acc);
                } else {
                    *col = col.saturating_mul(target) / sum;
                    acc = acc.saturating_add(*col);
                }
            }
            if cols.iter().any(|&w| w <= 0) {
                return Err(unsupported());
            }
        }
    }
    let table_w: i64 = cols.iter().copied().sum();
    if table_w <= 0 {
        return Err(unsupported());
    }
    let indent = match table.jc {
        Some(AlignPara::Center) => {
            if table.indent_twip != 0 {
                return Err(unsupported());
            }
            let rest = body_w.saturating_sub(table_w);
            if rest < 0 {
                return Err(unsupported());
            }
            rest / 2
        }
        Some(AlignPara::Right) | Some(AlignPara::Both) | Some(AlignPara::Distribute) => {
            return Err(unsupported())
        }
        None | Some(AlignPara::Left) => table.indent_twip,
    };
    if table_w > body_w.saturating_sub(indent.max(0)) {
        return Err(unsupported());
    }
    Ok((margin_left.saturating_add(indent.max(0)), cols))
}

fn laid_out_table(
    table: &PendingTable,
    margin_left: i64,
    body_w: i64,
) -> Result<(i64, PendingTable), Error> {
    let (left, cols) = table_cols_and_left(table, margin_left, body_w)?;
    let mut laid = table.clone();
    laid.col_widths = cols;
    Ok((left, laid))
}

fn parse_plain_table(
    pkg: &Package,
    doc_part: &str,
    tbl: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingTable, Error> {
    if nest > MAX_TABLE_NEST {
        return Err(unsupported());
    }
    let mut indent = 0i64;
    // Official Export of a no-style, no-tblCellMar, no-tcMar 1-cell Hello
    // table is typo-flush with the left table/page-margin edge (typo H about
    // 96.992 at 96 dpi). Do not invent the Word COM 5.4pt (108 twip)
    // left/right pad as the implicit default. Explicit tblCellMar that
    // official applies is still honored below.
    let mut margin_top = 0i64;
    let mut margin_left = 0i64;
    let mut margin_bottom = 0i64;
    let mut margin_right = 0i64;
    let mut tbl_w_auto = true;
    let mut width_pct: Option<i64> = None;
    let mut tbl_jc: Option<AlignPara> = None;
    let mut col_widths: Vec<i64> = Vec::new();
    let mut borders = BorderSet::all_off();
    let mut saw_borders = false;
    let mut style_id: Option<String> = None;
    let mut look = TableLook::word_default();
    let mut saw_look = false;
    let mut rows: Vec<PendingRowBuild> = Vec::new();

    for child in tbl.element_children() {
        match child.local_name() {
            "tblPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "jc" => {
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                let jc = parse_jc_val(value)?;
                                // Official right/end table packing was not measured.
                                if matches!(jc, AlignPara::Right) {
                                    return Err(unsupported());
                                }
                                tbl_jc = Some(jc);
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "tblLook" => {
                            look = parse_tbl_look(p)?;
                            saw_look = true;
                        }
                        "tblW" => {
                            // 缺省或 type=auto：列宽认各列一致的 dxa tcW（Word 会忽略过期 tblGrid）。
                            // type=pct 的 w 是百分之五十为单位：5000 = 内容宽的 100%。
                            // 列比例在 layout 时按内容宽缩放，这里仍可先走 auto/dxa 的列宽来源。
                            let ty = p.attr_local("type").unwrap_or("auto");
                            match ty {
                                "auto" => tbl_w_auto = true,
                                "dxa" => tbl_w_auto = false,
                                "pct" => {
                                    let w = p.attr_local("w").ok_or_else(unsupported)?;
                                    let n: i64 = w.parse().map_err(|_| unsupported())?;
                                    if n <= 0 {
                                        return Err(unsupported());
                                    }
                                    width_pct = Some(n);
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "tblInd" => {
                            let w = p.attr_local("w").ok_or_else(unsupported)?;
                            indent = parse_twip(w)?;
                            let ty = p.attr_local("type").unwrap_or("dxa");
                            if ty != "dxa" {
                                return Err(unsupported());
                            }
                        }
                        "tblBorders" => {
                            saw_borders = true;
                            borders = parse_border_set(p)?;
                        }
                        "tblCellMar" => parse_tbl_cell_mar(
                            p,
                            &mut margin_top,
                            &mut margin_left,
                            &mut margin_bottom,
                            &mut margin_right,
                        )?,
                        "tblLayout" => {
                            let ty = p.attr_local("type").unwrap_or("autofit");
                            if ty != "autofit" && ty != "fixed" {
                                return Err(unsupported());
                            }
                        }
                        "tblStyle" => {
                            let val = p.attr_local("val").ok_or_else(unsupported)?;
                            if val.is_empty() {
                                return Err(unsupported());
                            }
                            style_id = Some(val.to_string());
                        }
                        "shd" => {
                            // 表级填充在样式之后按缺省铺到还没有直接填色的单元格。
                            if attr_has_theme(p) {
                                return Err(unsupported());
                            }
                            // 记下：解析完再应用。此处暂存到 look 之外的局部。
                            // 用 style_id 之后的 direct_fill。
                        }
                        "tblCaption" | "tblDescription" => {}
                        "tblOverlap" => {
                            let val = p.attr_local("val").unwrap_or("never");
                            if val != "never" {
                                return Err(unsupported());
                            }
                        }
                        "tblStyleRowBandSize" | "tblStyleColBandSize" => {}
                        "tblPrChange" => ignore_pr_change(p, "tblPr")?,
                        "bidiVisual" => {
                            // Official bidiVisual val=0 on a short one-cell Hello table is
                            // pixel-identical to omitted. On packing moves the table and is
                            // not invented.
                            if parse_on_off(p, true)? {
                                return Err(unsupported());
                            }
                        }
                        "tblpPr" => accept_tblp_pr_noop(p)?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tblGrid" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "gridCol" => {
                            let w = g.attr_local("w").ok_or_else(unsupported)?;
                            col_widths.push(parse_twip(w)?);
                        }
                        "tblGridChange" => ignore_pr_change(g, "tblGrid")?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tr" => rows.push(parse_plain_row(
                pkg,
                doc_part,
                child,
                col_widths.len(),
                dpi,
                defaults,
                nest,
            )?),
            "bookmarkStart" | "bookmarkEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if col_widths.is_empty() || rows.is_empty() {
        return Err(unsupported());
    }

    // 再扫一遍表级 shd（上面分支占位）。
    let mut table_fill: FillSpec = FillSpec::Unset;
    if let Some(pr) = tbl.child_by_local("tblPr") {
        if let Some(shd) = pr.child_by_local("shd") {
            table_fill = parse_style_fill(pkg, doc_part, shd)?;
        }
        if let Some(sz) = pr.child_by_local("tblStyleRowBandSize") {
            let _ = sz;
        }
    }

    let mut style_def = TableStyleDef::default();
    if let Some(sid) = style_id.as_deref() {
        style_def = load_table_style(pkg, doc_part, sid)?;
        if !saw_look {
            look = TableLook::word_default();
        }
        if !saw_borders {
            if let Some(style_borders) = style_def.borders {
                borders = style_borders;
                saw_borders = true;
            }
        }
    }
    if !saw_borders {
        borders = BorderSet::all_off();
    }

    apply_hmerge_layout(&mut rows, &mut col_widths)?;

    if tbl_w_auto {
        if let Some(preferred) = preferred_auto_col_widths(&rows, col_widths.len()) {
            col_widths = preferred;
        }
    }

    let merges = normalize_merges(&rows, col_widths.len())?;
    let n_rows = rows.len();
    let n_cols = col_widths.len();
    if style_id.is_some() || !matches!(table_fill, FillSpec::Unset) {
        for m in &merges {
            let bits = if style_id.is_some() {
                resolve_cell_style(&style_def, look, m.r0, m.c0, n_rows, n_cols)
            } else {
                CellStyleBits::default()
            };
            let cell = origin_cell_at_mut(&mut rows, m.r0, m.c0)?;
            if cell.fill.is_none() {
                match table_fill {
                    FillSpec::Solid(rgb) => cell.fill = Some(rgb),
                    FillSpec::Auto | FillSpec::Unset => {}
                }
            }
            apply_style_to_cell(cell, &bits);
        }
    }

    let mut fills = Vec::new();
    let mut cell_borders = vec![vec![None; n_cols]; n_rows];
    for m in &merges {
        let cell = origin_cell_at(&rows, m.r0, m.c0)?;
        if let Some(rgb) = cell.fill {
            fills.push((m.r0, m.c0, m.r1, m.c1, rgb));
        }
        cell_borders[m.r0][m.c0] = cell.borders;
    }
    Ok(PendingTable {
        indent_twip: indent,
        width_pct,
        jc: tbl_jc,
        col_widths,
        margin_top,
        margin_left,
        margin_bottom,
        margin_right,
        rows,
        fills,
        borders,
        merges,
        cell_borders,
    })
}

#[derive(Clone)]
struct PendingRowBuild {
    height: RowHeight,
    cells: Vec<PendingCellBuild>,
}

#[derive(Clone)]
struct PendingCellBuild {
    fill: Option<[u8; 3]>,
    tc_w: Option<i64>,
    grid_span: u32,
    v_merge: Option<VMerge>,
    h_merge: Option<VMerge>,
    v_align: VAlign,
    borders: Option<CellBorderSides>,
    paras: Vec<CellPara>,
}

fn parse_plain_row(
    pkg: &Package,
    doc_part: &str,
    tr: &Element,
    _expect_cols: usize,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingRowBuild, Error> {
    let mut height = RowHeight::Auto;
    let mut cells: Vec<PendingCellBuild> = Vec::new();
    for child in tr.element_children() {
        match child.local_name() {
            "trPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "trHeight" => {
                            let h = p
                                .attr_local("val")
                                .or_else(|| p.attr_local("h"))
                                .ok_or_else(unsupported)?;
                            let n = parse_twip(h)?;
                            let rule = p.attr_local("hRule").unwrap_or("atLeast");
                            match rule {
                                "exact" => height = RowHeight::Exact(n),
                                "atLeast" => height = RowHeight::AtLeast(n),
                                "auto" => {
                                    if n != 0 {
                                        return Err(unsupported());
                                    }
                                    height = RowHeight::Auto;
                                }
                                _ => return Err(unsupported()),
                            }
                        }
                        "gridAfter" | "gridBefore" | "wAfter" | "wBefore" => {
                            return Err(unsupported())
                        }
                        "tblHeader" | "cantSplit" => {
                            // Official on or off is a no-op on a short first/only-page
                            // one-cell Hello table. Header-row repeating and split
                            // packing are not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "hidden" => {
                            // Official hidden on or off still paints this short
                            // one-cell Hello row. Hidden-row packing is not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "jc" => {
                            // Official left/start is a no-op on this short auto
                            // one-cell Hello table. center/right move the table
                            // and are not invented.
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen {
                                    return Err(unsupported());
                                }
                                seen = true;
                                match value.as_str() {
                                    "left" | "start" => {}
                                    _ => return Err(unsupported()),
                                }
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "cnfStyle" => {}
                        "ins" => {
                            // Official row ins still paints this short one-cell
                            // Hello row and shows no revision chrome.
                            // Official row del omits the row and is not invented.
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            accept_track_change(p)?;
                        }
                        "trPrChange" => ignore_pr_change(p, "trPr")?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "tc" => cells.push(parse_plain_cell(pkg, doc_part, child, dpi, defaults, nest)?),
            "tblPrEx" => accept_tbl_pr_ex_noop(child)?,
            _ => return Err(unsupported()),
        }
    }
    if cells.is_empty() {
        return Err(unsupported());
    }
    Ok(PendingRowBuild { height, cells })
}

fn in_cell_layout_float_image(floats: &[PendingFloat]) -> Result<PendingImage, Error> {
    if floats.len() != 1 {
        return Err(unsupported());
    }
    let f = &floats[0];
    if !f.layout_in_cell || f.watermark {
        return Err(unsupported());
    }
    if !matches!(f.wrap, FloatWrap::Square) {
        return Err(unsupported());
    }
    if !matches!(
        f.pos_h,
        FloatPosH::Align {
            from: HFrom::Margin,
            align: AlignH::Left
        }
    ) {
        return Err(unsupported());
    }
    if !matches!(
        f.pos_v,
        FloatPosV::Align {
            from: VFrom::Margin,
            align: AlignV::Top
        }
    ) {
        return Err(unsupported());
    }
    Ok(PendingImage {
        indent_twip: 0,
        before_twip: 0,
        after_twip: 0,
        page_break_before: false,
        keep_next: false,
        contextual_spacing: false,
        cx_emu: f.cx_emu,
        cy_emu: f.cy_emu,
        width_px: f.width_px,
        height_px: f.height_px,
        rgba: f.rgba.clone(),
    })
}

fn parse_plain_cell(
    pkg: &Package,
    doc_part: &str,
    tc: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    nest: u32,
) -> Result<PendingCellBuild, Error> {
    let mut fill = None;
    let mut tc_w = None;
    let mut grid_span: u32 = 1;
    let mut v_merge = None;
    let mut h_merge = None;
    let mut v_align = VAlign::Top;
    let mut borders = None;
    let mut paras: Vec<CellPara> = Vec::new();
    for child in tc.element_children() {
        match child.local_name() {
            "tcPr" => {
                for p in child.element_children() {
                    match p.local_name() {
                        "tcW" => {
                            let w = p.attr_local("w").ok_or_else(unsupported)?;
                            let ty = p.attr_local("type").unwrap_or("dxa");
                            match ty {
                                "dxa" => {
                                    let n = parse_twip(w)?;
                                    if n <= 0 {
                                        return Err(unsupported());
                                    }
                                    tc_w = Some(n);
                                }
                                "auto" | "nil" => {}
                                _ => return Err(unsupported()),
                            }
                        }
                        "shd" => match parse_style_fill(pkg, doc_part, p)? {
                            FillSpec::Solid(rgb) => fill = Some(rgb),
                            FillSpec::Auto | FillSpec::Unset => {}
                        },
                        "gridSpan" => {
                            let raw = p.attr_local("val").ok_or_else(unsupported)?;
                            let n: u32 = raw.parse().map_err(|_| unsupported())?;
                            if n < 1 {
                                return Err(unsupported());
                            }
                            grid_span = n;
                        }
                        "vMerge" => {
                            let val = p.attr_local("val").unwrap_or("restart");
                            v_merge = Some(match val {
                                "restart" => VMerge::Restart,
                                "continue" => VMerge::Continue,
                                _ => return Err(unsupported()),
                            });
                        }
                        "vAlign" => {
                            let val = p.attr_local("val").unwrap_or("top");
                            v_align = match val {
                                "top" => VAlign::Top,
                                "center" => VAlign::Center,
                                "bottom" => VAlign::Bottom,
                                _ => return Err(unsupported()),
                            };
                        }
                        "hMerge" => {
                            let val = p.attr_local("val").unwrap_or("continue");
                            h_merge = Some(match val {
                                "restart" => VMerge::Restart,
                                "continue" => VMerge::Continue,
                                _ => return Err(unsupported()),
                            });
                        }
                        "tcBorders" => borders = Some(parse_cell_borders(p)?),
                        "tcMar" => return Err(unsupported()),
                        "noWrap" => {
                            // Official on or off is a no-op on a short unwrapped
                            // one-cell Hello. Wrap packing when a line would wrap
                            // is not invented.
                            let _ = parse_on_off(p, true)?;
                        }
                        "tcFitText" => {
                            // Official val=0 is a no-op on a short one-cell Hello.
                            // On packing is not invented.
                            if parse_on_off(p, true)? {
                                return Err(unsupported());
                            }
                        }
                        "textDirection" => {
                            // Official lrTb in a short one-cell Hello is a no-op.
                            // Other values are not invented.
                            if p.element_children().next().is_some() {
                                return Err(unsupported());
                            }
                            let mut seen = false;
                            for (name, value) in p.attrs.iter() {
                                if local_of(name) != "val" || seen || value != "lrTb" {
                                    return Err(unsupported());
                                }
                                seen = true;
                            }
                            if !seen {
                                return Err(unsupported());
                            }
                        }
                        "hideMark" => {
                            let _ = parse_on_off(p, true)?;
                        }
                        "cnfStyle" => {}
                        "tcPrChange" => ignore_pr_change(p, "tcPr")?,
                        "cellIns" | "cellDel" => ignore_cell_track(p)?,
                        "cellMerge" => ignore_cell_merge(p)?,
                        "headers" => accept_headers_noop(p)?,
                        _ => return Err(unsupported()),
                    }
                }
            }
            "p" => {
                let item = paragraph_kind(pkg, doc_part, child, dpi, defaults, None, None)?;
                reject_mirror_indents_outside_body(&item)?;
                if !item.floats.is_empty() {
                    match item.para {
                        StoryPara::Empty(flow) => {
                            let img = in_cell_layout_float_image(&item.floats)?;
                            paras.push(CellPara::InCellFloat { flow, img });
                        }
                        _ => return Err(unsupported()),
                    }
                } else {
                    match item.para {
                        StoryPara::Table(_) => return Err(unsupported()),
                        StoryPara::Empty(flow) => {
                            if flow.pbdr.is_some() {
                                return Err(unsupported());
                            }
                            paras.push(CellPara::Empty(flow));
                        }
                        StoryPara::Text(text) => {
                            if text.pbdr.is_some() {
                                return Err(unsupported());
                            }
                            paras.push(CellPara::Text(text));
                        }
                        StoryPara::Image(img) => paras.push(CellPara::Image(img)),
                        StoryPara::Mixed(mixed) => paras.push(CellPara::Mixed(mixed)),
                    }
                }
            }
            "tbl" => {
                paras.push(CellPara::Table(Box::new(parse_plain_table(
                    pkg,
                    doc_part,
                    child,
                    dpi,
                    defaults,
                    nest.saturating_add(1),
                )?)));
            }
            _ => return Err(unsupported()),
        }
    }
    if paras.is_empty() {
        return Err(unsupported());
    }
    let flagged = paras.iter().any(cell_contextual_spacing);
    reject_multi_item_contextual(flagged, paras.len())?;
    Ok(PendingCellBuild {
        fill,
        tc_w,
        grid_span,
        v_merge,
        h_merge,
        v_align,
        borders,
        paras,
    })
}

fn preferred_auto_col_widths(rows: &[PendingRowBuild], n: usize) -> Option<Vec<i64>> {
    if n == 0 || rows.is_empty() {
        return None;
    }
    if rows
        .iter()
        .any(|row| row.cells.len() != n || row.cells.iter().any(|c| c.grid_span != 1))
    {
        return None;
    }
    let mut widths = Vec::with_capacity(n);
    for ci in 0..n {
        let w = rows[0].cells[ci].tc_w?;
        if w <= 0 || !rows.iter().all(|row| row.cells[ci].tc_w == Some(w)) {
            return None;
        }
        widths.push(w);
    }
    Some(widths)
}

#[allow(dead_code)]
fn parse_shd_fill(shd: &Element) -> Result<[u8; 3], Error> {
    let fill = shd.attr_local("fill").ok_or_else(unsupported)?;
    if fill.eq_ignore_ascii_case("auto") {
        return Err(unsupported());
    }
    parse_rgb_hex(fill)
}

fn parse_rgb_hex(raw: &str) -> Result<[u8; 3], Error> {
    let s = raw.trim();
    if s.len() != 6 {
        return Err(unsupported());
    }
    let n = u32::from_str_radix(s, 16).map_err(|_| unsupported())?;
    Ok([
        ((n >> 16) & 0xff) as u8,
        ((n >> 8) & 0xff) as u8,
        (n & 0xff) as u8,
    ])
}

/// 本切片只画 `single` + `auto`/`000000`；`nil`/`none` 为无边；其它 NI。
#[allow(dead_code)]
fn border_is_single_black(el: &Element) -> Result<bool, Error> {
    let val = el.attr_local("val").unwrap_or("nil");
    match val {
        "nil" | "none" => Ok(false),
        "single" => {
            let color = el.attr_local("color").unwrap_or("auto");
            if !(color.eq_ignore_ascii_case("auto") || color.eq_ignore_ascii_case("000000")) {
                return Err(unsupported());
            }
            // sz 缺省或正的八分之一磅；96dpi 下 4 与 6 官方都是约 1 像素。
            let sz = el.attr_local("sz").unwrap_or("4");
            let sz_eighths: i64 = sz.parse().map_err(|_| unsupported())?;
            if sz_eighths <= 0 {
                // 允许常见细线 2/4/8（¼/½/1 pt）；都画成 1px 黑（oracle 半磅=1px）。
                return Err(unsupported());
            }
            Ok(true)
        }
        _ => Err(unsupported()),
    }
}

fn paint_table(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    tbl: &TableBlit,
    dpi: RenderDpi,
) -> Result<(), Error> {
    let x0 = twip_px_unclamped(tbl.left_twip, dpi)? as i32;
    let y0 = twip_px_unclamped(tbl.top_twip, dpi)? as i32;
    if x0 < 0 || y0 < 0 {
        return Err(unsupported());
    }
    // 累计网格线像素（与 Word PDF 累计取整一致）。
    let mut xs = vec![x0];
    let mut acc = tbl.left_twip;
    for w in &tbl.col_widths {
        acc = acc.saturating_add(*w);
        xs.push(twip_px_unclamped(acc, dpi)? as i32);
    }
    let mut ys = vec![y0];
    acc = tbl.top_twip;
    for h in &tbl.row_heights {
        acc = acc.saturating_add(*h);
        ys.push(twip_px_unclamped(acc, dpi)? as i32);
    }
    let right = *xs.last().unwrap();
    let bottom = *ys.last().unwrap();
    if right > page_w as i32 || bottom > page_h as i32 {
        return Err(unsupported());
    }

    // 官方 Export 把单元格 shd / themeFill 填到网格线（有边时也不内缩）；边框后画，叠在填色上。
    // 不把官方 PDF 的 1 通道色差或表线抗锯齿拟合成填色。
    for &(r0, c0, r1, c1, color) in &tbl.fills {
        if r1 >= ys.len() || c1 >= xs.len() || r1 <= r0 || c1 <= c0 {
            return Err(unsupported());
        }
        fill_rect_rgb(rgb, page_w, page_h, xs[c0], ys[r0], xs[c1], ys[r1], color)?;
    }

    let n_rows = tbl.row_heights.len();
    let n_cols = tbl.col_widths.len();
    // 横线：按列分段，穿过纵向合并内部的段不画。格级 tcBorders 覆盖或继承表边，共享边任一侧为开则画。
    for i in 0..ys.len() {
        for c in 0..n_cols {
            if merge_covers_h(&tbl.merges, i, c) {
                continue;
            }
            let edge = resolved_h_edge(tbl, i, c);
            if !edge.on {
                continue;
            }
            hline_rgb(rgb, page_w, page_h, xs[c], xs[c + 1], ys[i], edge.color)?;
        }
    }
    // 竖线：按行分段，穿过横向合并内部的段不画。
    for i in 0..xs.len() {
        for r in 0..n_rows {
            if merge_covers_v(&tbl.merges, i, r) {
                continue;
            }
            let edge = resolved_v_edge(tbl, i, r);
            if !edge.on {
                continue;
            }
            vline_rgb(rgb, page_w, page_h, ys[r], ys[r + 1], xs[i], edge.color)?;
        }
    }
    Ok(())
}

fn fill_rect_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if x2 <= x1 || y2 <= y1 {
        return Ok(());
    }
    for y in y1..y2 {
        if y < 0 || y >= page_h as i32 {
            continue;
        }
        for x in x1..x2 {
            if x < 0 || x >= page_w as i32 {
                continue;
            }
            let i = (y as usize * page_w as usize + x as usize) * 3;
            rgb[i] = color[0];
            rgb[i + 1] = color[1];
            rgb[i + 2] = color[2];
        }
    }
    Ok(())
}

fn hline_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    x1: i32,
    x2: i32,
    y: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if y < 0 || y >= page_h as i32 {
        return Ok(());
    }
    let (a, b) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
    for x in a..=b {
        if x < 0 || x >= page_w as i32 {
            continue;
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        rgb[i] = color[0];
        rgb[i + 1] = color[1];
        rgb[i + 2] = color[2];
    }
    Ok(())
}

fn vline_rgb(
    rgb: &mut [u8],
    page_w: u32,
    page_h: u32,
    y1: i32,
    y2: i32,
    x: i32,
    color: [u8; 3],
) -> Result<(), Error> {
    if x < 0 || x >= page_w as i32 {
        return Ok(());
    }
    let (a, b) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
    for y in a..=b {
        if y < 0 || y >= page_h as i32 {
            continue;
        }
        let i = (y as usize * page_w as usize + x as usize) * 3;
        rgb[i] = color[0];
        rgb[i + 1] = color[1];
        rgb[i + 2] = color[2];
    }
    Ok(())
}

fn push_shd_fill(page: &mut Page, left: i64, top: i64, width: i64, height: i64, color: [u8; 3]) {
    if width <= 0 || height <= 0 {
        return;
    }
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: height,
        color,
    });
}

fn side_space(side: Option<PageBorderSide>, fallback: i64) -> i64 {
    side.map(|s| s.space_twip).unwrap_or(fallback)
}

fn push_border_rule(
    page: &mut Page,
    left: i64,
    top: i64,
    width: i64,
    thickness: i64,
    color: [u8; 3],
) {
    if width <= 0 || thickness <= 0 {
        return;
    }
    page.rules.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: thickness,
        color,
    });
}

fn push_page_border_rules(page: &mut Page, page_w: i64, page_h: i64, borders: PageBorders) {
    let left_space = side_space(borders.left, side_space(borders.top, 0));
    let right_space = side_space(borders.right, side_space(borders.top, 0));
    let top_space = side_space(borders.top, side_space(borders.left, 0));
    let bottom_space = side_space(borders.bottom, side_space(borders.left, 0));
    if let Some(side) = borders.top {
        push_border_rule(
            page,
            left_space,
            top_space,
            page_w
                .saturating_sub(left_space)
                .saturating_sub(right_space),
            side.sz_twip,
            side.color,
        );
    }
    if let Some(side) = borders.bottom {
        push_border_rule(
            page,
            left_space,
            page_h
                .saturating_sub(bottom_space)
                .saturating_sub(side.sz_twip),
            page_w
                .saturating_sub(left_space)
                .saturating_sub(right_space),
            side.sz_twip,
            side.color,
        );
    }
    if let Some(side) = borders.left {
        push_border_rule(
            page,
            left_space,
            top_space,
            side.sz_twip,
            page_h
                .saturating_sub(top_space)
                .saturating_sub(bottom_space),
            side.color,
        );
    }
    if let Some(side) = borders.right {
        push_border_rule(
            page,
            page_w
                .saturating_sub(right_space)
                .saturating_sub(side.sz_twip),
            top_space,
            side.sz_twip,
            page_h
                .saturating_sub(top_space)
                .saturating_sub(bottom_space),
            side.color,
        );
    }
}

fn reject_unmeasured_pbdr_stacks(line: &PendingText) -> Result<(), Error> {
    if line.pbdr.is_none() {
        return Ok(());
    }
    if line.list_marker.is_some()
        || line.shd_fill.is_some()
        || line.highlight.is_some()
        || line.underline != UnderlineKind::None
        || line.strike != StrikeKind::None
        || line.char_spacing_twip != 0
        || line.w_scale_pct != 100
        || line.vert_align != VertAlign::Baseline
        || line.word_wrap_off
        || line.has_no_break_hyphen
        || line.has_soft_hyphen
        || line.contextual_spacing
        || line.text.contains('\t')
        || line.text.contains('\n')
        || line.text.contains('\u{0c}')
        || line.text.contains('\u{0e}')
        || !matches!(
            line.line,
            LineSpacing::Auto {
                two_hundred_fortieths: 240
            }
        )
    {
        return Err(unsupported());
    }
    Ok(())
}

fn push_para_border_rules(
    page: &mut Page,
    box_left: i64,
    box_right: i64,
    y0: i64,
    typo_box_bottom: i64,
    borders: ParaBorders,
    draw_top: bool,
    draw_bottom: bool,
    v_extend_after_typo: i64,
) {
    let y1 = typo_box_bottom.saturating_add(borders.bottom_pad());
    let left_outer = borders.left.map(|side| {
        box_left
            .saturating_sub(side.space_twip)
            .saturating_sub(PBDR_LR_INSET_TWIP)
            .saturating_sub(side.sz_twip)
    });
    let right_outer = borders.right.map(|side| {
        box_right
            .saturating_add(side.space_twip)
            .saturating_add(PBDR_LR_INSET_TWIP)
            .saturating_add(side.sz_twip)
    });
    if draw_top {
        if let Some(side) = borders.top {
            let left = left_outer.unwrap_or_else(|| {
                box_left
                    .saturating_sub(side.space_twip)
                    .saturating_sub(side.sz_twip)
            });
            let right = right_outer.unwrap_or_else(|| {
                box_right
                    .saturating_add(side.space_twip)
                    .saturating_add(side.sz_twip)
            });
            push_border_rule(
                page,
                left,
                y0,
                right.saturating_sub(left),
                side.sz_twip,
                side.color,
            );
        }
    }
    if draw_bottom {
        if let Some(side) = borders.bottom {
            let left = left_outer.unwrap_or_else(|| {
                box_left
                    .saturating_sub(side.space_twip)
                    .saturating_sub(side.sz_twip)
            });
            let right = right_outer.unwrap_or_else(|| {
                box_right
                    .saturating_add(side.space_twip)
                    .saturating_add(side.sz_twip)
            });
            push_border_rule(
                page,
                left,
                y1.saturating_sub(side.sz_twip),
                right.saturating_sub(left),
                side.sz_twip,
                side.color,
            );
        }
    }
    let v_bot = if draw_bottom && borders.bottom.is_some() {
        y1
    } else {
        typo_box_bottom.saturating_add(v_extend_after_typo)
    };
    if let Some(side) = borders.left {
        let outer = left_outer.unwrap_or(box_left);
        push_border_rule(
            page,
            outer,
            y0,
            side.sz_twip,
            v_bot.saturating_sub(y0),
            side.color,
        );
    }
    if let Some(side) = borders.right {
        let outer = right_outer
            .map(|r| r.saturating_sub(side.sz_twip))
            .unwrap_or(box_right);
        push_border_rule(
            page,
            outer,
            y0,
            side.sz_twip,
            v_bot.saturating_sub(y0),
            side.color,
        );
    }
}

fn parse_para_borders(el: &Element) -> Result<Option<ParaBorders>, Error> {
    if el
        .attrs
        .iter()
        .any(|(name, _)| !local_of(name).is_empty() && local_of(name) != "val")
    {
        // pBdr itself has no measured attrs; unexpected attrs stay NI.
        if !el.attrs.is_empty() {
            return Err(unsupported());
        }
    }
    if !el.attrs.is_empty() {
        return Err(unsupported());
    }
    let mut out = ParaBorders {
        top: None,
        left: None,
        bottom: None,
        right: None,
        between: None,
    };
    let mut seen = [false; 4];
    let mut seen_between = false;
    let mut seen_bar = false;
    for side in el.element_children() {
        match side.local_name() {
            "top" | "left" | "bottom" | "right" => {
                let idx = match side.local_name() {
                    "top" => 0,
                    "left" => 1,
                    "bottom" => 2,
                    "right" => 3,
                    _ => return Err(unsupported()),
                };
                if seen[idx] {
                    return Err(unsupported());
                }
                seen[idx] = true;
                let parsed = parse_para_border_side(side)?;
                match idx {
                    0 => out.top = parsed,
                    1 => out.left = parsed,
                    2 => out.bottom = parsed,
                    3 => out.right = parsed,
                    _ => return Err(unsupported()),
                }
            }
            "between" => {
                if seen_between {
                    return Err(unsupported());
                }
                seen_between = true;
                // Official val=nil/none between, even with sz/space/color,
                // is typo-identical to omitted.
                out.between = if para_border_side_is_nil(side)? {
                    None
                } else {
                    parse_para_border_side(side)?
                };
            }
            "bar" => {
                // Official w:bar on a short unwrapped LTR Latin paragraph,
                // including stacked with left, is typo-identical to omitted.
                // Do not invent a bar geometry official typo does not show.
                if seen_bar {
                    return Err(unsupported());
                }
                seen_bar = true;
                let _ = parse_para_border_side(side)?;
            }
            _ => return Err(unsupported()),
        }
    }
    if out.top.is_none()
        && out.left.is_none()
        && out.bottom.is_none()
        && out.right.is_none()
        && out.between.is_none()
    {
        return Ok(None);
    }
    Ok(Some(out))
}

fn para_border_side_is_nil(el: &Element) -> Result<bool, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" | "space" | "color" => {}
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    Ok(val == "nil" || val == "none")
}

fn pbdr_box_sides_eq(a: &ParaBorders, b: &ParaBorders) -> bool {
    a.top == b.top && a.left == b.left && a.bottom == b.bottom && a.right == b.right
}

fn official_pbdr_can_merge(
    a: &PendingText,
    b: &PendingText,
    typo_lines: usize,
) -> Result<bool, Error> {
    let Some(ba) = a.pbdr else {
        return Ok(false);
    };
    let Some(bb) = b.pbdr else {
        return Ok(false);
    };
    // Official typo: consecutive matching short left Latin paras merge
    // into one outer box (first top, last bottom, continuous left/right)
    // and, when between matches, keep the already-landed between gap/rule
    // inside that box. Do not invent wrap, indent, or mismatched sides.
    if typo_lines != 1
        || a.after_twip != 0
        || b.before_twip != 0
        || a.indent_twip != 0
        || a.indent_first_delta != 0
        || a.indent_right != 0
        || b.indent_twip != 0
        || b.indent_first_delta != 0
        || b.indent_right != 0
        || !matches!(a.jc, None | Some(AlignPara::Left))
        || !matches!(b.jc, None | Some(AlignPara::Left))
    {
        return Err(unsupported());
    }
    if !pbdr_box_sides_eq(&ba, &bb) || ba.between != bb.between {
        return Err(unsupported());
    }
    Ok(true)
}

fn official_pbdr_merged_with_next(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<bool, Error> {
    let next = match story.get(idx + 1).map(|item| &item.para) {
        Some(StoryPara::Text(next)) => next,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        _ => return Ok(false),
    };
    official_pbdr_can_merge(line, next, typo_lines)
}

fn official_pbdr_merged_with_prev(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<bool, Error> {
    if idx == 0 {
        return Ok(false);
    }
    let prev = match story.get(idx - 1).map(|item| &item.para) {
        Some(StoryPara::Text(prev)) => prev,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        _ => return Ok(false),
    };
    official_pbdr_can_merge(prev, line, typo_lines)
}

fn official_between_rule(
    line: &PendingText,
    story: &[StoryItem],
    idx: usize,
    typo_lines: usize,
) -> Result<Option<PageBorderSide>, Error> {
    let Some(borders) = line.pbdr else {
        return Ok(None);
    };
    let Some(side) = borders.between else {
        return Ok(None);
    };
    let next = match story.get(idx + 1).map(|item| &item.para) {
        None => return Ok(None),
        Some(StoryPara::Text(next)) => next,
        Some(StoryPara::Empty(flow)) if flow.pbdr.is_some() => return Err(unsupported()),
        Some(_) => return Ok(None),
    };
    let Some(next_borders) = next.pbdr else {
        return Ok(None);
    };
    let Some(next_side) = next_borders.between else {
        return Ok(None);
    };
    if side != next_side {
        return Err(unsupported());
    }
    official_pbdr_can_merge(line, next, typo_lines)?;
    if typo_lines != 1
        || line.after_twip != 0
        || next.before_twip != 0
        || line.indent_twip != 0
        || line.indent_first_delta != 0
        || line.indent_right != 0
        || next.indent_twip != 0
        || next.indent_first_delta != 0
        || next.indent_right != 0
        || !matches!(line.jc, None | Some(AlignPara::Left))
        || !matches!(next.jc, None | Some(AlignPara::Left))
    {
        return Err(unsupported());
    }
    Ok(Some(side))
}

fn parse_para_border_side(el: &Element) -> Result<Option<PageBorderSide>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    let mut sz = None;
    let mut space = None;
    let mut color = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    if val == "nil" || val == "none" {
        if sz.is_some() || space.is_some() || color.is_some() {
            return Err(unsupported());
        }
        return Ok(None);
    }
    if val != "single" {
        return Err(unsupported());
    }
    let sz_raw = sz.ok_or_else(unsupported)?;
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    if sz_eighths <= 0 {
        return Err(unsupported());
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    if sz_twip <= 0 {
        return Err(unsupported());
    }
    let space_pt: i64 = match space {
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
        None => 0,
    };
    if space_pt < 0 {
        return Err(unsupported());
    }
    let color_raw = color.unwrap_or("auto");
    let color = if color_raw.eq_ignore_ascii_case("auto") {
        [0, 0, 0]
    } else {
        parse_rgb_hex(color_raw)?
    };
    Ok(Some(PageBorderSide {
        color,
        space_twip: space_pt.saturating_mul(20),
        sz_twip,
    }))
}

fn parse_pg_borders(el: &Element) -> Result<Option<PageBorders>, Error> {
    if pg_borders_all_nil(el) {
        return Ok(None);
    }
    let mut offset_from_page = true;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "offsetFrom" => match value.as_str() {
                "page" => offset_from_page = true,
                _ => return Err(unsupported()),
            },
            "display" | "zOrder" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    if !offset_from_page {
        return Err(unsupported());
    }
    let mut out = PageBorders {
        top: None,
        left: None,
        bottom: None,
        right: None,
    };
    let mut seen = [false; 4];
    for side in el.element_children() {
        let idx = match side.local_name() {
            "top" => 0,
            "left" => 1,
            "bottom" => 2,
            "right" => 3,
            _ => return Err(unsupported()),
        };
        if seen[idx] {
            return Err(unsupported());
        }
        seen[idx] = true;
        let parsed = parse_page_border_side(side)?;
        match idx {
            0 => out.top = parsed,
            1 => out.left = parsed,
            2 => out.bottom = parsed,
            3 => out.right = parsed,
            _ => return Err(unsupported()),
        }
    }
    if out.top.is_none() && out.left.is_none() && out.bottom.is_none() && out.right.is_none() {
        return Ok(None);
    }
    Ok(Some(out))
}

fn parse_page_border_side(el: &Element) -> Result<Option<PageBorderSide>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut val = None;
    let mut sz = None;
    let mut space = None;
    let mut color = None;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => val = Some(value.as_str()),
            "sz" => sz = Some(value.as_str()),
            "space" => space = Some(value.as_str()),
            "color" => color = Some(value.as_str()),
            _ => return Err(unsupported()),
        }
    }
    let val = val.ok_or_else(unsupported)?;
    if val == "nil" || val == "none" {
        if sz.is_some() || space.is_some() || color.is_some() {
            return Err(unsupported());
        }
        return Ok(None);
    }
    if val != "single" {
        return Err(unsupported());
    }
    let sz_raw = sz.ok_or_else(unsupported)?;
    let sz_eighths: i64 = sz_raw.parse().map_err(|_| unsupported())?;
    if sz_eighths <= 0 {
        return Err(unsupported());
    }
    let sz_twip = sz_eighths.saturating_mul(20) / 8;
    if sz_twip <= 0 {
        return Err(unsupported());
    }
    let space_pt: i64 = match space {
        Some(raw) => raw.parse().map_err(|_| unsupported())?,
        None => 0,
    };
    if space_pt < 0 {
        return Err(unsupported());
    }
    let color_raw = color.unwrap_or("auto");
    if color_raw.eq_ignore_ascii_case("auto") {
        return Err(unsupported());
    }
    let color = parse_rgb_hex(color_raw)?;
    Ok(Some(PageBorderSide {
        color,
        space_twip: space_pt.saturating_mul(20),
        sz_twip,
    }))
}

fn rpr_style_id(rpr: &Element) -> Option<String> {
    rpr.child_by_local("rStyle")
        .and_then(|el| el.attr_local("val"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn paint_owned_rstyle(id: &str) -> bool {
    matches!(
        id,
        "FootnoteReference"
            | "EndnoteReference"
            | "FootnoteText"
            | "EndnoteText"
            | "CommentReference"
            | "CommentText"
            | "DefaultParagraphFont"
    )
}

/// Official ExportAsFixedFormat typo of character styles:
/// a missing style is pixel-identical to omitted; a present character style's
/// rPr is typo-identical to the same rPr written on the run; run rPr overlays
/// the style (color override keeps the style underline). basedOn
/// DefaultParagraphFont is a no-op when empty. Unmeasured style rPr stays NI.
fn apply_char_style(
    pkg: &Package,
    doc_part: &str,
    style_id: &str,
    sz: &mut u32,
    fonts: &mut RunFonts,
    color: &mut [u8; 3],
    color_set: &mut bool,
    bold: &mut bool,
    bold_set: &mut bool,
    italic: &mut bool,
    italic_set: &mut bool,
    sz_set: &mut bool,
    fonts_set: &mut bool,
    caps: &mut bool,
    spacing_twip: &mut i64,
    vert_align: &mut VertAlign,
    vanish: &mut bool,
    small_caps: &mut bool,
    w_scale_pct: &mut u32,
    highlight: &mut Option<[u8; 3]>,
    underline: &mut UnderlineKind,
    strike: &mut StrikeKind,
    em: &mut EmKind,
    outline: &mut bool,
) -> Result<(), Error> {
    if paint_owned_rstyle(style_id) {
        return Ok(());
    }
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Ok(());
    };
    let styles_doc = xml::parse(pkg.get(&part)?)?;
    if styles::find_style(&styles_doc.root, style_id).is_none() {
        return Ok(());
    }
    let mut chain = Vec::new();
    let mut cur = Some(style_id.to_string());
    let mut guard = 0usize;
    while let Some(id) = cur {
        guard += 1;
        if guard > 16 || chain.iter().any(|s: &String| s == &id) {
            return Err(unsupported());
        }
        let Some(el) = styles::find_style(&styles_doc.root, &id) else {
            break;
        };
        if let Some(ty) = el.attr_local("type") {
            if ty != "character" {
                return Err(unsupported());
            }
        }
        chain.push(id);
        cur = el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if cur.as_deref() == Some("DefaultParagraphFont") {
            if let Some(el) = styles::find_style(&styles_doc.root, "DefaultParagraphFont") {
                apply_char_style_definition(
                    el,
                    pkg,
                    doc_part,
                    sz,
                    fonts,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    caps,
                    spacing_twip,
                    vert_align,
                    vanish,
                    small_caps,
                    w_scale_pct,
                    highlight,
                    underline,
                    strike,
                    em,
                    outline,
                )?;
            }
            cur = None;
        }
    }
    for id in chain.iter().rev() {
        let el = styles::find_style(&styles_doc.root, id).ok_or_else(unsupported)?;
        apply_char_style_definition(
            el,
            pkg,
            doc_part,
            sz,
            fonts,
            color,
            color_set,
            bold,
            bold_set,
            italic,
            italic_set,
            sz_set,
            fonts_set,
            caps,
            spacing_twip,
            vert_align,
            vanish,
            small_caps,
            w_scale_pct,
            highlight,
            underline,
            strike,
            em,
            outline,
        )?;
    }
    Ok(())
}

fn apply_char_style_definition(
    el: &Element,
    pkg: &Package,
    doc_part: &str,
    sz: &mut u32,
    fonts: &mut RunFonts,
    color: &mut [u8; 3],
    color_set: &mut bool,
    bold: &mut bool,
    bold_set: &mut bool,
    italic: &mut bool,
    italic_set: &mut bool,
    sz_set: &mut bool,
    fonts_set: &mut bool,
    caps: &mut bool,
    spacing_twip: &mut i64,
    vert_align: &mut VertAlign,
    vanish: &mut bool,
    small_caps: &mut bool,
    w_scale_pct: &mut u32,
    highlight: &mut Option<[u8; 3]>,
    underline: &mut UnderlineKind,
    strike: &mut StrikeKind,
    em: &mut EmKind,
    outline: &mut bool,
) -> Result<(), Error> {
    for child in el.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "aliases" | "rsid" => {
                accept_style_meta(child)?;
            }
            "rPr" => {
                let saved_highlight = *highlight;
                parse_plain_rpr(
                    child,
                    sz,
                    fonts,
                    color,
                    color_set,
                    bold,
                    bold_set,
                    italic,
                    italic_set,
                    sz_set,
                    fonts_set,
                    caps,
                    spacing_twip,
                    vert_align,
                    vanish,
                    small_caps,
                    w_scale_pct,
                    highlight,
                    underline,
                    strike,
                    em,
                    outline,
                    Some((pkg, doc_part)),
                )?;
                // Official typo: character style highlight is a no-op
                // (typo-identical to omitted). Do not invent a fill official
                // Export did not paint. Character style shd is still applied.
                // Highlight plus shd on the same character style rPr is unmeasured.
                if child.child_by_local("highlight").is_some() {
                    if child.child_by_local("shd").is_some() {
                        return Err(unsupported());
                    }
                    *highlight = saved_highlight;
                }
                if *caps
                    || *spacing_twip != 0
                    || *vert_align != VertAlign::Baseline
                    || *vanish
                    || *small_caps
                    || *w_scale_pct != 100
                    || *strike != StrikeKind::None
                    || *em != EmKind::None
                    || *outline
                    || fonts.cs_on
                {
                    return Err(unsupported());
                }
            }
            "pPr" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn ppr_style_id(ppr: &Element) -> Option<String> {
    ppr.child_by_local("pStyle")
        .and_then(|el| el.attr_local("val"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn apply_para_style(
    pkg: &Package,
    doc_part: &str,
    style_id: &str,
    indent: &mut i64,
    flow: &mut ParaFlow,
    run: &mut StyleRunDefaults,
) -> Result<(), Error> {
    let Some(part) = styles::styles_part(pkg, doc_part)? else {
        return Err(unsupported());
    };
    let styles_doc = xml::parse(pkg.get(&part)?)?;
    let mut chain = Vec::new();
    let mut cur = Some(style_id.to_string());
    let mut guard = 0usize;
    while let Some(id) = cur {
        guard += 1;
        if guard > 16 {
            return Err(unsupported());
        }
        if chain.iter().any(|s: &String| s == &id) {
            return Err(unsupported());
        }
        let Some(el) = styles::find_style(&styles_doc.root, &id) else {
            return Err(unsupported());
        };
        if let Some(ty) = el.attr_local("type") {
            if ty != "paragraph" {
                return Err(unsupported());
            }
        }
        chain.push(id);
        cur = el
            .child_by_local("basedOn")
            .and_then(|e| e.attr_local("val"))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if cur.as_deref() == Some("Normal") {
            // Normal in this package is an empty based style; still apply if it has pPr/rPr.
            if let Some(el) = styles::find_style(&styles_doc.root, "Normal") {
                apply_style_definition(el, indent, flow, run, Some((pkg, doc_part)))?;
            }
            cur = None;
        }
    }
    for id in chain.iter().rev() {
        let el = styles::find_style(&styles_doc.root, id).ok_or_else(unsupported)?;
        apply_style_definition(el, indent, flow, run, Some((pkg, doc_part)))?;
    }
    Ok(())
}

fn apply_style_definition(
    el: &Element,
    indent: &mut i64,
    flow: &mut ParaFlow,
    run: &mut StyleRunDefaults,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    for child in el.element_children() {
        match child.local_name() {
            "name" | "basedOn" | "next" | "link" | "autoRedefine" | "hidden" | "uiPriority"
            | "semiHidden" | "unhideWhenUsed" | "qFormat" | "locked" | "personal"
            | "personalCompose" | "personalReply" | "aliases" | "rsid" => {
                accept_style_meta(child)?;
            }
            "pPr" => parse_plain_ppr(child, indent, flow, theme)?,
            "rPr" => apply_style_rpr(child, run, theme)?,
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn accept_style_meta(el: &Element) -> Result<(), Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (name, _) in el.attrs.iter() {
        if local_of(name) != "val" {
            return Err(unsupported());
        }
    }
    Ok(())
}

fn apply_style_rpr(
    rpr: &Element,
    run: &mut StyleRunDefaults,
    theme: Option<(&Package, &str)>,
) -> Result<(), Error> {
    let mut sz = run.sz.unwrap_or(DEFAULT_SZ);
    let mut fonts = run.fonts.clone().unwrap_or_default();
    let mut color = run.color.unwrap_or([0, 0, 0]);
    let mut color_set = run.color.is_some();
    let mut bold = run.bold.unwrap_or(false);
    let mut bold_set = run.bold.is_some();
    let mut italic = run.italic.unwrap_or(false);
    let mut italic_set = run.italic.is_some();
    let mut sz_set = run.sz.is_some();
    let mut fonts_set = run.fonts.is_some();
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    parse_plain_rpr(
        rpr,
        &mut sz,
        &mut fonts,
        &mut color,
        &mut color_set,
        &mut bold,
        &mut bold_set,
        &mut italic,
        &mut italic_set,
        &mut sz_set,
        &mut fonts_set,
        &mut caps,
        &mut spacing_twip,
        &mut vert_align,
        &mut vanish,
        &mut small_caps,
        &mut w_scale_pct,
        &mut highlight,
        &mut underline,
        &mut strike,
        &mut em,
        &mut outline,
        theme,
    )?;
    // Official typo: paragraph style rPr highlight typo-identical to a body
    // run highlight (same typo line box). Stored on shd_fill like style shd.
    if caps
        || spacing_twip != 0
        || vert_align != VertAlign::Baseline
        || vanish
        || small_caps
        || w_scale_pct != 100
        || underline != UnderlineKind::None
        || strike != StrikeKind::None
        || em != EmKind::None
        || fonts.cs_on
    {
        return Err(unsupported());
    }
    if highlight.is_some() {
        run.shd_fill = highlight;
    }
    if sz_set {
        run.sz = Some(sz);
    }
    if bold_set {
        run.bold = Some(bold);
    }
    if italic_set {
        run.italic = Some(italic);
    }
    if color_set {
        run.color = Some(color);
    }
    if fonts_set {
        run.fonts = Some(fonts);
    }
    Ok(())
}

fn parse_para_shd(el: &Element, theme: Option<(&Package, &str)>) -> Result<Option<[u8; 3]>, Error> {
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    let mut seen_val = false;
    let mut fill = None;
    let mut has_theme = false;
    for (name, value) in el.attrs.iter() {
        match local_of(name) {
            "val" => {
                if seen_val || (value != "clear" && value != "nil") {
                    return Err(unsupported());
                }
                seen_val = true;
            }
            "color" => {
                if value != "auto" {
                    return Err(unsupported());
                }
            }
            "fill" => fill = Some(value.as_str()),
            "themeFill" | "themeFillTint" | "themeFillShade" => has_theme = true,
            _ => return Err(unsupported()),
        }
    }
    if !seen_val {
        return Err(unsupported());
    }
    if has_theme {
        // Official typo: themeFill (+ shade/tint) wins over a stale fill,
        // typo-identical to the same color written as an explicit fill.
        // themeFillTint/themeFillShade without themeFill stay NI.
        if el.attr_local("themeFill").is_none() {
            return Err(unsupported());
        }
        let (pkg, doc_part) = theme.ok_or_else(unsupported)?;
        return parse_theme_fill(pkg, doc_part, el);
    }
    match fill {
        None | Some("auto") => Ok(None),
        Some(raw) => Ok(Some(parse_rgb_hex(raw)?)),
    }
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::PageImageUnsupported, "id")
}

fn typo_width_control(
    text: &str,
    sz: u32,
    fonts: &RunFonts,
    dpi: RenderDpi,
    bold: bool,
    italic: bool,
) -> Result<(i64, RunFonts), Error> {
    if let Ok(w) = typo_width_twip(text, sz, fonts, dpi, bold, italic) {
        return Ok((w, fonts.clone()));
    }
    for name in ["Segoe UI Symbol", "Segoe UI", "Calibri"] {
        let fallback = RunFonts {
            ascii: name.into(),
            east_asia: name.into(),
            cs: String::new(),
            cs_on: false,
        };
        if let Ok(w) = typo_width_twip(text, sz, &fallback, dpi, bold, italic) {
            return Ok((w, fallback));
        }
    }
    Err(unsupported())
}

fn sdt_kind_supported(kind: super::sdt::SdtKind) -> bool {
    !matches!(
        kind,
        super::sdt::SdtKind::Picture
            | super::sdt::SdtKind::RepeatingSection
            | super::sdt::SdtKind::Group
            | super::sdt::SdtKind::Equation
    )
}

fn sdt_content_ok(content: &Element) -> bool {
    fn walk(el: &Element) -> bool {
        match el.local_name() {
            "drawing" | "object" | "pict" | "oleObject" | "ink" | "ruby" | "oMath"
            | "oMathPara" | "fldChar" | "footnoteReference" | "endnoteReference"
            | "commentReference" | "hyperlink" | "tbl" | "p" => false,
            _ => el.element_children().all(walk),
        }
    }
    content.element_children().all(walk)
}

fn first_sdt_run_style(
    content: &Element,
    defaults: &RunFonts,
) -> Result<(u32, RunFonts, [u8; 3], bool), Error> {
    let mut sz = DEFAULT_SZ;
    let mut fonts = defaults.clone();
    let mut color = [0u8, 0, 0];
    let mut color_set = false;
    let mut bold = false;
    let mut bold_set = false;
    let mut italic = false;
    let mut italic_set = false;
    let mut sz_set = false;
    let mut fonts_set = false;
    let mut caps = false;
    let mut spacing_twip = 0i64;
    let mut vert_align = VertAlign::Baseline;
    let mut vanish = false;
    let mut small_caps = false;
    let mut w_scale_pct = 100u32;
    let mut highlight = None;
    let mut underline = UnderlineKind::None;
    let mut strike = StrikeKind::None;
    let mut em = EmKind::None;
    let mut outline = false;
    for child in content.element_children() {
        if child.local_name() != "r" {
            continue;
        }
        for g in child.element_children() {
            if g.local_name() == "rPr" {
                parse_plain_rpr(
                    g,
                    &mut sz,
                    &mut fonts,
                    &mut color,
                    &mut color_set,
                    &mut bold,
                    &mut bold_set,
                    &mut italic,
                    &mut italic_set,
                    &mut sz_set,
                    &mut fonts_set,
                    &mut caps,
                    &mut spacing_twip,
                    &mut vert_align,
                    &mut vanish,
                    &mut small_caps,
                    &mut w_scale_pct,
                    &mut highlight,
                    &mut underline,
                    &mut strike,
                    &mut em,
                    &mut outline,
                    None,
                )?;
                if vert_align != VertAlign::Baseline
                    || vanish
                    || small_caps
                    || w_scale_pct != 100
                    || highlight.is_some()
                    || underline != UnderlineKind::None
                    || strike != StrikeKind::None
                    || em != EmKind::None
                    || fonts.cs_on
                {
                    return Err(unsupported());
                }
            }
        }
        break;
    }
    Ok((sz, fonts, color, bold))
}

fn control_display_text(sdt: &Element, kind: super::sdt::SdtKind) -> String {
    let mut text = super::sdt::sdt_text(sdt);
    if kind == super::sdt::SdtKind::Checkbox && text.trim().is_empty() {
        let checked = super::sdt::checkbox_checked(sdt.child_by_local("sdtPr"));
        text = if checked {
            super::sdt::CHECKED_MARK
        } else {
            super::sdt::UNCHECKED_MARK
        }
        .to_string();
    }
    text
}

fn push_inline_picture_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    let mut saw_pic = false;
    for child in content.element_children() {
        match child.local_name() {
            "r" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "rPr" => {
                            let mut sz = DEFAULT_SZ;
                            let mut fonts = RunFonts {
                                ascii: String::new(),
                                east_asia: String::new(),
                                cs: String::new(),
                                cs_on: false,
                            };
                            let mut color = [0u8, 0, 0];
                            let mut color_set = false;
                            let mut bold = false;
                            let mut bold_set = false;
                            let mut italic = false;
                            let mut italic_set = false;
                            let mut sz_set = false;
                            let mut fonts_set = false;
                            let mut caps = false;
                            let mut spacing_twip = 0i64;
                            let mut vert_align = VertAlign::Baseline;
                            let mut vanish = false;
                            let mut small_caps = false;
                            let mut w_scale_pct = 100u32;
                            let mut highlight = None;
                            let mut underline = UnderlineKind::None;
                            let mut strike = StrikeKind::None;
                            let mut em = EmKind::None;
                            let mut outline = false;
                            parse_plain_rpr(
                                g,
                                &mut sz,
                                &mut fonts,
                                &mut color,
                                &mut color_set,
                                &mut bold,
                                &mut bold_set,
                                &mut italic,
                                &mut italic_set,
                                &mut sz_set,
                                &mut fonts_set,
                                &mut caps,
                                &mut spacing_twip,
                                &mut vert_align,
                                &mut vanish,
                                &mut small_caps,
                                &mut w_scale_pct,
                                &mut highlight,
                                &mut underline,
                                &mut strike,
                                &mut em,
                                &mut outline,
                                None,
                            )?;
                            if vert_align != VertAlign::Baseline
                                || vanish
                                || small_caps
                                || w_scale_pct != 100
                                || highlight.is_some()
                                || underline != UnderlineKind::None
                                || strike != StrikeKind::None
                                || em != EmKind::None
                                || fonts.cs_on
                            {
                                return Err(unsupported());
                            }
                        }
                        "drawing" => {
                            match parse_drawing(pkg, doc_part, g, dpi)? {
                                DrawnPic::Inline {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                } => parts.push(InlinePart::Image {
                                    cx_emu,
                                    cy_emu,
                                    width_px,
                                    height_px,
                                    rgba,
                                }),
                                DrawnPic::Float(img) => {
                                    floats.push(attach_precede(img, parts, dpi)?)
                                }
                            }
                            saw_pic = true;
                        }
                        "lastRenderedPageBreak" => {}
                        _ => return Err(unsupported()),
                    }
                }
            }
            "bookmarkStart" | "bookmarkEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    if !saw_pic {
        return Err(unsupported());
    }
    Ok(())
}

fn push_inline_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    parts: &mut Vec<InlinePart>,
    floats: &mut Vec<PendingFloat>,
) -> Result<(), Error> {
    let kind = super::sdt::classify(sdt).ok_or_else(unsupported)?;
    if kind == super::sdt::SdtKind::Picture {
        return push_inline_picture_sdt(pkg, doc_part, sdt, dpi, parts, floats);
    }
    if !sdt_kind_supported(kind) {
        return Err(unsupported());
    }
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    if !sdt_content_ok(content) {
        return Err(unsupported());
    }
    let (sz, fonts, color, bold) = first_sdt_run_style(content, defaults)?;
    let text = control_display_text(sdt, kind);
    parts.push(InlinePart::Control {
        text,
        sz,
        fonts,
        color,
        bold,
        italic: false,
    });
    Ok(())
}

fn push_block_sdt(
    pkg: &Package,
    doc_part: &str,
    sdt: &Element,
    dpi: RenderDpi,
    defaults: &RunFonts,
    story: &mut Vec<StoryItem>,
    numbering: &mut NumberingState,
) -> Result<(), Error> {
    let kind = super::sdt::classify(sdt).ok_or_else(unsupported)?;
    if !sdt_kind_supported(kind) {
        return Err(unsupported());
    }
    let content = sdt.child_by_local("sdtContent").ok_or_else(unsupported)?;
    for child in content.element_children() {
        match child.local_name() {
            "p" => story.push(paragraph_kind(
                pkg,
                doc_part,
                child,
                dpi,
                defaults,
                None,
                Some(numbering),
            )?),
            "tbl" => story.push(StoryItem {
                para: StoryPara::Table(parse_plain_table(pkg, doc_part, child, dpi, defaults, 0)?),
                floats: Vec::new(),
                bookmark_names: Vec::new(),
                bookmark_texts: Vec::new(),
            }),
            "sdt" => push_block_sdt(pkg, doc_part, child, dpi, defaults, story, numbering)?,
            "bookmarkStart" | "bookmarkEnd" | "commentRangeStart" | "commentRangeEnd" => {}
            _ => return Err(unsupported()),
        }
    }
    Ok(())
}

fn push_control_chrome(page: &mut Page, left: i64, top: i64, width: i64, height: i64) {
    let b = CONTROL_BORDER_TWIP;
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: height,
        color: [248, 248, 248],
    });
    let border = [160u8, 160, 160];
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: width,
        thickness_twip: b,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top.saturating_add(height.saturating_sub(b)),
        width_twip: width,
        thickness_twip: b,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left,
        top_twip: top,
        width_twip: b,
        thickness_twip: height,
        color: border,
    });
    page.fills.push(RuleBlit {
        left_twip: left.saturating_add(width.saturating_sub(b)),
        top_twip: top,
        width_twip: b,
        thickness_twip: height,
        color: border,
    });
}
