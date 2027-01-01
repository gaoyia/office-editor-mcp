//! 把 docx 里没有可见内容的一页，或单节/多节、单段（可换行）的正文（拉丁或东亚文字，系统字体），画成 PNG。
//! PNG 画布宽高按节的 `w:pgSz`，用 Word 页图画布取整规则换成像素。绘制坐标仍按 twip×dpi/1440。
//! 磅与 EMU 也按请求 DPI 原生换算（磅×dpi/72；嵌入图 extent 为 EMU×dpi/914400 截断，与历史 96 dpi 截断一致）。
//! 不要套用 Excel 先按 96 量化再放大的行高规则。只影响本次 PNG，不改源包，也不改系统 DPI。
//! 单节或多节（nextPage / evenPage / oddPage / nextColumn 分节）拉丁或东亚文字多段（可空段、段前段后、左缩进、首行/悬挂/右缩进；空格换行，东亚按字换行）已画；字形灰度仍暂缓。
//! 不透明 `wp:inline` PNG（按 extent 缩放；extent 像素仍按 EMU×dpi/914400 截断）与表（填色 + single/nil 边、tblGrid/tblInd/trHeight、默认单元格边距、表内拉丁或东亚文字）已画。
//! default / first / even 页眉/页脚拉丁或东亚文字（按 pgMar/@header 顶距、@footer 底距到内容底，正文不位移；titlePg 首页用 first，evenAndOddHeaders 偶数页用 even，其余用 default；缺部件则空白、不回退到 default）已画。页眉页脚内图（复用正文已覆盖的 inline 缩放/整像素裁剪/8 位透明与 `a:alphaModFix` 0..=100000 比例乘 alpha（四舍五入）再 src-over，以及浮动绕排子集）与表（含文字、合并与已覆盖的表样式子集）已画。表内 inline 文图混排（复用正文已覆盖的混排、缩放、整像素裁剪与 8 位透明，行高按文字与图共同撑开；正文表与页眉页脚表共用）已画；嵌套表（最多 10 层，复用已覆盖的表能力，正文与页眉页脚表共用；11 层及以上仍 NI）已画；单元格内浮动图仍 NI。页眉 DrawingML 文字水印与图片水印（页面对齐、可按 a:xfrm/@rot 旋转，画在正文表与文字之下）已画；页眉 VML（w:pict）文字路径水印（position:absolute，按样式宽高放在页边距左上与页眉顶距，按 textpath 字号勾边，宽度超出时压进形状宽度；不发明页心居中、旋转或冲蚀填充）已画；其它 VML pict 仍 NI。正文引用标记与页面底部的脚注区（含默认分隔线）、文档末尾的尾注已画（十进制、大小写罗马数字、大小写字母与芝加哥编号按节 footnotePr/endnotePr 的 numFmt 画出；仅写在 settings 上的 numFmt 官方仍画十进制，不按 settings 发明。脚注跟引用同页，超出一页则不拆条、整页 NI）。其它编号格式、beneathText、节末尾注、跨页续排与自定义标记仍 NI。正文与表单元格内常见 Office Math（上下标、分式、根式、求和/积分、函数名、默认括号、矩阵、普通数学斜体、重音、横条、极限、方程阵列、前置上下标、斜线分式、无杠分式、幻影、边框、自定义括号、公式 box 与 groupChr）已画；其它 OMML 结构仍 NI。官方 Word 16 把省略 pos 的 m:bar 画成未移动基础字下方的下横线（与显式 pos=bot 相同）；显式 pos=top 画上横线。不把缺省画成上横线。官方 Word 16 把 limLow 画成未移动基础字下方居中的脚本级极限，把 limUpp 画成基础字上方居中的脚本级极限。不发明括号。官方 Word 16 把 eqArr 画成基础字号的多行堆叠，各行在最宽行的字框宽度上水平居中。不发明括号或对齐标记排法。官方 Word 16 把 sPre 的脚本级上下标画在未移动基础字左侧，按较宽脚本的字框右对齐并紧贴基础框；竖直位移与后置上下标相同。不发明括号。官方 Word 16 把 noBar 分式画成与有杠分式相同的上下堆叠并水平居中，但没有分数线，也不加横线左右留白；lin 分式把分子、分数斜线 U+2044 与分母排在同一基线上；skw 分式用同一斜线，分子上移、分母下移，并与斜线有少量重叠。不发明自定义括号。官方 Word 16 把缺省幻影画成可见的内部公式并保留字框；show=0 时保留字框但不画内容；zeroWid 把占用宽度视为 0。官方 Word 16 把 borderBox 画成紧贴内容墨迹、线粗与分式横线相同的四边框，隐藏的边不加线也不留那一侧的留白。自定义括号按官方排法画出：官方 Word 16 把省略 begChr/endChr 的括号画成圆括号，把省略 sepChr 的分隔符画成竖线且后面不加空格；显式逗号或分号分隔符后面跟一个空格。官方缺省 m:box 按内部公式画出，不加框。官方 Word 16 把缺省或 pos=bot 的 groupChr 画在与未移动基础字同一字框基线上，并把分组符在基础字框上居中；选用字框宽度不超过基础字的最大 Cambria Math MATH 横向上下标尺寸变体，若所有变体都更宽则保留缺省字形。pos=top 把脚本级基础字画在基础字号上括号下方，竖直位移为 MATH StretchStackBottomShiftDown。不发明比尺寸变体更大的字形拼接，也不发明 8 磅脚本字号。官方 Word 16 把缺省重音画在未移动的基础字上方（省略 chr 时用组合音调 U+0302，显式 m:chr 用该字符）；组合音调原点在整个基础框右沿，间距型音调在基础框上居中。不发明宽基础上的拉伸音调变体。官方显示的矩阵无自带括号，不发明括号。正文与表单元格内常见注音（基础字上方注音，遵循 hps/hpsRaise/hpsBaseText 与 center/left/right/distributeSpace/distributeLetter；rightVertical 把注音放在基础字右侧的字号列宽里，按字形宽度向下推进并相对基础字竖直居中，字母按顺时针 90°／GDI escapement -90 画出）已画；复杂多 run 与注音内嵌对象仍 NI。正文与表单元格内常见批注（引用标记与页边气泡中的作者、批注纯文本）已画；墨迹批注、批注内图/表/域、页眉页脚或文本框内批注、非 CommentReference/CommentText 的标记样式仍 NI。正文与表单元格内常见内容控件（纯文本/富文本/日期/下拉/组合框的已填或占位文本，以及复选框勾选状态；行内控件带浅框）已画；行内图片内容控件按已覆盖的 inline 图画出，不发明控件边框；重复节、组合、公式控件，以及旧式表单域与 ActiveX 仍 NI。块级控件展开其内容段落来画，不另画整块边框。多节文档按 nextPage 与 continuous 分节出图（各节自己的页面尺寸、边距、页眉页脚含首页/奇偶页，以及 pgNumType 页码起始值与 PAGE/w:pgNum 的 fmt（decimal|bullet|hex|罗马|字母|chicago；NUMPAGES 仍十进制）；官方 ExportAsFixedFormat 对 continuous 另起一页，不发明同一页中途改栏或改边距的排法）已画；evenPage / oddPage / nextColumn 分节按与 nextPage 相同的 typo 打包画出（不插入空白填页，也不在同一页下一栏起排；PAGE 页码在 evenPage 且名义起始为奇数时从下一偶数起，在 oddPage 且名义起始为偶数时从下一奇数起）；节末尾注仍 NI。正文与页眉页脚（含表单元格）内 PAGE、NUMPAGES 与 SECTIONPAGES 按印刷页码、文档总页数与本节页数计算；常见日期或文档属性域使用包内已保存的域结果，不现场计算“今天”。正文 PAGEREF / REF 按书签印刷页码或书签范围内文字计算（h 开关不发明超链接蓝字或下划线；缺书签或其它开关仍 NI）。正文与页眉页脚内 TOC 按包内已保存的短未换行域结果画出（默认 o/h/z/u 开关为 typo 无操作；不现场重算目录；制表符前导符、跨段结果、其它开关、表单元格内 TOC，以及 IF/TOA 等其它复杂域仍 NI）；域上非 Arabic/MERGEFORMAT 的数字格式开关仍 NI。
//! 显式行距（line/lineRule auto/exact/atLeast）与分页控制（pageBreakBefore/keepNext/keepLines/widowControl）已画。首行/悬挂/右缩进已按官方 Export 画出：首行起点为 left+firstLine 或 left-hanging（可进入页左边距，但不得为负），其余行在 left，可排宽度同时减去 right；与浮动图绕排同时出现已画；用在混排/图/表段上还不画。正文段落对齐已按官方 Export 画出 left/start/center/right：每条 typo 行在其可排宽度内独立对齐（居中为多余宽度的一半，右对齐为全部多余宽度；可与已覆盖的左/首行/悬挂/右缩进叠用）。与浮动图绕排同时出现已画。both/distribute 等仍不画。正文 run 斜体（w:i / 匹配的 iCs）已按官方 Export 用斜体字形量宽并绘制，可与加粗叠用；显式 val=0 仍为正体，i 与 iCs 冲突还不画。正文手动换行（w:br，省略 type 或 textWrapping）已按官方 Export 画出：在同一段内强制开始下一条 typo 行，行距与自动换行相同；首 typo 行仍走首行框，换行后的行走其余框，并可与已覆盖的左/右缩进和 left/start/center/right 对齐叠用。与浮动图绕排同时出现还不画。w:cr 已按与省略 type 的 w:br 相同排法画出。w:br type=page 已按官方 Export 另起一页，续行走其余框（首行缩进只作用于段内第一条 typo 行），可与已覆盖的左/首行/悬挂缩进叠用；段末 type=page 后的同节下一段从新页顶按该段自己的首 typo 行起排（不走前一段的其余框）；官方 Export 在段末分页已是本节或文档最后内容时不插入空白页；与居中/右对齐或浮动绕排同时出现还不画。w:br type=column 在单栏节（省略 cols 或 num=1）且同一段内有续行时已按与 type=page 相同排法画出。段末 type=column 后再排同节下一段，已按官方 Export 画出：另起一页，先占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span；保留行用分栏符 run 的字号，该 run 无 rPr 时为缺省 11 磅，不用前一 28 磅 run 的行距），下一段按自己的首 typo 行走该页第二条 typo 行。官方在段末 type=column 已是本节或文档最后内容时仍保留这一页（与段末 type=page 不插入空白页不同）。段首 type=page，以及单栏节中段首 type=column 且同一段内还有后续文字，已按官方 Export 画出：即使在文档开头也强制另起一页（前一页可无 typo、无墨迹），后续文字按新页第一条 typo 行、走首行缩进框，而不是段中续行的其余框。整段只有 type=page 时，先在当前页占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span），同节后续内容走下一页顶；该分页已是本节或文档最后内容时官方不另出一页。单栏节中整段只有 type=column 时，另起一页并先占一行 typo 再排后续（与段末 type=column 相同），且在已是本节或文档最后内容时仍保留这一页。等宽两栏（w:cols num=2，省略 space 或 space=720）已按官方 Export 画出：栏宽为（内容区宽 − 栏距）/ 2，栏距默认 720 twip；无分栏符时短段留在第一栏；type=column 把续行走同一页第二栏顶（续行走其余框），可与已覆盖的左/首行/悬挂缩进叠用。三栏及以上、不等宽、栏线、栏底自动流入下一栏、最后一栏的 type=column、栏内自动换行超出、与居中/右对齐或浮动绕排同时出现，还不画。正文默认制表位（w:tab）已按官方 Export 画出：省略 defaultTabStop 时以内容区左缘起每 420 twip 一档，显式 defaultTabStop 按其值分档；tab 跳到严格大于当前 typo 终点的下一档，可与已覆盖的左/首行/悬挂缩进叠用。与居中/右对齐、右缩进、自动换行超出、浮动绕排、自定义 w:tabs，或与手动换行/分页同时出现，还不画。缩放图已按 extent 绘制。段内 inline 文图混排（图占位，文字按剩余行宽换行）已画。wp:anchor 浮动图（square / topAndBottom；无多边形的 tight/through 按 square；wrapNone 按 behindDoc）已画。positionH relativeFrom=character 已按官方 Export 以锚定点排出：左/偏移落在前文最后一个字符的字框原点（无前文则在行首），中/右把图的中/右缘对齐该点。前文先按正文宽度自排（不含本浮动图绕排），再取最后一行最后一个字符的字框原点，然后把图放到该点；文字再绕图，不迭代原点。无缩进的默认 Latin 已画；仅 left 缩进（无 firstLine/hanging/右缩进）的 character 锚定已按官方把图与正文一起平移；非左对齐、wordWrap=off、firstLine/hanging、右缩进、非缺省字号、以及 positionV relativeFrom=line 落到第二行及以后，还不画。positionV relativeFrom=line 已按官方 typo 行高在前文能落入首行时画出顶/中/底（square 等绕排不把图送到段首之上，wrapNone 允许）；锚定落到第二行及以后还不画。带绕排多边形的 tight/through 已按官方 21600 坐标系画出：多边形缩放到图框，按 typo 行带取轮廓后再与图框并集并加上 dist（多边形不能把排斥区收到图框以内；21600 满框矩形与 square 相同）。已测凸包与 L 形上 tight 与 through 画法相同，不发明二者差异。坐标超出 0..21600 仍不画。positionV 相对段落的居中/底对齐已按官方 Export 与顶对齐同位置画出，不发明按段高下移。水平/垂直合并（gridSpan/vMerge/hMerge）与表样式中可落地的常见部分（wholeTable 与 first/last 行或列、行列 banding 对单色填充、single 边框与文字加粗/字号/颜色的影响）已画；hMerge（restart/continue，省略 val 视为 continue）已按官方 Export 画出：继续格不单独占列（若某列全是 continue 则去掉该列宽），锚格填色与文字铺满合并框，继续格的填色与文字不画。显式格级 tcBorders 的 single/nil 正交四边（sz 2/4/8）已按官方画出：未点名的边继承表边，共享边在任一侧为开时画，格上 nil 只关掉自己那一侧，不能单独打掉邻居或表内框仍开的线。带 themeColor 的表样式、非 single 边框、表样式条件单元格边框仍不画。表内 layoutInCell 的 square 浮动图（相对 margin 左上对齐，按单元格内已覆盖的 inline 图位置画出，行高计入图高与原空段行框，不发明页边距定位或格子里文字绕排）已画；其它表内浮动图仍 NI。
//! 文字走已有 `Face`：Windows 上按系统字体名打开 GDI+ `AntiAliasGridFit`；非 Windows 先找系统字体，找不到再回退江城黑体子集。
//! 字形灰度按 C25 第 0 段暂缓，不把灰阶差算成整页通过，也不借用幻灯片文字的布局近似许可。
#![allow(unused_imports)]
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

mod borders_controls;
mod draw_host;
/// Calibri 单倍行距倍数：本机 calibri.ttf 的 hhea / OS/2 typo / win 行框之和均为 **2500**，
/// unitsPerEm = **2048**（字体指标，非样本拟合）。
/// 半磅字号 sz 下行高 twip = sz * 20/2 * 2500 / 2048 = sz * 25000 / 2048。
/// LINE_NUM = 默认 11 磅（sz=22）空段分页分子：22 * 25000。
mod export_layout;
mod floats_images;
mod frames_text;
mod notes_fields;
mod story_build;
mod tables_styles;
mod wrap_indent;

#[allow(unused_imports)]
use borders_controls::*;
#[allow(unused_imports)]
use draw_host::*;
#[allow(unused_imports)]
use export_layout::*;
#[allow(unused_imports)]
use floats_images::*;
#[allow(unused_imports)]
use frames_text::*;
#[allow(unused_imports)]
use notes_fields::*;
#[allow(unused_imports)]
use story_build::*;
#[allow(unused_imports)]
use tables_styles::*;
#[allow(unused_imports)]
use wrap_indent::*;

pub use export_layout::{export_page_image, export_page_image_at};
