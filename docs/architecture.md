# 架构

状态：xlsx、docx、pptx 第一期已实现，并已通过 Microsoft Office 16.0 人工打开。验收只认官方 Office，不再要求 WPS。
日期：2026-10-30

## 产品形态

产品名是 `ooxp`，全称 Office Open XML Patch。一个 Rust 库，外加一个命令行工具。库只认领域 JSON。命令行把 stdin 或文件里的领域 JSON 交给库，再把结果写到 stdout 或磁盘。

命令行另有 `ooxp mcp`。它从标准输入读 JSON-RPC，把十二个动作登记成工具。十二个动作是 `inspect`、`create`、`apply`、`exportMedia`、`exportChartData`、`exportChartImage`、`exportSparklineImage`、`exportSheetImage`、`exportSlideImage`、`exportPageImage`、`layoutCheck`、`help`。
参数有两种形状：直接写领域 JSON，或只写 `requestPath` 指向一份领域 JSON 文件。命令行读完文件后，交给库的仍是领域 JSON。库不解析这一层信封。

不许为了信封去改领域 JSON。`requestPath` 不是领域字段。也不许把动作拆扁成一套 MCP 专用字段。

对齐 Transitional OOXML，也就是 Office 默认存出来的那种包。
ECMA-376 示例里常见的 Strict 命名空间（`http://purl.oclc.org/ooxml/...`）只作对照，create 不按 Strict 生成。
根关系里 `officeDocument` 的类型，或主部件根元素的命名空间，以 `http://purl.oclc.org/ooxml/` 开头，就是 Strict 包。
inspect、exportMedia、exportChartData、exportChartImage、exportSparklineImage、exportSheetImage、exportSlideImage、exportPageImage 只读，照常执行。
apply 在执行第一条 op 之前拒绝，报 `NotImplemented`，不写文件。
请先用 Office 另存为 Transitional。本程序不实现 Strict 写入。

## 三个动作

这三个动作是整套设计的地基，实现时不许改语义。

| 动作 | 真源 | 做什么 |
| --- | --- | --- |
| `inspect` | 已有 ZIP 包里的 XML | 返回带稳定 id 的精简 JSON 树，按调用方给的范围截断 |
| `apply` | 已有 ZIP 包里的 XML | 按 id 打补丁，只改目标节点，其余部件按原字节写回 |
| `create` | 领域 JSON | 从 JSON 生成一份新的完整包。这是唯一允许整包生成的动作 |

禁止把 inspect 树当成完整文档模型，改完之后整包重新生成。apply 的入参只能是操作列表，不能是整棵树。

本工具不支持预览。xlsx 的簇状柱形图、簇状条形图、普通折线图、带标记的散点图、普通面积图和普通饼图可以按 `exportChartImage` 写成 PNG。xlsx 的折线、非负柱形和盈亏迷你图可以按 `exportSparklineImage` 写成 PNG，合法日期轴按日期比例定位。xlsx 的已用区域可以按 `exportSheetImage` 写成 PNG。pptx 可以按 `exportSlideImage` 把页底、PNG（可按 xfrm 旋转或水平/垂直翻转；视频或音频的海报 PNG 同样画，含 1x1 海报放大），以及 JPEG、GIF、BMP、TIFF、WebP（各平台，GIF 只取第一帧），以及 Windows 上的 EMF 和 WMF、不透明的两种纯色预设图案填充、形状和图片上可解析的外阴影（偏移、模糊、颜色、不透明度和缩放或倾斜）、常见发光、常见垂直映像（含缩放或倾斜）、常见柔化边缘、常见内阴影和预设阴影（含缩放或倾斜的预设，以及它们与外阴影的简单组合；接近 Office，残差不自动标通过）、直线、折线和弯曲连接符上已覆盖的效果同样会画、连接符上的形状填充会忽略、连接符线条上的两停点线性渐变、正交正面相机下的顶棱台和常见挤出侧壁、可见的底棱台、透视挤出锥体、常见三维材质、连接符挤出或正面棱台、带预览图的 OLE 对象、InkML 墨迹、SmartArt 图示、SmartArt 的 drawing 缓存、带常见描边和正文的组织图或循环图、矩形、圆角矩形和椭圆（可按 xfrm 绕框中心旋转，并支持水平/垂直翻转）、常见多边形预设（三角形、菱形、箭头、星形等）、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见标注、常见装饰或立体预设（心形、罐头、立方体、笑脸、云、波浪、折角、条纹箭头、弯曲箭头、牌匾、泪滴、禁止吸烟、太阳、月亮、棱台、图文框、缎带、双波浪、云形标注），以及按官方路径定义画出的常见圆环箭头（左、右、左右）、U 形或弯曲箭头、括号和大括号、弦形和楔形、其余星形、数学运算符、其余常见流程图预设、卷轴和缎带、动作按钮、齿轮、印章、选项卡形、漏斗和图表标记等、以及较简单的自定义路径（move/line/cubic/quad/arc/close，可带公式）、两色直线渐变、水平或垂直的直线以及折线或弯曲连接符（可带常见虚线、线端箭头、圆头或方头、常见复合线和其它宽度），以及矩形、椭圆等形状描边和表格显式边框上的常见复合线（平行轨按折线尖角偏移，直角边保持轴对齐，形状闭合描边转角按尖角相接；椭圆按同心环出图；四边同款的表格复合线按独立边交叉出图，转角留出方形空隙），直线形状上的常见线端箭头（triangle / stealth 为填充、尖端落在几何端点；arrow 为圆头空心燕尾；oval / diamond 以端点为中心并向外伸出；闭合形状上的 headEnd/tailEnd 官方不画，库也不发明）、形状文字、文本框里已覆盖的 buChar 项目符号、非负 rPr 字符间距、cap=small 小体大写、非零 rPr baseline 上标/下标与无 run rPr 时的 pPr defRPr 及 lstStyle lvl1pPr defRPr，以及把这些 defRPr 的缺 sz/solidFill/latin/cap/baseline/spc/b/i 补进部分 run rPr、簇状或堆积（含百分比堆积）柱形图和条形图、普通或堆积折线图、带标记的散点图、普通或堆积（含百分比堆积）面积图、普通饼图、圆环图、带标记雷达图、气泡图、高低收盘股价图、三系列曲面图、复合饼图和纯色单元格的表写成图。多停点直线渐变画在矩形、圆角矩形、椭圆和已列出的预设形状上（这些形状均可旋转或翻转）；停点可用 hsl，并应用常见亮度或着色变换，也可以带 `alpha`。

PowerPoint 图片填充、描边及跳过对象的具体边界见[出图契约](json-contract.md#exportslideimage)。

docx 可以按 `exportPageImage` 把单节或多节空页、拉丁或东亚文字多段、显式行距与分页控制、按 extent 缩放的 inline PNG（整像素 srcRect 裁剪与 8 位透明）、wp:anchor 浮动图（square / topAndBottom；无多边形的 tight/through 按 square；wrapNone 按 behindDoc）、段内 inline 文图混排、表（含表内拉丁或东亚文字、表内 inline 文图混排、水平/垂直合并与可落地的表样式（含 themeFill 纯色，不含 themeFillTint / themeFillShade）、最多 8 层的嵌套表）和 default / first / even 页眉/页脚拉丁或东亚文字、页眉页脚内图/表、以及正文与页眉页脚内常见简单域、页眉 DrawingML 文字与图片水印（页面对齐、可按 xfrm 旋转；VML 水印除外），以及十进制脚注（页底、含默认分隔线）和文末尾注，以及常见公式（上下标、分式、根式、求和/积分），以及正文与表单元格内常见注音（基础字上注音、注音字号与位置），以及正文与表单元格内常见批注（引用标记与页边气泡）和常见内容控件（边框与已填或占位文本、复选框、简单下拉显示值），以及多节 nextPage 出图（各节尺寸、边距、页眉页脚与页码起始）写成 PNG。能认出的对象尽量画出；对不上像素时仍交出可见内容，不把像素写回包。像素不进 inspect。库不调用 Office 或 WPS。要查看画出来的结果时，调用方可以选用上面这些内置导出，也可以在机器上有 Office 或 WPS 时自己导出后再查看：

- Word、Excel，以及 WPS 的 `kwps`、`ket`，用 `ExportAsFixedFormat` 写成 PDF
- PowerPoint 和 WPS 的 `kwpp`，用幻灯片的 `Export` 写成 PNG
- 需要配图或版式、而文档里还没有合适的图时，可以自己绘制 SVG，也可以加载合适的设计技能来辅助。SVG 要进文档时仍按各格式的插图写入，不把 SVG 当作出图结果

怎么查到这句话，见 [json-contract.md](json-contract.md) 的 `help`。

xlsx 另有只读动作 `exportMedia`：按图 id 把媒体部件原字节写到本地。
xlsx 的 `exportMedia` 认工作表图、页眉页脚图、OLE、3D 模型与工作表墨迹。图写出 `/xl/media/…`，OLE 写出 `/xl/embeddings/…`，3D 写出 GLB，墨迹写出 `/xl/ink/…`。
pptx 的 `exportMedia` 认幻灯片图、备注图、批注内图、母版 / 版式图、视频、音频、OLE 与 3D。图、视频和音频写出 `/ppt/media/…`，OLE 写出 `/ppt/embeddings/…`，3D 写出 GLB。
docx 的 `exportMedia` 认图、OLE、墨迹画布、3D 与嵌入字体。图写出 `/word/media/…`，OLE 写出 embeddings，墨迹写出 `/word/ink/…`，3D 写出 GLB，`font:{n}` 写出 `/word/fonts/…`。
docx 与 pptx 另有 `exportChartData`：按图表 id 把 embedding 工作簿原字节写到本地。它们不改上述三个动作的语义，也不把字节塞进 inspect 树。
xlsx 对 `exportChartData` 仍报 `InvalidField`（图表数据就在本工作簿单元格里）。
xlsx 另有 `exportChartImage`：按图表 id 把簇状柱形图、簇状条形图、普通折线图、带标记的散点图、普通面积图或普通饼图画成 PNG。不改包，像素不进 inspect。docx 与 pptx 报 `InvalidField`。
xlsx 另有 `exportSparklineImage`：按迷你图组 id 把一条折线、非负柱形或盈亏（stacked）画成 PNG。不改包，像素不进 inspect。docx 与 pptx 报 `InvalidField`。
xlsx 另有 `exportSheetImage`：按工作表 id 把已用区域画成 PNG。不改包，像素不进 inspect。docx 与 pptx 报 `InvalidField`。
pptx 另有 `exportSlideImage`：按幻灯片 id 把页底、PNG（可按 xfrm 旋转或水平/垂直翻转；视频或音频的海报 PNG 同样画，含 1x1 海报放大），以及 JPEG、GIF、BMP、TIFF、WebP（各平台，GIF 只取第一帧），以及 Windows 上的 EMF 和 WMF、不透明的两种纯色预设图案填充、形状和图片上可解析的外阴影（偏移、模糊、颜色、不透明度和缩放或倾斜）、常见发光、常见垂直映像（含缩放或倾斜）、常见柔化边缘、常见内阴影和预设阴影（含缩放或倾斜的预设，以及它们与外阴影的简单组合；接近 Office，残差不自动标通过）、直线、折线和弯曲连接符上已覆盖的效果同样会画、连接符上的形状填充会忽略、连接符线条上的两停点线性渐变、正交正面相机下的顶棱台和常见挤出侧壁、可见的底棱台、透视挤出锥体、常见三维材质、连接符挤出或正面棱台、带预览图的 OLE 对象、InkML 墨迹、SmartArt 图示、SmartArt 的 drawing 缓存、带常见描边和正文的组织图或循环图、矩形、圆角矩形和椭圆（可按 xfrm 绕框中心旋转，并支持水平/垂直翻转）、常见多边形预设（三角形、菱形、箭头、星形等）、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见标注、常见装饰或立体预设（心形、罐头、立方体、笑脸、云、波浪、折角、条纹箭头、弯曲箭头、牌匾、泪滴、禁止吸烟、太阳、月亮、棱台、图文框、缎带、双波浪、云形标注），以及按官方路径定义画出的常见圆环箭头（左、右、左右）、U 形或弯曲箭头、括号和大括号、弦形和楔形、其余星形、数学运算符、其余常见流程图预设、卷轴和缎带、动作按钮、齿轮、印章、选项卡形、漏斗和图表标记等、以及较简单的自定义路径（move/line/cubic/quad/arc/close，可带公式）、两色直线渐变、水平或垂直的直线、形状文字、文本框里已覆盖的 buChar 项目符号、非负 rPr 字符间距、cap=small 小体大写、非零 rPr baseline 上标/下标与无 run rPr 时的 pPr defRPr 及 lstStyle lvl1pPr defRPr，以及把这些 defRPr 的缺 sz/solidFill/latin/cap/baseline/spc/b/i 补进部分 run rPr、簇状或堆积（含百分比堆积）柱形图和条形图、普通或堆积折线图、带标记的散点图、普通或堆积（含百分比堆积）面积图、普通饼图、圆环图、带标记雷达图、气泡图、高低收盘股价图、三系列曲面图、复合饼图和纯色单元格的表（含横向或纵向合并）写成图。不改包，像素不进 inspect。xlsx 与 docx 报 `InvalidField`。
多停点直线渐变画在矩形、圆角矩形、椭圆和已列出的预设形状上（这些形状均可旋转或翻转）；停点可用 hsl，并应用常见亮度或着色变换，也可以带 `alpha`。

形状上的 `blipFill` 可在矩形、圆角矩形和椭圆以及已覆盖的预设形状上拉伸、平铺或按 `fillRect` 内缩，旋转或翻转后仍可绘制。
未旋转矩形上的渐变或图片填充可带简单实线描边。图片也可以缩小或单轴缩放。
旋转内缩等仍有像素差的变体不算逐像素验收通过。
未知的 `spTree` 子节点和无法解码的图片会跳过；其它绘制错误可能使整页失败。
具体边界见[出图契约](json-contract.md#exportslideimage)。

写成 `a:br` 的换行也会预览出来。形状或表格文字按布局近似排（Windows 单元格基线、默认 1.2 倍行距）；rPr i=1 按已有单元格斜体字出图，rPr cap=all 按大写出图，短段未换行的 18 磅文本框上 cap=small 按已大写 18 磅与小写改大写 14.4 磅（同一 18 磅 typo 基线）出图，非零 rPr baseline（已测 |val| 1000–50000）按 12 磅字形加 typo 竖直偏移出图，run 未写 rPr 时 pPr defRPr 或 lstStyle lvl1pPr defRPr 按与同属性 rPr 相同的 typo 出图，部分 run rPr 缺 sz、solidFill、latin、cap、baseline、spc、b 或 i 时从同一 defRPr 补 typo，a:fld 按其中已有 a:t 出图，不透明 solidFill 按已有配色（含 schemeClr、prstClr 与亮度变换）出图，段前段后 spcPts 与 pPr marL/indent 按已有排版偏移出图，表格单元格显式正交实线边框按已有描边色出图，已知 prstDash 虚线和对角线 lnTlToBr / lnBlToTr 同样出图；未知虚线省略，表格单元格线性渐变按已有渐变出图，半透明纯色按已有叠色出图；Medium Style 2 的 firstCol、lastRow、lastCol 按主题色出图，仅 bandCol（无 bandRow）按已有 60%/80% 列带出图；cNvPr hidden=1 的对象不出图；bodyPr wrap=none 按单行溢出而不折行；文字半透明 solidFill 按覆盖率叠色出图；Medium Style 2 的 lastRow 顶边按已有表头底边白条出图，firstCol、lastRow、lastCol 主题色格子在未写 run 填色时按已有表头浅色加粗文字出图；Medium Style 2 的 Accent 2–6 与无强调色（dk1）按同一已有路径用对应主题色出图；Medium Style 1 家族按主题槽本色表头与 80%/白带出图（不画 Medium Style 2 白条）。Windows 上未组合、未旋转、未翻转且无合并时，默认网格按实际绘制画布分轴把 EMU 累计格线换成主题槽色 1 磅平头线，只画内横线和外框；lastRow 顶边改画两条 4／3 磅实条。已验证的纯色底无字单表在需要时先画中间画布再整页取样。其它情况回退到已有 2 像素、50% source-over 网格（颜色为主题槽；只画外框和横向内线，不画竖向内线；lastRow 顶边的 1 像素双线替换该处横向内线）；Medium Style 4 家族按 80% 表头与 60%/80% 正文带出图（firstRow 关闭时带从第 0 行起算，bandRow 关闭时各行都是 80%，仅 bandCol 无 bandRow 时列带同样是 60%/80%；bandCol 与 bandRow 同时打开时按带1 行或列的 OR 出图，不发明第三种混色），Windows 上未组合、未旋转或翻转时默认网格按实际画布分轴把 EMU 累计格线换成 1 磅主题色平头线，其它情况回退到这条 2 像素、50% 路径（外框与横竖内线都画）；Medium Style 2 在已有表头底边和 lastRow 顶边白条之外，同样复用这条 2 像素路径，颜色为 lt1/白，外框和横竖内线都画；内置 No Style, Table Grid 仍走已有默认灰边；Light Style 1 家族在 firstRow+bandRow 下按 20% 主题槽叠色正文带出图（表头不填色；同时打开 bandCol 时按带1 行或列的 OR 叠色），网格复用已有 2 像素、50% 路径但只画上下外框横线和表头底边横线，打开 lastRow 时末行顶边也走同一条 2 像素 50% 横线、字为加粗黑字；Light Style 2 家族在 firstRow+bandRow 下按主题槽本色表头出图（正文不填色），网格同样复用 2 像素、50% 路径但只画外框和全部横线，打开 lastRow 时末行顶边按已有 Medium Style 1 的双线出图（颜色为表头同一主题槽本色）、字为加粗黑字，表头用白色字；Light Style 3 家族填色与 Light Style 1 相同，网格画完整横竖线，并在表头底边加 2 像素主题槽本色实条，打开 lastRow 时末行顶边按已有 Medium Style 1 的双线出图（颜色为表头同一主题槽本色）、字为加粗黑字；Medium Style 3 家族在 firstRow+bandRow 下按主题槽本色表头、固定 dk1 80%/白正文带和 2 像素实心 dk1 上下框与表头底边出图，同时打开 bandCol 时按带1 行或列的 OR 填色，打开 lastRow 时末行仍白并加固定 dk1 双线、字为加粗黑字，打开 firstCol 或 lastCol 时正文侧列改为主题槽本色并用加粗白字，表头用白色字，同时打开侧列与 lastRow 时末行交格仍走 lastRow 白底和加粗黑字；Dark Style 1 家族在 firstRow+bandRow 下按 dk1 表头出图，底样式正文带为 60%/80% tint，Accent 变体正文带为向黑 40% shade 与 accent 本色，同时打开 bandCol 时按带1 行或列的 OR 填色，打开 firstCol 或 lastCol 时正文侧列改为 40% tint 或 shade 并加内侧 2 像素实心白条，打开 lastRow 时末行改为 40% tint 或 60% shade 并在顶边加 2 像素实心白条，同时打开侧列（firstCol 或 lastCol）与 lastRow 时末行填色仍走 lastRow、内侧白条只画到末行顶边，表头加粗白字、正文白字、末行加粗白字；Dark Style 2 按 dk1 或双槽 Accent 表头与 60%/80% 正文带出图，bandCol 与 bandRow 同时打开时按带1 行或列的 OR 出图，打开 lastRow 时末行顶边加固定 dk1 双线；未写 a:ln 或写成空 a:ln（没有 noFill 或显式填色）时，p:style 的 lnRef 按主题 lnStyleLst 线宽和 lnRef 上已有配色出图。形状上已知 prstDash 虚线按已有折线虚线路出图。未写 spPr 填充且没有 noFill 时，p:style 的 fillRef 若指向主题 fillStyleLst 里纯色 phClr，按 fillRef 上已有配色出图；椭圆、圆角矩形和已列出的预设形状同样按这条纯色 fillRef 出图；未写 run 填色时，fontRef 上已有配色作为缺省字色出图。未写 spPr 填充且没有 noFill 时，p:sp 的 useBgFill 按已画好的页底在该形状覆盖处取样出图（可打穿中间图层，含非直角旋转的矩形、椭圆和圆角矩形；直角旋转的矩形与已列出的预设形状仍走同一取样；显式 solidFill 或 noFill 优先，useBgFill 优先于 fillRef）。不保证与 PowerPoint 16.0 的字形灰阶逐像素一致，细节见 [json-contract.md](json-contract.md)。

docx 另有 `exportPageImage`：按页 id 把单节或多节空页、拉丁或东亚文字多段、显式行距与分页控制、按 extent 缩放的 inline PNG（整像素 srcRect 裁剪与 8 位透明）、wp:anchor 浮动图（square / topAndBottom；无多边形的 tight/through 按 square；wrapNone 按 behindDoc）、段内 inline 文图混排、表（含表内拉丁或东亚文字、表内 inline 文图混排、水平/垂直合并与可落地的表样式、最多 8 层的嵌套表）和 default / first / even 页眉/页脚拉丁或东亚文字、页眉页脚内图/表、以及正文与页眉页脚内常见简单域、页眉 DrawingML 文字与图片水印（页面对齐、可按 xfrm 旋转；VML 水印除外），以及十进制脚注（页底、含默认分隔线）和文末尾注，以及常见公式（上下标、分式、根式、求和/积分），以及正文与表单元格内常见注音（基础字上注音、注音字号与位置），以及正文与表单元格内常见批注（引用标记与页边气泡）和常见内容控件（边框与已填或占位文本、复选框、简单下拉显示值），以及多节 nextPage 出图（各节尺寸、边距、页眉页脚与页码起始）（`pgMar/@header` 顶距、`@footer` 底距到内容底，正文原点不位移；`titlePg` 首页用 first，`evenAndOddHeaders` 偶数页用 even，其余用 default；缺部件则空白、不回退到 default）写成 PNG。不改包，像素不进 inspect。能认出的对象尽量画出。画布超限或包损坏仍可报错。xlsx 与 pptx 报 `InvalidField`。

PowerPoint 59.17 另有一条 Windows 原生网格路径：纯色页底上的合规无字单表使用 1 磅平头笔；需要中间画布时，先画页底和网格，再整页取样。
上文所述 Table Grid 的默认灰边是这条路径未覆盖时的回退。具体边界和主题取色见 [PowerPoint 出图契约](json-contract.md)。

这五种出图都可以写可选整数 `dpi`（24 到 600）。省略时按 96。`exportSheetImage` 还可以写可选整数 `tilePx`（1 到 4096）。`exportPageImage` 还可以写可选布尔 `includeSupported`。

## 只读检查与试运行

`layoutCheck` 是第七个动作，只读几何。它按 `path` 打开包，读每页形状的包围盒，返回越界、重叠与文字溢出估算。
不写文件、不生成图片、不调用 Office、不按新画布重排。它不进 `opc` 的写回路径，也不改 `inspect` / `apply` / `create` 的语义。
本期只对 pptx 实现，xlsx / docx 报 `InvalidField`。

`apply` 的 `dryRun` 是可选布尔字段。设为 `true` 时，各条 op 仍按顺序在内存树上执行，但不调 `save_to_vec`，也不调 `write_atomic`。
成功时返回本批标脏的部件名，不写任何文件。任一 op 失败仍按现有路径提前返回，内存树丢弃，源包不变。
现有实现已经是全批原子，不新增事务或回滚类型。

## 模块

库和命令行是两个 crate。浏览器演示另有 `ooxp-wasm`，只包门口，不增加动作。xlsx、docx、pptx 已落地。信封解析在 `json`，按 `format` 分发在 `dispatch`，每种格式自己解析自己的 `scope` 与 `ops`。

```text
crates/ooxp/                 库
  error/                     错误身份、错误码、按语言渲染
    messages/                en.rs、zh_cn.rs；每种语言一个穷尽 match
  opc/                       ZIP、内容类型、关系、按路径读写部件
  xml.rs                     元素树
  json.rs                    领域 JSON 信封
  op_fields.rs               各格式 request 共用的字段读取
  dispatch.rs                按 format 分发
  help.rs                    help 动作
  host_env.rs                时间、进程号、随机数
  host_files.rs              用户文件字节
  props/                     core / app / custom
  password.rs                保护口令哈希
  theme/                     DrawingML theme 的解析、inspect 与补丁
  chart/                     c:chart 与 chartex
  smartart/                  图示数据与四件套
  ole.rs                     嵌入对象分类与包装
  model3d.rs                 GLB 与 am3d
  image.rs                   EMF / WMF / TIFF，以及 PNG / JPEG / GIF / BMP 尺寸
  ink.rs                     InkML 校验、常量和写媒体
  svg.rs                     SVG 扩展
  drawing_text.rs            DrawingML 文本格式
  drawing_math.rs            a14 公式框
  drawing_geom.rs            预设几何名单
  shape_runs.rs              形状可见文字的切分
  text_span.rs               在可见文字里定位
  xlsx/                      工作簿
  docx/                      文档
  pptx/                      演示文稿
crates/ooxp-cli/             命令行，只依赖 ooxp
crates/ooxp-wasm/            浏览器绑定，只调用 run_bytes
demo/web/                    临时演示页
```

每个名字都是 `crates/ooxp/src` 下的文件或目录。`json` 与 `dispatch` 是单文件，不是目录。

- `error` 管错误身份、错误码和中英文文案。各模块可以调用它。它不反向依赖 `json`、`opc` 或任何格式模块。
- `opc` 管 ZIP、`[Content_Types].xml` 和各级 `.rels`。格式模块、`props`、`ole` 通过它读写部件。
- `xml` 管元素树的解析、遍历、写回和堆上释放，以及真假属性的两种读法。改 XML 的模块调用它。它不依赖格式模块。
- `json` 管领域信封，并记下每个动作允许哪些字段。`dispatch`、`help` 和各格式的 `request/` 调用它。它不依赖格式模块。
- `op_fields` 读取各格式 request 里相同的字段：布尔、id、文件名、EMU、颜色和未知字段。格式的 `request/` 调用它。它只依赖 `error`，不依赖任何格式模块。
- `dispatch` 是库门口。命令行调用 `run` / `run_bytes`。它按信封字段表拒绝未知字段，再按格式分发。它调用 `json`、`help`、`host_env`、`host_files` 和各格式模块。
- `help` 从拼好的 schema 里查动作和操作，一次一层。只有 `dispatch` 的 help 动作调用它。
- `host_env` 提供时间、进程号和随机数，并生成 GUID 和批注的时间字符串。`dispatch` 在本机 `run` 里装入系统实现。需要这些值的模块调用它。
- `host_files` 按路径提供用户文件字节。`dispatch` 装入读取回调。插图、OLE、媒体、xlsx 外部引用求值等模块调用它。
- `props` 管 core / app / custom。三种格式调用它。它可以调用 `opc` 与 `json`，不依赖格式模块。
- `password` 算保护口令哈希，不破解密码。xlsx、docx、pptx 的保护模块调用它。
- `theme` 负责主题 op 的字段解析、inspect 与 XML 补丁。格式模块只交给它 theme 部件名、themeOverride 部件名和宿主 id 的写法。三种格式的主题模块调用它。它不把 `phClr` 或 `schemeClr` 展开成 RGB。
- `chart` 管 `c:chart` 与 chartex，图表 op 的字段体也在这里。它可以调用 `xlsx` 读写 embedding。xlsx、docx、pptx 调用它。pptx 不直接引用 `xlsx` 或 `docx`。
- `smartart` 管图示数据和四件套，不含宿主 graphicFrame。三种格式的 SmartArt 模块调用它。
- `ole` 做嵌入对象分类和 Package 包装，不执行 OLE 服务器。它可以调用 `opc`。三种格式调用它，彼此不引用。
- `model3d` 认 GLB，读写 `am3d` 的相机、旋转和光源，并写出 GLB 与后备图。三种格式的 3D 模块调用它。媒体目录由调用方传入。
- `image` 认 EMF、WMF、TIFF，以及 PNG、JPEG、GIF、BMP 的尺寸，并把调用方给的图读成 `ImageFile`。认图的格式模块调用它。SVG 由 `svg` 认，`image` 只放 PNG 占位，原件放进 `ImageFile.svg`。
- `ink` 放 InkML 常量、校验和写媒体。AlternateContent 外壳留在各格式。三种格式的墨迹模块调用它。
- `svg` 管 Office 2016 的 SVG 扩展。xlsx、docx、pptx 调用它。
- `drawing_text` 读写 `a:rPr`、`a:pPr`、`a:bodyPr`。xlsx、pptx 的形状和表，以及 `shape_runs` 调用它。
- `drawing_math` 判定 `a14:m`，拼接公式可见文字，并按 id 找到公式框。xlsx 和 pptx 的公式框调用它。docx 公式走自己的 OMML。
- `drawing_geom` 只放三种格式都认的预设几何名单。形状名单不含连接线。连接线名单含 `line`。三种格式的形状和连接线解析调用它。
- `shape_runs` 计划形状可见文字怎么切。它调用 `drawing_text` 和 `text_span`。pptx 的形状写入调用它。
- `text_span` 在一段可见文字里按原文定位。`shape_runs` 和 docx 段落调用它。
- `xlsx`、`docx`、`pptx` 做各自的 inspect、apply、create。它们调用 `opc`、`json`、`xml`、`props`，以及上面这些共享模块。
- 命令行只依赖库的门面。禁止格式模块绕过 `opc` 直接改 ZIP。`SetCellOp`、工作表 `scope`、`setParaText` 放在对应格式模块里。

库门口是 `run_bytes`。

- 调用方交出领域 JSON、已经读好的包字节，以及 JSON 里 `file`、`sound` 指向的文件字节。外部工作簿也按解析后的路径放进同一张文件表。`help` 和 `create` 不需要包。
- 库返回树，或返回要落盘的字节。它不打开 Office 文件，也不按路径去读图片、音视频、OLE、墨迹、3D 模型、嵌入字体或外部工作簿。
- 随机数、当前时间和进程号由调用方传入。本机的 `run` 每次仍问系统，所以拼出来的 id 和以前一样。
- 没有传入时，本机编译用系统的这三项。`wasm32` 上没有系统来源。
- 本机命令行和测试走 `run`。`run` 先把包和用户文件读进内存，再调用 `run_bytes`，最后把结果写回磁盘。`run` 不编进 `wasm32`。
- 领域 JSON 的字段不变。路径仍由本机这一层解释。

这些装入是线程局部的。

- 同一线程嵌套另一次调用时，内层压在外层上面，结束时只弹自己的一层。
- 栈空时与没有装入相同：没有读取回调就读不到用户文件，时间和随机数走系统。
- `wasm32` 上库不自己读磁盘。
- 浏览器演示的绑定在 `crates/ooxp-wasm`，页面在 `demo/web`。页面按格式列出创建和修改示例，把字节交给 `run_bytes`，并装入时间和随机数。结果只写入授权目录，并标出这次新增或改过的文件。浏览器没有目录选择接口时，页面提示更换浏览器。细节见 [wasm-demo.md](wasm-demo.md)。它不增加领域 JSON 的动作。

每种格式的 `scope` 与 `ops` 解析放在该格式的 `request/` 目录。
`parse_scope` 与 `parse_ops` 仍是入口；类型和解析函数按领域拆到子文件。
对外仍从 `request` 再导出，apply / inspect / create 继续写 `use super::request::…`，路径不变。

`apply.rs` 只打开包、按 op 分发、写回脏部件。
某个对象已经有模块时，这个 op 的函数体放在那个模块。
多个对象都要用的部件装载留在 `apply.rs`，不在每个模块各抄一份。docx 已按此拆开。
xlsx 的单元格、公式和 `sheetData` 读写在 `xlsx/cell.rs`。排序颜色编进样式表的那段在 `xlsx/view.rs`。
pptx 的每个 op 在对象模块里做完。`apply.rs` 只分发，并留下大家共用的宿主装载。
docx 的 create 字段解析在 `request/` 里按领域拆开，和 apply 的解析放在一起。`create.rs` 只拼骨架并复用已有 apply。骨架 XML 在 `create_xml.rs`。
xlsx 的 create 也按这个拆：字段解析在 `request/`，骨架 XML 在 `create_xml.rs`。
xlsx 切片器在 `slicer/` 目录。drawing 框、视图属性和缓存命名共用。表格切片器、透视切片器和时间线各一份。
pptx 的 create 也按这个拆：字段解析在 `request/`，骨架 XML 在 `create_xml.rs`。

### opc

把 `.docx`、`.xlsx`、`.pptx` 都当成 OPC 包。负责打开、列出部件、按路径读字节、标记脏部件、保存。
保存时没改过的部件保持原来的压缩方法和未压缩字节，不重排 ZIP 中央目录里未改条目的相对顺序，也不去美化无关 XML。细节见 [opc.md](opc.md)。

### 元素树

元素树不设层数上限。解析、遍历、写回和按子元素查找都用堆上的栈。

释放也走堆上的栈，不靠 Rust 默认的递归析构。`Element` 和 `Document` 的 `Drop` 都把子节点收到堆上的栈再拆。要拿走 `children`，用 `take_children`，不能直接移出字段。`Document` 的 `Drop` 和 `take_root` 用 `mem::replace` 换出根，没有 `unsafe`。

只在一次调用的内存里挂在元素上的属性，名字以 `ooxp:` 开头，写回时丢掉，不进文件。
一个族在 apply 开始、第一次装载部件时按文档顺序编号一次，属性名是 `ooxp:pin` 或 `ooxp:pin-族名`。之后按这个编号找元素。编号为空表示本批新建，不占旧编号。编号不把部件标脏。
docx 段落用 `ooxp:pin`。文本框、脚注、尾注、批注各自从 1 起。
docx 表用 `ooxp:pin-tbl`，行用 `ooxp:pin-tr`，格的起始列用 `ooxp:pin-col`。文本框里的表各自从 1 起。
docx 段内的书签、域、链接、公式、拼音、内容控件、编辑区、修订和 run 各用自己的 `ooxp:pin-族名`。
书签、域、链接、公式、拼音和内容控件在故事里从 1 起，文本框里再从 1 起。
编辑区和修订在正文里含文本框；脚注、尾注和批注里的修订各自从 1 起。
run 在各段里从 1 起。
图、文本框、连接线、形状、墨迹、图表和三维模型的位置退路在各段里从 1 起。页眉页脚里的图、SmartArt、OLE，以及页眉水印，在整份部件里从 1 起。正文里的 SmartArt 和 OLE 仍在各段里从 1 起。
docx 节用 `ooxp:pin-section`。目录、题注、交叉引用、索引、索引项、引文和书目域各用自己的 `ooxp:pin-族名`。页眉页脚容器在 apply 开始时记下部件名，之后按部件名找回原来的编号。书目源、构建基块和嵌入字体在各自部件里按元素顺序编号。
xlsx 工作表内的数据验证、条件格式、超链接、迷你图、保护区域和表部件，以及工作簿的定义名、自定义视图、单元格样式、外部引用和没有 id 的连接，各用自己的 `ooxp:pin-族名`。数据透视表在 apply 开始时记下关系 id。
drawing 没有 `cNvPr` id 时，图、图表、文本框、形状、连接线、公式、SmartArt、三维模型、墨迹、切片器和页眉页脚图各按自己的序号记下。图表系列、趋势线和误差线在图表部件里按开始时的顺序编号。
pptx 母版和版式按开始时的 `sldMasterId/@id`、`sldLayoutId/@id` 认回序号。节和自定义放映在演示文稿上编号。页上没有 `cNvPr` id 的对象、链接、域和表的行列，在第一次读到该页时编号。

注释和处理指令收成原样节点，写回时按解析到的字节拼回去。`text_content` 不收它们。

`DOCTYPE` 不保留。ECMA-376 Part 2 的 M1.18（§8.1.4）要求把它当成错误。解析时返回 `XmlBroken`。

写回时由本库转义，再以已转义的字节交给 quick-xml 0.37.5，避免它再转一遍：

- `(&[u8], &[u8])` 转成属性，以及 `BytesText::from_escaped`，都不再转义。
- `(&str, &str)` 和 `BytesText::new` 会按 `<`、`>`、`&`、`'`、`"` 再转一次。
- 属性值在这五个字符之外，把 TAB、LF、CR 写成 `&#9;`、`&#10;`、`&#13;`。
  XML 1.0 §3.3.3 会把属性里这三个原样字符规整成空格。
- 文本在这五个字符之外，把 CR 写成 `&#13;`。
  XML 1.0 §2.11 会把文本里的 CR 规整成 LF。TAB 和 LF 留在文本里。
- 字符串拼接用的 `escape_attr` 补上 TAB、LF、CR，`escape_text` 补上 CR。这两处仍不转义 `'`。

### 标记兼容性

读取 `mc:AlternateContent` 时，全库用 `xml::alternate_child` 决定进入哪一支。create 写出的 `AlternateContent` 形状不变。
新写的 3D 外壳和 docx chartex 外壳用 `xml::alternate_content`：前缀在 `Choice` 上声明，不给 Fallback 时写空的 `mc:Fallback`。

`Choice` 的 `Requires` 按空白拆成前缀。每个前缀都在下表里，才进入这支。有一个不在表里，就跳过这支。多个 `Choice` 按文档顺序取第一支全部在表里的。都没有，就进入 `Fallback`。没有 `Fallback` 就不进入这段。

| 前缀 | 用在 |
| --- | --- |
| `a14` | 公式，以及部分 OLE 锚点 |
| `am3d` | 3D 模型 |
| `p14` | 幻灯片墨迹，以及一部分切换 |
| `p15` | 较新的切换 |
| `pslz` | 幻灯片缩放 |
| `psez` | 节缩放 |
| `psuz` | 摘要缩放 |
| `sle15` | 切片器 |
| `tsle` | 时间线 |
| `v` | 幻灯片 OLE |
| `wpc` | 墨迹画布 |
| `wpg` | 组合 |
| `wps` | 文本框、形状、连接线 |
| `x14` | 工作表 OLE |
| `xdr14` | 工作表墨迹 |

`Requires` 缺了、拆完没有前缀、或前缀名不合法，返回 `XmlBroken`，不改走另一支。

命名空间声明常常在祖先上。这个函数只拿到 `AlternateContent` 这一元素，看不见祖先。本元素或当前 `Choice` 上若写了 `xmlns:前缀` 且值为空，返回 `XmlBroken`。没写这条声明时，不因此判损坏。

返回 `Result` 的遍历用 `?` 把这个错误交上去。返回 `Option` 或 `()` 的遍历把 `Err` 当成没有可进的支，跳过这段。

文本框内容、组合、OLE 各自原有的跳过规则仍由各遍历决定。

### json

只处理领域信封：`schemaVersion`、`action`、各动作的必填字段。每个动作允许哪些字段记在 `envelope_fields`。`dispatch` 按这张表拒绝未知字段。`ooxp mcp` 按这张表列出工具参数名，字段说明仍写在命令行。不认识的字段直接报错，避免默默丢数据。
契约见 [json-contract.md](json-contract.md)，xlsx / docx / pptx 分册见同目录 `json-contract-xlsx.md` 等。

### xlsx

读 `xl/workbook.xml` 拿工作表名单和关系。`dialogsheet` 与 `macrosheet`（含 Type 以 `/xlIntlMacrosheet` 结尾的国际宏表）进 `sheets`，字段只有 `id`、`name`、`kind`、`hidden`、`hasHeaderFooter`。
给了 `scope.headerFooter` 时，这两类表再跟 `headerFooters`。
不填单元格、图、保护、打印、视图。apply 仍拒写这两类表（`setHeaderFooterText` 对 `dialogsheet` 仍可改文本）。create 不生成这两类。
`format` 认 `.xlsx` 与 `.xlsm`，inspect 树的 `format` 仍为 `xlsx`。不执行宏。
按范围读对应 `sheetN.xml`，需要时再读 `xl/sharedStrings.xml`。工作簿与每张 `worksheet` 始终带 `pictureCount`。每张 `worksheet` 始终带 `background`（没有则为 `null`）。
工作簿、每张 `worksheet` 与每张 `chartsheet` 始终带 `chartCount`。每张表始终带 `hasHeaderFooter`。
每张 `worksheet` 与 `chartsheet` 始终带 `print` 与 `view`。每张 `worksheet` 始终带 `autoFilter`。每张 `worksheet` 始终带 `sortState`。
每张 `worksheet` 始终带 `outline`。
每张 `worksheet` 始终带 `commentCount`（只计无 `parentId` 的顶层线程化批注）、`hyperlinkCount`（该表 `<hyperlinks>` 里 `<hyperlink>` 的条数）与 `sparklineCount`（该表 `x14:sparklineGroup` 的组数）。
同一张表还带 `oleObjectCount`、`model3dCount`、`inkCount`（一笔一个对象）、`slicerCount`（含时间线）与 `protectedRangeCount`。
工作簿与每张 `worksheet` 始终带 `textBoxCount`、`mathCount`、`shapeCount`、`connectorCount` 与 `smartArtCount`。
每张 `worksheet` 与 `chartsheet` 始终带 `sheetProtection`。
工作簿根始终带各表之和的 `commentCount`、`hyperlinkCount`、`sparklineCount`、`oleObjectCount`、`model3dCount`、`inkCount` 与 `slicerCount`。
根上还带 `connectionCount`、`externalLinkCount`、`customViewCount`、`workbookProtection`、`theme`、`themeOverride` 与 `props`（core / app / custom，规则见契约「文档属性」）。
`scope.comments` 为 true 时列出该表线程化批注名单，不读作者不以 `tc=` 开头的旧式 VML 批注。
`scope.hyperlinks` 为 true 时列出该表 `<hyperlinks>`，不把 `HYPERLINK()` 公式或图上的链算进来。
`scope.sparklines` 为 true 时列出该表 `x14:sparklineGroups`，数据范围当字符串，不把折线画进树。
`scope.oleObjects` 为 true 时列出该表 `<oleObjects>`，不把嵌入字节或预览图放进树。
`scope.model3ds` 为 true 时列出该表 drawing 里的 `am3d` AlternateContent，不把 GLB 或海报放进树。
`scope.inks` 为 true 时列出该表 drawing 里 `Requires="xdr14"` 的 `xdr:contentPart`，不把 InkML 或海报放进树。Fallback 海报不进 `pictures`。
`scope.maths` 为 true 时列出该表 drawing 里的 `a14:m` 公式框，不把 OMML 原文放进树，也不进 `textBoxes`。
`scope.slicers` 为 true 时列出该表 drawing 里的 slicer 与时间线 `graphicFrame`，已勾选进 `selected`，时间线区间进 `filter`，不把未选项名单摊开。
`scope.protectedRanges` 为 true 时列出该表 `<protectedRanges>`，不把哈希放进树。
`scope.connections` 为 true 时列出工作簿 `/xl/connections.xml`，不刷新。
`scope.externalLinks` 为 true 时列出 workbook `<externalReferences>`，不打开目标文件。
`scope.pictures` 为 true 时读该表 `<drawing>` 指向的 drawing 部件，列出 `xdr:pic`，不读媒体字节。
`scope.charts` 为 true 时列出 `xdr:graphicFrame` 里的图表，系列一次倒出；数值优先读 `c:f` 指向的单元格。
`scope.textBoxes` 为 true 时列出 `xdr:sp` 且 `txBox` 的文本框，可见字取 `xdr:txBody`。`scope.shapes` 为 true 时列出无 `txBox` 的 `xdr:sp`。
`scope.connectors` 为 true 时列出 `xdr:cxnSp`。
`scope.smartArt` 为 true 时列出 diagram URI 的 `xdr:graphicFrame`；四条关系从 drawing `.rels` 解到 `/xl/diagrams/`。
`scope.headerFooter` 为 true 时展开六个页眉页脚槽位的原文；同时 `pictures: true` 时再列出 `drawingHF` 里的图。
apply 可改目标单元格，也可换、插、删工作表图，并可改 `oneCell` / `absolute` 的尺寸与锚点。
也可插、删、改工作表图表：改系列时写格子并回写 cache（连续 A1、能落到格子上的命名区域与三维引用、以及长度对得上的不连续并集），插图时在 `dataFrom` 写下数据表。也可增删趋势线、误差线，并把系列挂到次轴。
也可新建或删除图表工作表：数据仍写在点名的普通表上，图表工作表本身没有 `sheetData`。也可插入、删除、改名、重排与隐藏普通工作表，脏 `workbook.xml` 的 `sheets` 与对应 worksheet 部件。
对 `dialogsheet` / `macrosheet` 这些 op 仍报 `NotImplemented`。
也可用 `setCellStyle` 写单元格数字格式、字体、填充、边框与对齐：复用或追加 `styles.xml` 里的 `xf`，只改被点名格子的 `s`。边框含对角线，对齐可写缩进、旋转与缩小字体。
也可用 `insertCellStyle` / `deleteCellStyle` / `setCellNamedStyle` 读写 `cellStyles`：insert 写入 `cellStyleXfs` 再挂名，套用时把格子的 `s` 指到引用该 `xfId` 的 `cellXfs`。不改主题色板。
也可用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes` / `setThemeObjectDefaults` / `setThemeOverride` 读写工作簿 theme / themeOverride 部件，不把格子上的 theme 指数算成 RGB。
也可插、删、改工作表单元格超链接：脏该表 XML 的 `<hyperlinks>` 与工作表 `.rels`（Type 以 `/hyperlink` 结尾、`TargetMode` 为 `External`），不标重算，不改单元格值。
也可插、删、改图 / 文本框 / 形状 / SmartArt 上的 DrawingML 链：脏 drawing 的 `a:hlinkClick` 与 drawing `.rels`。
也可按槽位改页眉页脚原文，并可对 `worksheet` 与 `chartsheet` 的页眉槽位插、换、删 DrawingML 图。
也可往图表工作表的 Chart Drawing（`c:userShapes`）插图、形状、文本框与连接线，锚点用 0–1 分数。
也可插、删、改工作表文本框（`xdr:sp` `txBox`）、无 `txBox` 的形状、连接线（`xdr:cxnSp`）与 SmartArt（diagram `graphicFrame`）：改字只动 `xdr:txBody` 或 data 部件可见点；文字格式走 `setShapeFormat`；几何走锚点。
也可插改删工作表 drawing 公式框（`a14:m`），并可改已有公式框的锚点与尺寸；`setMath` 仍只改字。不进 `textBoxes`。
插 SmartArt 再新建 `/xl/diagrams/` 四件套，关系写在 drawing `.rels`。`insertChartSheet` 再新建 `/xl/chartsheets/sheetN.xml`。
往页眉插图可能新建另一份 drawing 并写 `<drawingHF>`。改单元格值或公式之后，把工作簿标成打开时需要重算。依赖排得全时重写 `xl/calcChain.xml`，排不全就删掉。
`setCellStyle` 可改 `styles.xml`，不求值公式。也可用 `setColWidth` / `setRowHeight` / `mergeRange` / `unmergeRange` 写 `cols`、`row/@ht` 与 `mergeCells`：只改被点名的列、行与合并区，不算最适列宽，不按列宽反推 `twoCell` 图尺寸。
也可改共享公式主格（保住整组或拆成独立公式）并读写数组公式 `t="array"`，并可新建数据表或改已有主格的 `TABLE` 输入格。单元格公式、数据表和本机外部引用里库能算的写入缓存。不改已有数据表区域的大小。
也可用 `insertDataValidation` / `setDataValidation` / `deleteDataValidation` 读写工作表 `dataValidations`：公式当字符串，不求值、不展开下拉列表；`extLst` 里的扩展校验原样留下。
也可用 `insertConditionalFormat` / `setConditionalFormat` / `deleteConditionalFormat` 读写工作表 `conditionalFormatting`。公式当字符串，颜色写入 `styles.xml` 的 `dxf`，并可写 `top10`、`aboveAverage` 与文本类规则。
不渲染、不求值。`extLst` 里的扩展条件格式原样留下。
不写 embedding，不对 xlsx 做 `exportChartData`。`setFormControl` 同时改 drawing 正文里的标题、VML 文本框，以及 ctrlProp 的链接、列表、勾选和选中项。`insertFormControl` 与 `deleteFormControl` 把工作表 `control`、drawing 里的 Choice 形状、VML 形状和 ctrlProp 四处一起写入或摘掉。不把窗体当成只有 VML。`replaceLegacyPicture` 与 `deleteLegacyPicture` 只改没有 `drawingHF` 的旧式页眉图。两套都在时不改这份 VML。
insert / delete 线程化批注时只追加或去掉对应 Note `v:shape` 与占位 `comments.xml`，不改已有框的几何。
也可插、删、回复、改字、改作者与完成标记线程化批注（MS-XLSX `threadedComment`），脏 threadedComments、persons、占位 comments、VML、工作表 `legacyDrawing`、关系与内容类型。
也可插、删、改工作表迷你图组：脏该表 `extLst` 里的 `x14:sparklineGroups`，可改颜色、标记与坐标轴，不新建部件，不标重算。
也可用 `setProtection` 开关工作表 `sheetProtection` 与工作簿 `workbookProtection`，脏该表 XML 或 `workbook.xml`。
无密码时不写哈希。给了 `password` 则写 Excel 16.0 的 SHA-512 哈希，不新建部件，不标重算。
也可用 `insertProtectedRange` / `setProtectedRange` / `deleteProtectedRange` 写工作表 `<protectedRanges>`：只改 `worksheet`，不标重算，不新建部件。
create 可写图、图表、图表工作表、页眉页脚、批注、超链接、文本框、公式框、形状、连接线、SmartArt 与 3D 模型，也可按已有 apply 写出列宽、行高、合并、数据验证、条件格式、表格、透视、定义名、打印、视图、筛选、排序、分组、隐藏行列、拆分、自定义视图、迷你图、OLE、切片器、连接、外部引用、保护、允许编辑区域、组合，以及单元格样式与共享 / 数组公式。
给了 `workbook.theme` 时写 theme 部件。
可新建数据表公式。细则见 create。
create 到 `.xlsm` 时 workbook Override 用 macroEnabled Content Type，不建空的 `vbaProject.bin`。

### docx

主文档由根关系里 `/officeDocument` 指向，常见路径 `/word/document.xml`。
inspect 读该部件里的 `w:p`，返回大纲和按范围截断的段落；并始终列出页眉、页脚容器、各节页面与页眉页脚属性，以及每节是否链接到前一节。
文档根始终带正文 `pictureCount`、`textBoxCount`、`connectorCount`、`shapeCount`、`inkCanvasCount`、`footnoteCount`、`endnoteCount`、`commentCount` 与 `chartCount`。
根上还带 `smartArtCount`、`oleObjectCount`、`model3dCount`、`tableCount`、`revisionCount`、`hyperlinkCount`、`bookmarkCount`、`fieldCount` 与 `tocCount`。
根上还带 `captionCount`、`crossRefCount`、`indexCount`、`indexEntryCount`、`sourceCount`、`citationCount` 与 `bibliographyCount`。
根上还带 `docPartCount`、`mathCount`、`contentControlCount`、`numberingCount`、`styleCount` 与 `embeddedFontCount`。
根上还带整篇 `mirrorMargins` / `gutterAtTop`、`props`、`protection`、`theme`、`themeOverride`、`fontEmbed` 与 `pageBackground`。
页眉页脚容器始终带 `pictureCount`、`textBoxCount`、`connectorCount`、`shapeCount`、`inkCanvasCount`、`chartCount` 与 `smartArtCount`。
页眉页脚容器还带 `oleObjectCount`、`model3dCount`、`tableCount`、`revisionCount`、`hyperlinkCount`、`bookmarkCount`、`fieldCount`、`mathCount` 与 `contentControlCount`。
`scope.pictures` / `scope.textBoxes` / `scope.connectors` / `scope.shapes` / `scope.inkCanvases` / `scope.model3ds` 为 true 时列出页眉页脚图、框、连接线、无框形状、墨迹画布或 3D 模型；同时给了正文切片则段落上也列出。
组合本身不进该名单，另见 `scope.groups`。组合里的图 / 框 / 连接线 / 无框形状 / 墨迹画布展开。`scope.textBoxContent` 再展开框内段落。`scope.tables` 为 true 时框节点带框内表名单。对应 `scope` 为 true 时框节点还带框内 `w:hyperlink`、书签、域、公式、拼音与内容控件名单。
`scope.notes` 为 true 时列出用户脚注、尾注与分隔符，注内段落一次倒出。
`scope.comments` 为 true 时列出批注；批注内段落一次倒出。`scope.charts` 为 true 时列出正文、页眉页脚、文本框、脚注、尾注与批注里的嵌入图表；系列一次倒出。
`scope.smartArt` 为 true 时列出正文、页眉页脚、文本框、脚注、尾注与批注里的 SmartArt；可见点一次倒出。`scope.oleObjects` 为 true 时列出正文、页眉页脚、文本框、脚注、尾注与批注里的嵌入对象。
`scope.tables` 为 true 时列出正文与页眉页脚里的表；单元格段落一次倒出。`scope.revisions` 为 true 时列出正文（含文本框）、页眉页脚、脚注、尾注与批注里的 run 级插入、删除与属性修订。
`scope.hyperlinks` 为 true 时列出正文、页眉页脚与文本框里的 `w:hyperlink`。`scope.bookmarks` 为 true 时列出正文、页眉页脚与文本框里的配对书签。
`scope.fields` 为 true 时列出正文、页眉页脚与文本框里的 `w:fldChar` / `w:fldSimple`。`scope.tocs` 为 true 时列出正文、页眉页脚、文本框、脚注、尾注与批注里的目录块。
`scope.captions` 为 true 时列出同样范围的题注。`scope.crossRefs` 为 true 时列出同样范围的交叉引用。`scope.indexes` 为 true 时列出同样范围的 INDEX 块。
`scope.indexEntries` 为 true 时列出同样范围的 XE 索引项。`scope.sources` 为 true 时列出书目源。`scope.citations` 为 true 时列出同样范围的 CITATION。
`scope.bibliographies` 为 true 时列出主文档 BIBLIOGRAPHY 块。`scope.docParts` 为 true 时列出 glossary 构建基块。
`scope.embeddedFonts` 为 true 时列出 fontTable 里的嵌入字体面。`scope.maths` 为 true 时列出正文、页眉页脚与文本框里的顶层 `m:oMath`，名单带 `expr`。
`scope.contentControls` 为 true 时列出正文、页眉页脚与文本框里被收入的 `w:sdt`。`scope.numbering` 为 true 时列出 `numbering.xml` 里的编号实例。
`scope.styles` 为 true 时列出 `styles.xml` 里的样式定义。`scope.runs` 为 true 时已列出的段落带 run 名单。
apply 可改被点名段落的可见文本（主文档、页眉页脚、框内、注内或批注内），可在主文档、页眉页脚与表格单元格插删 `w:p`，可插删 `w:tbl` 以及行与列（含文本框里的表，不含注内 / 批注内）。
apply 可按 `gridSpan` / `vMerge` 合并与拆分，可接受或拒绝被点名的修订，可插、删、改超链接地址与显示文本（含文本框里的 `w:hyperlink`）。
apply 可给图、文本框、连接线、无框形状、SmartArt、图表、墨迹画布与 3D 写 DrawingML `a:hlinkClick`（含框内图、注内 / 批注内的图、框或 3D；OLE 除外；不写 `a:hlinkHover`）。
apply 可插、删、改书签名（含框内），可插、改指令、删域（不求值，含框内），可写入编号定义并把段落套上或去掉编号。
apply 可增删自定义样式，可给段落换 `pStyle`，可给 run 套字符样式。
apply 可改被点名段落、字符或表格样式的字体、字号、加粗、颜色与段前段后。字符样式不能写段距。
apply 可改表的 `tblStyle`、`tblLook`、浮动 `tblpPr` 与表级 `tblCellMar`。
单元格还可改底纹、格边距、斜线、格级 `vAlign`、不换行、文字方向、适应文字、隐藏标记与表头引用。
段上可改直接对齐、缩进与间距。被点名 run 可改加粗、斜体、下划线、字号、颜色与字体。
apply 可改节上 `w:pgMar` / `w:pgSz` / `w:cols` / `w:vAlign` / `w:lnNumType` / `w:docGrid` / `w:rtlGutter` / `w:pgBorders`。
apply 可改整篇 `w:mirrorMargins` / `w:gutterAtTop`，以及整篇 `w:background` 与 `w:displayBackgroundShape`。
apply 可改节上页眉/页脚距离，也可断开或重新链接某节某类型的页眉页脚。断链时抄走 header/footer 自己的 `.rels`，媒体仍共用。也可为空白槽位新建页眉页脚部件。
apply 可写本节 `w:titlePg` 与整篇 `w:evenAndOddHeaders`，也可在正文段后插入分节符或删除非末节。
apply 可插入或删除目录块，也可插入题注与交叉引用。不在库里求 SEQ / REF 的值。
apply 可插入书目源、引文与书目块，不在库里按样式表排版。也可插删构建基块并把基块正文复制进主文档，也可插改删 OMML 公式与内容控件。
页眉、页脚、正文、注和批注里的 DrawingML 图片可换、插、删，并可改尺寸与绕排。
文本框可插、删（不含注内、批注内与框内再套框；Word 16.0 不会把框写进另一个 `w:txbxContent`），可改尺寸、绕排、填色、描边、横竖排、框内垂直锚点与链接。连接线可插、删（不含注内、批注内与框内）。
无框形状可插、删、改位置、尺寸、填充与线（不含注内、批注内与框内）。
墨迹画布可插、换、删，并可改尺寸与绕排（不含注内、批注内与框内），并可按 id 导出 InkML。
浮动图 / 框 / 连接线 / 无框形状可组合或解开。脚注、尾注可插、删，可改编号格式（整篇同时写 `settings.xml` 与各节 `sectPr`，Word 读节属性）。批注可插、删、回复、改字、改作者与完成标记。
嵌入图表可插、删、改标题、改系列数据、改类型与图例，并可改宿主 drawing 的尺寸与绕排；宿主可以是正文、页眉页脚、框内、注内或批注内段落。圆环、雷达、气泡与组合图走同一套 op；透视图表只改标题、图例、标签、删除与尺寸绕排，不改数。
股价（含 OHLC）、曲面（含线框与俯视）、复合饼可插、改类型。带成交量的股价按组合图写入。
chartex 可 insert / create（须带 `layoutId`）。已写入的可以改标题、图例、系列数据，并增删同布局系列；帕累托和箱线条数固定，`regionMap` 不插入。次轴、趋势线、误差线（含 `cust`）可写。
SmartArt 可插、删、改各点文字、增删点、改配色与快速样式，并可改宿主 drawing 的尺寸与绕排。宿主范围与图表相同。
三种格式都可改文件属性。docx 还可开关无密码的限制编辑与只读推荐。`exportMedia` 按图 id 写出 `/word/media/…` 原字节，按 OLE id 写出 embeddings 原字节，按墨迹画布 id 写出 `/word/ink/…` 原字节，按 3D 模型 id 写出 GLB 原字节。
`exportChartData` 按图表 id 写出 embedding xlsx 原字节。不整篇从 JSON 重建。
create 生成最小 Transitional 包，含 `styles.xml`（Normal 与 Heading1–3）和 `settings.xml`（`compatibilityMode` 为 15）。
给了 `paragraphs[].sectionType` 时可写多节，给了 `paragraphs[].charts` 时复用 `insertChart`，给了 `footnote` / `endnote` / `comments` 时复用对应 insert。
给了 `comments[].replies` 时复用 `replyComment`。
给了 `hyperlinks` / `bookmarks` / `fields` / `maths` / `contentControls` 时复用对应 insert。
给了 `document.numberings` 时复用 `insertNumbering`，再按 `paragraphs[].num` 发 `setParaNumbering`。
给了 `document.tocs` 时复用 `insertToc`。不写修订痕迹。段落上可带文本框、DrawingML 图、SmartArt 与图表。
给了 `document.tables` 时可在正文写表；页眉页脚可带 `tables`。
给了 `document.headers` / `footers` 时可写 `default` / `even` / `first`（给了 even 则写 `evenAndOddHeaders`，给了 first 则写 `titlePg`）。
不改注区怎么画，不改批注气泡怎么排，不画图表，不算 SmartArt 版式。表宽、列宽、行高、行内对齐与表级边框可按点名写入，不算自动列宽。

### pptx

入口由根关系里 `/officeDocument` 指向，常见路径 `/ppt/presentation.xml`。幻灯片顺序跟 `p:sldIdLst`，不跟文件名。
inspect 默认只返回页名单，以及各页 `pictureCount`、`mathCount`、`videoCount`、`audioCount`、`chartCount`、`smartArtCount` 与 `commentCount`。
各页还带 `hyperlinkCount`、`fieldCount`、`tableCount`、`oleObjectCount`、`model3dCount`、`inkCount`、`zoomCount`、`connectorCount`、`animCount`、`layoutId`、`hasNotes` 与 `transition`。
根上还带 `masterCount`、`hasHandout`、`sectionCount`、`slideSize`、`customShowCount`、`showPr`、`modifyProtection` 与 `props`。
要图名单必须给 `scope.pictures`，要公式框名单必须给 `scope.maths`，要视频 / 音频名单必须给 `scope.media`，要图表名单必须给 `scope.charts`。
要 SmartArt 名单必须给 `scope.smartArt`，要表名单必须给 `scope.tables`，要嵌入对象名单必须给 `scope.oleObjects`。
要 3D 模型名单必须给 `scope.model3ds`，要墨迹名单必须给 `scope.inks`，要 Zoom 名单必须给 `scope.zooms`，要连接线名单必须给 `scope.connectors`。
要备注形状必须给 `scope.notes`，要批注名单必须给 `scope.comments`，要超链接名单必须给 `scope.hyperlinks`，要域名单必须给 `scope.fields`。
要动画摘要必须给 `scope.timing`，要母版与版式名单必须给 `scope.masters`，要备注母版占位符必须给 `scope.notesMaster`。
要讲义母版槽位必须给 `scope.handout`，要幻灯片节名单必须给 `scope.sections`，要自定义放映名单必须给 `scope.customShows`。
apply 可改被点名形状的 `p:txBody` 可见文字（含备注形状、母版 / 版式占位符与装饰形、备注母版与讲义占位符，缩略图占位符除外），可插入文本框与非矩形预设几何、写入自定义路径（`a:custGeom`）、插入连接线（可写 `stCxn` / `endCxn`）、组合与解开、删除被点名形状、改画布坐标与尺寸、填充描边与 DrawingML 文字格式。
母版 / 版式装饰形可用 `deleteShape`，占位符请用 `deletePlaceholder`。
删除时清掉 timing 里对应 `tgtEl`，不重建未点名形状，不整节无故丢掉仍有内容的 `<p:timing>`。
可用 `setNotesText` 按页改演讲者备注。也可换、插、删幻灯片或备注页上的 `p:pic`，并改尺寸与画布坐标。
也可插、删、改幻灯片或备注页上的嵌入图表。改系列时 cache 与 embedding 双写，也可增删趋势线、误差线，并把系列挂到次轴。
也可插、删、改幻灯片或备注页上的 SmartArt。插入时按布局 uniqueId 和可见点写出 drawing 缓存。改字、改点、改布局、改尺寸、改锚点、改色板或改样式后，按当前宿主框重写这份缓存。layout 解不出时报错。`exportSlideImage` 有 drawing 缓存时按缓存画；没有缓存时按 uniqueId 专用回退或算法族通用方块画。像素不写回包。Word 的 `exportPageImage` 与 Excel 的 `exportSheetImage` 复用同一套画法。
也可插、删、改幻灯片与备注页上的 DrawingML 表，包括单元格字、填充、六边、格边距、行列、画布坐标、尺寸与格网列宽行高。删表时清对应 timing `tgtEl`。
也可插、删、回复、改字、改作者与完成标记现代批注（MS-PPTX 2018/8 `p188:cmLst`，不写 ECMA-376 §19.4 旧式部件）。
也可插入空白页、删除、按 `sldIdLst` 重排与隐藏（`p:sld/@show`）。也可用 `setTransition` 写或清除幻灯片、母版或版式上的 `<p:transition>`。
也可用 `insertAnim` / `setAnim` / `deleteAnim` / `moveAnim` 按模板增删改预设效果。不接受整棵时间轴树。第一条 `with` / `after` 进片自动播。
也可用 `setSlideLayout` 只改该页 `.rels` 的版式关系，不删用户形状，不抄占位符进页。
也可用 `insertLayout` / `deleteLayout` / `insertPlaceholder` / `deletePlaceholder` / `insertMaster` / `deleteMaster` 插删空白版式、带 `p:ph` 的占位符与整份母版。不算母版排版引擎。`insertPlaceholder` 还可写备注母版与讲义。
内容、图表、表格、图片、媒体占位符，以及备注母版上的幻灯片图像，也用 `insertPlaceholder` 写成 `p:sp`。
也可用 `insertShape` / `deleteShape` 插删母版 / 版式上没有 `p:ph` 的装饰形，不抄进各页。
也可用 `setSlideSize` 只改 `p:sldSz`，不重排形状。也可用 `setNotesSize` 只改 `p:notesSz`，不重排备注形状。
也可用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes` / `setThemeObjectDefaults` 改 slideMaster、notesMaster 或 handout 的 theme，不把 `schemeClr` 展开成 RGB。
也可用 `setClrMap` / `setClrMapOvr` / `setThemeOverride` 读写 `p:clrMap`、页 / 版式 / 备注页 `p:clrMapOvr` 与页级 themeOverride 部件。
也可用 `setHandoutText` 改讲义母版页眉、页脚、日期与页码占位符。没有 handoutMaster 则新建最小部件。
讲义与备注母版占位符也可绑同一套预设动画。
也可插删改幻灯片、备注页与幻灯片母版 / 版式上的 `a:hlinkClick` / `a:hlinkHover` / `a:hlinkMouseOver`（URL、文件或跳转到某页，含图、表、图表、SmartArt 与表单元格）。
也可插删改幻灯片、备注页与幻灯片母版 / 版式文本形状里的 `a:fld`（页码与日期域，不求值）。
也可往幻灯片、备注页与幻灯片母版 / 版式插、删内嵌视频与音频（`p:pic` 上的 `a:videoFile` / `a:audioFile` 与 `p14:media`，不写 timing）。
也可用 `setMedia` 改裁剪、书签与字幕轨，不写 fade。也可用 `setPicturePos` / `setPictureSize` 改已有视频 / 音频的画布坐标与尺寸。
也可用 `insertCustomShow` / `setCustomShow` / `deleteCustomShow` 读写 `p:custShowLst`，不算放映引擎。
也可插、删幻灯片、备注页与幻灯片母版 / 版式上的嵌入对象（`p:oleObj`，不激活 OLE 服务器），也可插、删、换幻灯片、备注页与幻灯片母版 / 版式上的 3D 模型（`am3d:model3d`，不栅格化）。
已有 3D 可改尺寸、画布坐标与相机 / 旋转 / 光源。
也可插、换、删幻灯片、备注页与幻灯片母版 / 版式上的墨迹（一笔一个 `p:contentPart`，不进 `pictures`），并可改已有墨迹的画布坐标与尺寸。
也可插改删幻灯片、备注页与幻灯片母版 / 版式上的 drawing 公式框（`a14:m`，不实现排版引擎），并可改已有公式框的画布坐标与尺寸。`setMath` 仍只改字。
也可插、删、改幻灯片、备注页与幻灯片母版 / 版式上的 Zoom（`sldZm` / `sectionZm` / `summaryZm`，不实现放映跳转），并可改已有 Zoom 的画布坐标与尺寸。
也可改文件属性。
插删重排不重写未点名页。`exportMedia` 按幻灯片、备注页、批注、母版 / 版式上的图 id、视频 id、音频 id、OLE id、3D 模型 id 或墨迹 id 写出 `/ppt/media/…`、`/ppt/embeddings/…` 或 `/ppt/ink/…`。
`exportChartData` 按图表 id 写出 embedding。create 生成最小 Transitional 包，必含 theme、slideMaster、slideLayout、presentation、各页 slide、presProps。
给了 `slides[].pictures` 时复用 `insertPicture`，写入 `/ppt/media/…` 与该页 `p:pic`。
给了 `slides[].maths` 时复用 `insertMath`，写入 `a14:m` AlternateContent。
给了 `slides[].model3ds` 时复用 `insertModel3d`，写入 GLB、海报 PNG 与 `am3d` AlternateContent。
给了 `slides[].inks` 时复用 `insertInk`，写入 InkML、海报 PNG 与 `p14` AlternateContent。
给了 `slides[].charts` 时复用 `insertChart`，写入 `/ppt/charts/…`、embedding 与 `p:graphicFrame`。
给了 `slides[].smartArts` 时复用 `insertSmartArt`，写入 `/ppt/diagrams/…` 与图示 `p:graphicFrame`。
给了 `slides[].tables` 时复用 `insertTable`，写入表 `p:graphicFrame`。给了 `slides[].notes` 时复用 `setNotesText`。
给了 `slides[].comments` 时复用 `insertComment`。给了 `slides[].anims` 时复用 `insertAnim`（白名单预设，可写 `delay` / `dur` / `repeat` / 声音 / 按段；第一条 `with` / `after` 进片自动播）。
母版与版式进树（`scope.masters`），含占位符与装饰形。`setSlideLayout` 只换关系，写入用 `insertLayout` / `insertPlaceholder` / `insertMaster` / `insertShape` 等。
动画效果摘要进树（`scope.timing`），写入用 `insertAnim` / `setAnim` / `deleteAnim` / `moveAnim`。切换进树，用 `setTransition` 改。幻灯片尺寸始终进树，写入用 `setSlideSize`。备注页尺寸始终进树，写入用 `setNotesSize`。
主题配色、字体、`fmtScheme` 常用槽、补充色板与 `objectDefaults` 挂在 `scope.masters`、`scope.notesMaster` 与 `scope.handout` 的 `theme` 上。
写入用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes` / `setThemeObjectDefaults`。
母版 `clrMap`、页 / 版式 `clrMapOvr` 与页级 `themeOverride` 进树，写入用 `setClrMap` / `setClrMapOvr` / `setThemeOverride`。`mc:AlternateContent` 取哪一支，见上文「标记兼容性」。

### cli

从文件或 stdin 读入一份领域 JSON，按 `action` 分发。inspect 把树打到 stdout。create 和 apply 写出目标 Office 文件。`exportMedia` 写出媒体文件。
`exportChartData` 写出图表 embedding。契约见 [cli.md](cli.md)。

## 数据流

### inspect

调用方给出路径和范围。库打开 OPC 包，定位格式入口部件（xlsx 是 Workbook，docx 是 Main Document，pptx 是 Presentation）。按范围读必要的 XML，生成带 id 的树。
xlsx 默认不读完全部单元格，也不展开图、图表、文本框、公式框、形状、连接线、SmartArt、页眉原文、数据验证、条件格式、表格、透视、批注、超链接、迷你图、嵌入对象、切片器、连接、外部引用或自定义视图的名单。
这些名单不展开时，仍返回对应的计数字段，以及 `hasHeaderFooter`、`print`、`view`、`sheetProtection`，和根上的 `props`、`workbookProtection`、`theme`、`themeOverride`、`definedNameCount`、`definedNames`。
xlsx 的 `worksheet` 还返回 `autoFilter` 与 `sortState`。
docx 默认不返回正文 `paragraphs`，也不展开页眉页脚段落，以及图、文本框、连接线、注、批注、图表、SmartArt、OLE、水印、表、修订、超链接、书签、域、目录、题注、交叉引用、构建基块、公式、内容控件、编号、样式或 run 的名单。
这些名单不展开时，仍返回根上 `props`、`protection`、`theme`、`themeOverride`、`fontEmbed`、`pageBackground` 与 `watermarkCount`。
pptx 默认不返回 `shapes`，也不展开图、公式框、图表、SmartArt、表、嵌入对象、3D、墨迹、Zoom、连接线、备注、批注、超链接、域、动画、母版、备注母版、讲义、节或自定义放映的名单。
这些名单不展开时，仍返回根与各页的计数字段、各页 `layoutId` / `hasNotes` / `transition`，以及根上 `props`。
包不写回。

### apply

调用方给出路径和 `ops`。库打开包，按每条 op 的 id 找到 XML 节点，只改这些节点。xlsx 在改了单元格之后，把工作簿标成打开时需要重算。
xlsx 也可改被点名的工作表图（换、插、删、改尺寸、改锚点），也可插删改工作表图表，脏 drawing、chart 部件、工作表 XML、关系与媒体。
xlsx 也可新建或删除图表工作表，脏 workbook 的 `sheets`、chartsheet 部件及其 drawing / chart。
xlsx 也可插入、删除、改名、重排与隐藏普通工作表，脏 workbook 的 `sheets`、worksheet 部件与关系。
对 `dialogsheet` / `macrosheet` 这些 op 仍报 `NotImplemented`。xlsx 也可用 `setCellStyle` 改被点名格子的样式，脏该表 XML 与 `styles.xml`。
xlsx 也可设列宽、行高、合并与取消合并，脏该表 `cols` / `sheetData` / `mergeCells`，不标重算。xlsx 也可改共享公式主格、把主格迁到新区域左上角，或写成数组公式，仍标重算。能算的单元格公式写入缓存，算不了的不写。
xlsx 也可增删改数据验证，脏该表 `dataValidations`，不标重算。xlsx 也可增删改条件格式，脏该表 `conditionalFormatting` 与必要时 `styles.xml` 的 `dxfs`，不标重算。
xlsx 也可增删改工作表表格，脏 `/xl/tables/…`、工作表 `tableParts`、关系与内容类型，必要时脏 `sheetData`，不标重算。
xlsx 也可增删改透视表，脏 `/xl/pivotTables/…`、`/xl/pivotCache/…`、workbook 的 `pivotCaches`、关系与内容类型，不标重算。一个或多个行字段、筛选，以及计数、平均值和合计占比，求值会把合计写进 `sheetData`。多个列字段在只有一个行字段和一个值时也会写入。一个列字段加多个行字段，或一个列字段加多个值，也会写入。列字段再同时加多个行字段或多个值，仍不写。
xlsx 也可增删改定义名，脏 workbook 的 `definedNames`，不新建部件，不标重算。
xlsx 也可用 `setPrintSetup` 改工作表页边距、纸张、方向、缩放、网格线、打印区域与手工分页符，脏该表 XML，打印区域还脏 workbook 的 `definedNames`，不标重算。
xlsx 也可用 `setSheetView` 改默认视图的缩放、冻结与拆分，脏该表 `sheetViews`，不标重算。
xlsx 也可列出、插入、删除自定义视图，并按快照把窗格写回当前视图，脏 workbook 的 `customWorkbookViews` 与各表 `customSheetViews` / 当前 `sheetViews`，不标重算，不恢复隐藏行 / 列。
xlsx 也可用 `groupRows` / `ungroupRows` / `groupCols` / `ungroupCols` / `setOutline` 改行 / 列大纲与折叠，不标重算。
也可用 `setRowHidden` / `setColHidden` 写没有大纲级的隐藏行 / 列，脏该表 `sheetPr/outlinePr`、`sheetFormatPr`、`cols` 与 `sheetData` 行属性，不标重算。
xlsx 也可用 `setAutoFilter` 改工作表级筛选范围，脏该表 `autoFilter`，不改表格部件，不隐藏行，不标重算。
xlsx 也可用 `setSortState` 改工作表级排序条件（含自定义序列、按颜色 / 图标、`sortMethod`），脏该表 `sortState`，给了 `color` 时还可脏 styles 的 `dxfs`，不重排 `sheetData`，不标重算。
xlsx 也可插删回复并改线程化批注，脏 `/xl/threadedComments/`、`/xl/persons/person.xml`、占位 `/xl/commentsN.xml`、VML、工作表 `legacyDrawing`、关系与内容类型，不标重算。
xlsx 也可插删改工作表文本框、形状、连接线与 SmartArt，可用 `setShapeFormat` 改 DrawingML 文字格式，脏 worksheet drawing、drawing `.rels`、`/xl/diagrams/` 与内容类型，不标重算。
xlsx 也可插删改工作表单元格超链接，脏该表 XML 与工作表 `.rels`，不标重算。xlsx 也可插删改工作表迷你图组，脏该表 `extLst`，不新建部件，不标重算。
xlsx 也可列出、导出、插入并删除工作表嵌入对象，脏 `oleObjects`、worksheet drawing、VML `legacyDrawing`、工作表 `.rels`、embeddings 与预览媒体，不把字节塞进 inspect 树，不标重算。
xlsx 也可插、删、换工作表 3D 模型，并改已有 3D 的尺寸、锚点与相机 / 旋转 / 光源，脏 worksheet drawing、drawing `.rels`、GLB 与海报 PNG，不把 GLB 塞进 inspect 树，不标重算。
xlsx 也可插改删工作表 drawing 公式框，并可改已有公式框的锚点与尺寸，脏 worksheet drawing，写 `a14:m` AlternateContent，不标重算。`setMath` 仍只改字。
xlsx 也可列出、插入、删除工作表切片器与时间线，并改已有切片器（含时间线）的尺寸、锚点、视图属性与勾选。
这些 op 脏 `/xl/slicers/`、`/xl/slicerCaches/`、`/xl/timelines/`、`/xl/timelineCaches/`、worksheet drawing，以及工作表和 workbook 上的切片器引用、定义名、`.rels` 与内容类型。
表格切片器的勾选还脏该表 `autoFilter`，不隐藏行。
透视源的插入还脏 `/xl/pivotCache/pivotCacheDefinitionN.xml` 的 `extLst`（`x14:pivotCacheDefinition/@pivotCacheId`）。
时间线还会把该透视表 `updatedVersion` 升到至少 8，不在库里执行筛选，不重写透视缓存合计，不标重算。
xlsx 也可列出、插入并删除工作簿外部数据连接，脏 `/xl/connections.xml`、workbook `.rels` 与内容类型，不向数据源发请求，不把查询结果写进 `sheetData`，不标重算。
xlsx 也可列出、插入、删除并改路径对其他工作簿的外部引用，脏 workbook `<externalReferences>`、`/xl/externalLinks/…` 及其 `.rels`、关系与内容类型；改路径只动该链 `.rels` 的 `Target`，不写 `xxl21:alternateUrls`。求值时打开本机目标文件，把读到的格子写进公式缓存和 `sheetDataSet`。
xlsx 也可用 `setProtection` 改工作表 `sheetProtection` 或 workbook `workbookProtection`，可写 SHA-512 哈希，不标重算。
xlsx 也可插、改、删工作表允许编辑区域，脏该表 `<protectedRanges>`，可写同一套 SHA-512，不标重算。
xlsx 也可用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` 改工作簿 theme 部件的配色、字体、方案名与 `fmtScheme` 常用槽，只脏该 theme 部件。
也可用 `setThemeExtraSchemes` 整份替换补充色板。也可用 `setThemeObjectDefaults` 改默认形状 / 线 / 文本框样式。也可用 `setThemeOverride` 新建或改 `/xl/theme/themeOverride1.xml`。不把格子上的 theme 指数算成 RGB。
xlsx 也可改工作表上的页眉页脚原文，并可对 `worksheet` 与 `chartsheet` 页眉槽位插换删 DrawingML 图，脏 `headerFooter` / `drawingHF` 与对应 drawing。
xlsx 也可改文件属性，脏 `docProps`。
docx 可改被点名的段落，可在主文档、页眉页脚与表格单元格插删段落，可插删表以及行与列并合并拆分单元格，可接受或拒绝 run 级、段落标记、表行与表属性修订。
可插删改超链接与书签，可插改删域指令（不求值；可按 code 写常用域与窗体 ffData），可插入或删除目录块（不在库里算页码），可插入题注与交叉引用（不在库里求 SEQ / REF）。
可插删构建基块并把基块正文复制进主文档，可嵌入或删除 TrueType 字体并改 `embedTrueTypeFonts` / `embedSystemFonts` / `saveSubsetFonts`。
可改页面背景色与节上页面边框，可插改删 OMML 公式（不实现排版引擎），可插改删拼音（不实现注音排版），可改段上禁则与 run 强调 / 压缩排版，可改整篇压缩与自定义禁则字符。
可插改删内容控件（含复选、图片、组合外壳与公式外壳；不实现开发者模式 UI），可写入编号定义并把段落套上或去掉编号，可给段落换样式并改样式定义上的一批常见属性。
可改段与 run 上的直接格式（含段边框、底纹、制表位，以及 run 的突出显示、删除线与上下标），可改节上页边距、纸张、分栏、垂直对齐、行号、文档网格与装订线侧。
可改整篇镜像边距与装订线在上，可改节上页眉页脚距边界，也可改节上页眉页脚是否链接前节，也可为空白槽位新建页眉页脚，也可写 `titlePg` 与 `evenAndOddHeaders`。
也可插入或删除节，也可改页眉、页脚、正文、注或批注里被点名的 DrawingML 图与文本框，也可插删连接线与无框形状并把浮动图 / 框 / 连接线 / 无框形状组合或解开。
也可插删脚注尾注并改编号属性，也可插删回复批注并改完成标记，也可插删改嵌入图表（含框内、注内、批注内；含趋势线、误差线与次轴），也可插删改 SmartArt（宿主范围相同）。
docx 也可往正文、页眉页脚、文本框、脚注、尾注与批注段落插入嵌入对象，脏宿主 XML、`.rels`、embeddings 与占位预览图。
docx 也可插删换 3D 模型，并可改已有 3D 的尺寸、绕排与相机 / 旋转 / 光源，脏宿主 XML、`.rels`、GLB 与海报 PNG。
脚注、尾注和批注段落也可以插入、替换、删除、改尺寸、改相机并按 id 导出，只写行内，关系挂在该部件上；改成浮动报 `InvalidField`。
docx 也可用 `setProtection` 改 `settings.xml` 的保护标记（限制编辑哈希走遗留预处理，修改密码走 UTF-16LE SHA-512）。
窗体保护还可脏主文档各节 `w:formProt`，也可用 `setFormProt` 把某节改成例外，也可用 `insertEditRange` / `deleteEditRange` 读写正文、页眉页脚与文本框段落上的 `w:permStart` / `w:permEnd`。
docx 也可插删页眉 DrawingML 水印，无 default 页眉时会新建，并可脏页眉部件与媒体。
docx 也可用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` 改主文档 theme 部件的配色、字体、方案名与 `fmtScheme` 常用槽，只脏该 theme 部件。
也可用 `setThemeExtraSchemes` 整份替换补充色板。也可用 `setThemeObjectDefaults` 改默认形状 / 线 / 文本框样式。也可用 `setThemeOverride` 新建或改主文档 themeOverride 部件。
pptx 可改被点名形状的可见文字（含备注形状与母版 / 版式占位符），可插入文本框与非矩形预设几何、写入自定义路径、插入连接线（幻灯片、备注页与母版 / 版式，可写 `stCxn` / `endCxn`）、组合与解开、删除被点名形状并清对应 timing `tgtEl`、改画布坐标与尺寸、填充描边与 DrawingML 文字格式。
可用 `setNotesText` 按页改或新建演讲者备注，也可改被点名的幻灯片图、备注图与母版 / 版式图（换、插、删、改尺寸、改画布坐标），也可插删改幻灯片、备注页与母版 / 版式图表。
也可插删改幻灯片、备注页与母版 / 版式 SmartArt，也可插删改幻灯片、备注页与母版 / 版式 DrawingML 表（含格网列宽与行高、格填充（实心/渐变/图案/图片）与六边、格边距、格 `vert` / `anchorCtr` / `horzOverflow` / `cell3D` / `headers`、表样式 GUID 与 `tblLook`）。
也可插删回复并改现代批注，也可对批注或回复 id 插图并换、删批注内图（不改尺寸位置），也可按批注内图 id `exportMedia`，也可插入、删除、重排与隐藏幻灯片。
也可用 `setTransition` 写或清除该页、母版或版式上的 `<p:transition>`（含自动进片、方向、切换声音、`split` 的 `orient`、`wheel` 的 `spokes` 与 `p15:prstTrans`）。
也可用 `insertAnim` / `setAnim` / `deleteAnim` / `moveAnim` 按模板增删改该宿主 `<p:timing>` 里的预设效果（不接受整棵时间轴树）。
也可用 `setSlideLayout` 只改该页 `.rels` 的版式关系，也可用 `insertLayout` / `deleteLayout` / `insertPlaceholder` / `deletePlaceholder` / `insertMaster` / `deleteMaster` 插删版式、占位符与母版。
也可用 `setSlideSize` 只改 `p:sldSz`，也可用 `setNotesSize` 只改 `p:notesSz`。
也可用 `setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes` / `setThemeObjectDefaults` 改 slideMaster、notesMaster 或 handout 的 theme。
也可用 `setClrMap` / `setClrMapOvr` / `setThemeOverride` 改配色映射与页级覆盖，也可用 `setHandoutText` 改或新建讲义母版。
也可用 `insertField` / `setField` / `deleteField` 插删改幻灯片、备注页与母版 / 版式文本形状里的 `a:fld`（不求值）。
也可用 `insertSlideSection` / `setSlideSectionName` / `deleteSlideSection` / `setSlideSection` 读写 `p14:sectionLst`（删节时页还在；把页划进某节时可重排 `sldIdLst`）。
也可用 `insertCustomShow` / `setCustomShow` / `deleteCustomShow` 读写 `p:custShowLst`。删页时按 `r:id` 清引用。
也可插、删幻灯片、备注页与母版 / 版式上的嵌入对象（`p:oleObj`，不激活 OLE 服务器）。
也可插、删、换幻灯片、备注页与母版 / 版式上的 3D 模型（`am3d:model3d`，不栅格化），并可改已有 3D 的尺寸、画布坐标与相机 / 旋转 / 光源。
也可插改删幻灯片、备注页与母版 / 版式上的 drawing 公式框（`a14:m`，不实现排版引擎），并可改已有公式框的画布坐标与尺寸，也可插、删幻灯片、备注页与母版 / 版式上的 Zoom（`sldZm` / `sectionZm` / `summaryZm`，不实现放映跳转）。
也可用 `setShowPr` 改 `presProps` 的 `p:showPr`，也可用 `setProtection` 写出或删掉 `p:modifyVerifier`（给了 `password` 时写 PowerPoint 16.0 的 SHA-512 哈希）。
脏 `presentation.xml` 的 `sldIdLst`、presentation 关系、新页或被删页及其备注 / 现代批注、内容类型，以及若有则同步 `p14:sectionLst` 与 `p:custShowLst`。
未点名页原字节写回。插删改图、图表、SmartArt、备注与批注时仍脏该页 XML、该页 `.rels`、notesSlide 及其 `.rels`、必要时 notesMaster 与 presentation、`/ppt/charts/`、embedding、`/ppt/diagrams/`、`/ppt/comments/` 与 `/ppt/authors.xml`。
表格 op 只脏该宿主 XML（幻灯片、notesSlide、slideMaster 或 slideLayout）。`setTableCellFill` 写 `blip` 时还可脏该宿主 `.rels`、媒体与内容类型。
形状管理 op 只脏目标宿主 XML（含被点名的 slideMaster / slideLayout）。`insertShape` 往备注插时与 `setNotesText` 相同，还可脏 notesMaster 与 presentation。
超链接 op 脏该宿主 XML（幻灯片、notesSlide、slideMaster 或 slideLayout）与该宿主 `.rels`。域 op（`insertField` / `setField` / `deleteField`）只脏该宿主 XML。`setSlideLayout` 只脏该页 `.rels`。
`insertLayout` / `deleteLayout` / `insertMaster` / `deleteMaster` 还可脏母版 / 版式 / theme 部件、presentation 与内容类型。
`insertPlaceholder` / `deletePlaceholder` 只脏目标母版或版式 XML。
`setSlideSize` 只脏 `presentation.xml` 的 `p:sldSz`。`setNotesSize` 只脏 `presentation.xml` 的 `p:notesSz`。
`setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes` / `setThemeObjectDefaults` 只脏该母版指向的 theme 部件。
`setClrMap` 只脏被点名母版 XML。`setClrMapOvr` 只脏被点名页 / 版式 / 备注页 XML。
`setThemeOverride` 脏该宿主 `.rels` 与 `/ppt/theme/themeOverrideN.xml`。
三种格式都可用 `setProps` / `setCustomProp` / `deleteCustomProp` 改 core / app / custom，脏对应 `docProps` 部件与必要时的根关系、内容类型。保存时只重写脏部件。

### create

调用方给出格式、输出路径和内容对象。库在内存里生成一套最小可打开的 Transitional 部件，打成新 ZIP。不读取任何已有文件当模板，除非以后另开「从模板复制」的动作。
xlsx 的 `sheets[].pictures` 复用 `insertPicture`，`sheets[].charts` 复用 `insertChart`（数据写本表单元格，不写 embedding）。
`sheets[].kind: chartsheet` 复用 `insertChartSheet`（数据写点名的普通表，不写 embedding），`sheets[].headerFooters` 复用 `setHeaderFooterText` 与页眉 `insertPicture`（不写 VML）。
`sheets[].comments` 复用 `insertComment`，`comments[].replies` 复用 `replyComment`（只一层）。
`sheets[].hyperlinks` 复用 `insertHyperlink`，`sheets[].textBoxes` / `maths` / `shapes` / `connectors` / `smartArts` / `model3ds` 复用对应 insert。
`workbook.cellStyles` 复用 `insertCellStyle`，`cells[].namedStyle` 复用 `setCellNamedStyle`。
给了 `workbook.theme` 时写 `/xl/theme/theme1.xml`；省略则仍不写 theme 部件。
其余第四轮字段（列宽、表格、保护、迷你图、OLE、切片器等）复用对应 apply，见 [json-contract-xlsx.md](json-contract-xlsx.md#create)。
docx 段落与页眉页脚上的 `pictures` 同样复用插图，`charts` 复用 `insertChart`（数据写 embedding），`oleObjects` 复用 `insertOle`。
`inkCanvases` 复用 `insertInkCanvas`，`footnote` / `endnote` / `comments` 复用对应 insert。
`comments[].replies` 复用 `replyComment`，`hyperlinks` / `bookmarks` / `fields` / `maths` / `contentControls` 复用对应 insert。
`document.numberings` 复用 `insertNumbering`，`paragraphs[].num` 复用 `setParaNumbering`。`document.tocs` 复用 `insertToc`。
docx create 第四轮同样复用已有 apply：`styles` / `sources` / `bibliographyStyle` / `bibliographies` / `captions` / `indexes` / `docParts` / `embeddedFonts` / `fontEmbed` / `eastAsianSettings`。
段上的 `shapes`、`connectors`、`rubies`、`citations`、`indexEntries`、`crossRefs`、`editRange`，以及图与框的 DrawingML 链和表外观，同样复用已有 apply。
docx create 第五轮复用已有 apply：框内表与框内链 / 书签 / 域 / 公式 / 控件 / 拼音、段 `borders` / `shd` / `tabs`、`runs[]` 的 `setRunFormat`、`groups[]` 的 `groupShapes`，以及 `protection.writePassword`。docx create 不写修订痕迹。
限制编辑口令 `password` 与修改口令 `writePassword` 都按 `setProtection` 写入哈希。
pptx 的 `slides[].pictures` 复用 `insertPicture`，`slides[].maths` 复用 `insertMath`，`slides[].model3ds` 复用 `insertModel3d`。
`slides[].inks` 复用 `insertInk`，`slides[].videos` / `slides[].audios` 复用 `insertVideo` / `insertAudio`。
`slides[].charts` 复用 `insertChart`（数据写 embedding），`slides[].smartArts` 复用 `insertSmartArt`。
`slides[].tables` 复用 `insertTable`，`slides[].oleObjects` 复用 `insertOle`。
已有嵌入对象的预览框用 `setOleSize` 改尺寸，三家同一动作，不启动 OLE 服务器。
`slides[].connectors` 复用 `insertConnector`，`slides[].zooms` 复用 `insertZoom`。
`slides[].notes` 复用 `setNotesText`。对象形态的 `anims` 复用 `insertAnim` 写到备注页。`maths` / `model3ds` / `inks` 复用对应 insert 写到备注页。
`slides[].comments` 复用 `insertComment`，形状上的 `url` / `file` / `slide` 复用 `insertHyperlink`（可 `on=run`）。
`pictures[].hyperlink` / `tables[].hyperlink` / `charts[].hyperlink` / `smartArts[].hyperlink` 以及表单元格链字段同样复用 `insertHyperlink`。
`shapes[].geom` 复用 `setShapeGeom`，`shapes[].fields` 复用 `insertField`，`shapes[].textFill` / `textOutline` 复用 `setShapeFormat`。
`slides[].transition` 复用 `setTransition`，`slides[].anims` 复用 `insertAnim`（白名单预设，可写 `delay` / `dur` / `repeat` / 声音 / 按段，第一条 `with` / `after` 进片自动播，不接受整棵时间轴树）。
`presentation.sections` 复用 `insertSlideSection`，`presentation.customShows` 复用 `insertCustomShow`。
`presentation.handout` 复用 `setHandoutText`，`presentation.showPr` 复用 `setShowPr`。
`presentation.modifyProtection` 复用 `setProtection`。
create 本期不写批注内图。
三种格式的 `props` 复用 `setProps` / `setCustomProp` 同一套字段写 core / app / custom。
docx 的 `document.protection` 复用 `setProtection`。docx 的 `document.watermarks` 复用 `insertWatermark`。
docx 的 `document.theme` 写入 theme 部件；`document.pageBackground` / `document.pageBorders` 复用对应 apply。省略 `theme` 则不写该部件。

### exportMedia

调用方给出源 docx、xlsx 或 pptx、图 id、docx / xlsx / pptx OLE id、三种格式 3D 模型 id、docx 墨迹画布 id、pptx 视频 / 音频 id 或 docx 嵌入字体 id 和本地目标路径。
库打开包，图 id 按 `a:blip` 的关系写出媒体部件；带 `asvg:svgBlip` 时改走 SVG 关系。
OLE id 按 oleObject 或 package 关系写出 embeddings 部件。
3D 模型 id 按 model3d 关系写出 GLB 部件。
docx 墨迹画布 id 按 customXml 关系写出 InkML 部件。
docx `font:{n}` 按 fontTable 关系写出 odttf 原字节。包不写回。

### exportChartData

调用方给出源 docx 或 pptx、图表 id 和本地目标路径。库打开包，按图表关系找到 embedding 工作簿，把该部件原字节写出。包不写回。没有 embedding 则失败。xlsx 本期直接拒绝。

### exportChartImage

调用方给出源 xlsx、图表 id 和本地目标路径。库打开包，按起止格或 `a:ext` 取像素，读图表缓存。没有缓存时，读公式所指格子里已有的值。然后把簇状柱形图、簇状条形图、普通折线图、带标记的散点图、普通面积图或普通饼图画成 PNG。可选整数 `dpi`（24 到 600）按该分辨率原生换算画布、字体和描边；省略或 96 与现有出图一致。包不写回。像素不进 inspect。不是这类图则失败。docx 与 pptx 直接拒绝。

### exportSparklineImage

调用方给出源 xlsx、迷你图组 id 和本地目标路径。库打开包，用格子缓存和这个格子的宽高，把一条折线、非负柱形或盈亏（stacked）画成 PNG。柱形的高点、低点、首点和末点换成纯色，同一根柱按低点、高点、首点、末点的顺序留第一种。可选整数 `dpi` 按该分辨率原生换算宿主宽高、留白、线宽和柱槽；省略或 96 与现有出图一致。包不写回。像素不进 inspect。不是这两种则失败。docx 与 pptx 直接拒绝。

### exportSheetImage

调用方给出源 xlsx、工作表 id 和本地目标路径。库打开包，按 `dimension` 和格子外框的并集取范围，用 Excel 复制为图片的 100% 列宽和行高，把网格、纯色填充、两种纯色的图案、主题色、索引色、实线和虚线边框、文字、合并单元格、数据条、色阶、公式条件格式的纯色和筛选按钮画成 PNG。不乘工作表缩放。可选整数 `dpi` 按该分辨率原生换算列宽、行高、文字、锚点以及已支持组合的 EMU；省略或 96 与现有出图一致。图表工作表走同一套 `dpi`。包不写回。像素不进 inspect。画不了的图片和形状改画报错占位。工作表上的 SmartArt 按幻灯片同一套缓存、专用回退和家族方块画进锚点框；画不出时改占位。其余画不了的对象让整表失败。出图范围是格子已用区域和绘图锚点的并集。docx 与 pptx 直接拒绝。

格子上的主题色 `tint` 按 Excel 的 240 级 HLS 改亮度。亮度截成整数后再转回 RGB。离整百分比不超过 `1/32767` 的值按那个百分比算。

数字格式只有分号、两段到四段都空时不画数字。四段连文字和布尔一起不画。其它带分号或方括号的格式仍让整表失败。

时间段规则用包里的公式，按公式规则同一套平移再求值。命中且差分是纯色时铺上该色。没有公式或求不了，整表失败。这条的差分边框仍让整表失败。

没写行高时，没写 `defaultRowHeight` 的空行是 14.25 磅。写了这个属性但 `customHeight` 不是真时，不采用这个数字，空行按常规样式的行高。`customHeight` 为真时，空行和常规字体的行用写下的磅值。合并盖住的空行按锚点的字加高。

图案和纯色铺在同一块矩形上。点用整张图的像素坐标，不从格子左上角重算。`fgColor` 是点，`bgColor` 是底。没写前景时用黑色，没写背景时用白色。认 `gray125`、`gray0625`、横竖线、网格、三种灰度、斜向和格纹。渐变、半透明图案色、认不出的图案，以及条件格式里的图案，仍让整表失败。

边框另认虚线、点线、发丝、双线、点划线和斜点划线。线以边界为中线，偶数宽度多出的一像素落在坐标较小的一侧。虚线按整张图的坐标取余。双线空出边界像素。上面那一格有底边，或格子自己有上边时，竖线不涂上边界。两边都没有时，竖线从上边界涂起。斜线边框只画 `thin`（1 像素）或 `medium`（2 像素）实线，落在格子矩形内；medium 朝较小坐标加粗时不渗进邻格。其它斜线线型、只有方向标志没有 style，仍让整表失败。公式规则命中，且差分边框是细线、中等、粗线、点线、发丝、双线或点划线时，走同一套边框。没写的一侧仍用格子自己的边。`dashed`、`slantDashDot` 和斜线的差分边框仍让整表失败。高于平均、前 N 和包含文本命中后，纯色差分铺在同一块填充矩形上。标准差按总体算。空格不进平均。文本忽略大小写。重复值和唯一值按数值和忽略大小写的文字铺同一块纯色。没有值的格子不参与。空白规则在公式是锚点上的 `LEN(TRIM(锚点))=0` 时，把没有格子、没有值，以及去掉首尾普通空格后为空的文字铺成纯色。非空白的公式是同一锚点的 `LEN(TRIM(锚点))>0`，铺剩下的格子。没有公式不铺。别的公式让整表失败。错误值在公式是 `ISERROR(锚点)` 时铺纯色，`NOT(ISERROR(锚点))` 铺其余格子。错误文字的字色和底色不同时整表失败。差分填充没写 `patternType`、只有 `bgColor` 时也当纯色。能看成数字的文字在格子左上角盖一块 6 像素的绿三角。

`sheetView` 的 `showGridLines` 为 `0` 或 `false` 时不画网格。上边和左边的外框留白，宽高不变。边框仍画在原来的像素上。

没有描边、没有字的纯色矩形画在边框上面。填充可以是不透明的 `srgbClr`，或没有颜色变换的 `schemeClr`。主题色取主题部件里的那一档。锚点与组合的 EMU 按请求 `dpi` 换算（96 时即除以 9525 后四舍五入），图形含起点、不含终点。不得在非 96 时把组合仍按 9525 换算、却把格子按请求 DPI 换算。上边和左边的外框盖住图形。不透明 PNG 在目标框正好等于要贴的像素时按原图贴上。没有裁剪时，把整张图缩进锚点框。带透明像素的缩小同样缩进并保留 alpha。图片可先水平或垂直翻转，再绕锚点中心顺时针旋转。Windows 用 GDI+，其它平台用双线性，不宣称与 Office 差 0。`a:srcRect` 落到整像素且裁完尺寸相同也贴这一块。只含这种矩形的组合，坐标从工作表左上角量起，并且锚点外接矩形和转完、翻完之后的组外框按像素重合时也画。可以跨格，可以按整数比例缩放，也可以水平、垂直翻转，或绕中心转 90 度的倍数。子矩形也可以绕自己的中心转 90 度的倍数。子矩形的水平或垂直翻转不改变这块纯色。组合可以再套一层，换算从内到外。里层也可以绕中心转 90 度。里层和外层可以同时绕中心转 90 度。锚点组合还可以绕中心转非直角：先缩放并翻转，再绕外框中心旋转，用公开 GDI+ 画真实旋转矩形，不拿外接框铺色。编组里画不了的对象仍让整表失败。未编组的图片或形状这一刀画不了时，在锚点框画报错占位，整表继续。占位不是官方像素。

没有描边的纯色矩形转 90 度的倍数，或做水平、垂直翻转时，按锚点上的外接矩形铺色。线是 `noFill` 时，虚线、斜接和隐藏线不画。其它角度仍让整表失败。

行或列 `hidden` 为真时不占像素，其余格子接上。整行或整列都隐藏时，这一边只留 1 像素白。条件格式的区域碰到隐藏行或隐藏列时，整表失败。

`sheetView` 的 `rightToLeft` 为真，且没有条件格式、没有自动筛选时：无文字则整图水平翻转；有拉丁/CJK 文字时先翻转非文字层，再在翻转后的格子坐标正写（不 Unicode 反序、不镜像字形）。`readingOrder` 为 2，或文本含强 RTL 文种，仍让整表失败。

### exportSlideImage

调用方给出源 pptx、幻灯片 id 和本地目标路径。库打开包，按 `p:sldSz` 取像素。可选整数 `dpi`（24 到 600）按该分辨率原生换算；省略或 96 与现有出图一致。页底用本页、版式或母版上没有颜色变换的纯色，没有或画不了时铺白。然后按文档顺序画 PNG（可按 xfrm 旋转或水平/垂直翻转；视频或音频的海报 PNG 同样画，含 1x1 海报放大），以及 JPEG、GIF、BMP、TIFF、WebP（各平台，GIF 只取第一帧），以及 Windows 上的 EMF 和 WMF、不透明的两种纯色预设图案填充、形状和图片上可解析的外阴影（偏移、模糊、颜色、不透明度和缩放或倾斜）、常见发光、常见垂直映像（含缩放或倾斜）、常见柔化边缘、常见内阴影和预设阴影（含缩放或倾斜的预设，以及它们与外阴影的简单组合；接近 Office，残差不自动标通过）、直线、折线和弯曲连接符上已覆盖的效果同样会画、连接符上的形状填充会忽略、连接符线条上的两停点线性渐变、正交正面相机下的顶棱台和常见挤出侧壁、可见的底棱台、透视挤出锥体、常见三维材质、连接符挤出或正面棱台、带预览图的 OLE 对象、InkML 墨迹、SmartArt 图示、SmartArt 的 drawing 缓存、带常见描边和正文的组织图或循环图、矩形、圆角矩形和椭圆（可按 xfrm 绕框中心旋转，并支持水平/垂直翻转）、常见多边形预设（三角形、菱形、箭头、星形等）、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见标注、常见装饰或立体预设（心形、罐头、立方体、笑脸、云、波浪、折角、条纹箭头、弯曲箭头、牌匾、泪滴、禁止吸烟、太阳、月亮、棱台、图文框、缎带、双波浪、云形标注），以及按官方路径定义画出的常见圆环箭头（左、右、左右）、U 形或弯曲箭头、括号和大括号、弦形和楔形、其余星形、数学运算符、其余常见流程图预设、卷轴和缎带、动作按钮、齿轮、印章、选项卡形、漏斗和图表标记等、以及较简单的自定义路径（move/line/cubic/quad/arc/close，可带公式）、两色直线渐变、水平或垂直的直线（可带透明度，画在矩形、圆角矩形和椭圆上）、形状上的图片填充（未旋转的矩形、圆角矩形和椭圆，以及旋转或翻转的矩形、椭圆、圆角矩形和已列出的预设形状，均支持拉伸、平铺和非负 fillRect 内缩）、形状里的文字（含 `a:br` 换行后的后续行）、簇状或堆积（含百分比堆积）柱形图和条形图、普通或堆积折线图、带标记的散点图、普通或堆积（含百分比堆积）面积图、普通饼图、圆环图、带标记雷达图、气泡图、高低收盘股价图、三系列曲面图、复合饼图和纯色单元格的表。堆积柱形或条形图需 overlap 为 100 且 invertIfNegative 为 0；百分比堆积还需数值轴最小 0、最大 1 和 0% 刻度。堆积面积在 Excel leftover 中需 valAx 的 crossBetween 为 midCat；幻灯片上 crossBetween 为 between 时按类目中心槽位出图，与类目标签和跌落线同一套横坐标。堆积折线的标记须为 none。圆环图只画单系列且 holeSize 在 10 到 90。雷达图只画 radarStyle 为 marker。散点图的 x 须为数值。股价图只画三系列高低收盘且带 hiLowLines、没有涨跌柱。曲面图只画三系列非线框。复合饼图只画 pie-of-pie 的缺省末三项拆分。幻灯片上还会尽量画出仅改 grouping 的堆积柱/面积/折线、holeSize 为 5 的圆环、standard/filled 雷达、条形复合饼、常见柱+折线（以及柱+面积、条+折线、折线+面积、堆积柱+折线、平滑折线组合、三包装、条+面积、折线+条、面积+条、折线+柱、面积+折线、条+柱、柱+条，或四包装柱+折线+面积+条，或柱+散点、柱+饼组合，以及次坐标轴上的柱+面积、面积+折线、条+面积、折线+面积、面积+柱、条+柱、折线+柱、折线+条、面积+条或柱+条，三包装带次轴（含柱+面积+折线），或没有隐藏次分类轴的双数值轴编码（两个 valAx、一个 catAx，含柱+面积、折线+面积或柱+折线），含 insertChart 默认写出的柱形坐标轴+barDir=bar 布局）组合图、带官方式涨跌柱的高低收盘或开高低收股价图、成交量股价图（vhlc/vohlc）、以及网状三维曲面或网状等高线、官方可导出的三维柱/折线/面积/饼图、三维柱或三维饼上的可见数值标签、ChartEx 漏斗、瀑布、树状图、旭日图、簇状柱形、帕累托或箱须图（按 insertChart 编码画短横标，不是统计四分位箱），以及面积、饼、散点或柱+折线组合上的可见 showVal 数据标签，饼图 showCatName / showPercent（及二者组合），柱形或折线 showCatName，showSerName 与 showLegendKey（色块在有文字的标签左侧；仅 showLegendKey 时官方不单独画出色块），次轴组合上的系列标签，环形/复合饼/气泡/雷达/股价上的可见数据标签（曲面 showVal 官方无点标签，只让图表画出），三维柱或三维饼上的 showSerName（三维 showLegendKey 色块不发明），以及带可见标签时的 showLeaderLines（不发明引导线路径），柱形、条形或散点图上的类目轴或数值轴标题（柱形和散点的数值轴标题、以及条形的类目轴标题逆时针旋转 90°），以及官方式线性、对数、指数、乘幂、多项式或移动平均趋势线（线性、对数、指数、乘幂或多项式可带接近官方的 dispEq/dispRSqr 公式；线性可按 c:forward/c:backward 前后延伸；不发明「线性 (系列名)」等本地化图例项）和 y 向或 x 向 fixedVal、stdErr、stdDev、percentage 或 cust 误差线（含簇状柱形和条形），簇状条形的对数数值轴，柱形数值轴的 c:dispUnits 缩放（不发明「千」等本地化单位标题），以及堆积柱形或条形上的官方式系列线。线性趋势线可带 c:intercept 强制截距；同一系列可同时有 x 向和 y 向误差线。同一系列可有多条趋势线；包内 c:name 可作为图例项（不发明「线性 (S1)」等本地化文案）；复合饼可按 splitType=pos（最后 splitPos 个点）、val（值严格小于 splitPos）、percent（占比×100 严格小于 splitPos）或 cust（c:secondPiePt 下标）分到第二饼或第二柱；柱形、折线或条形图上的 dateAx 可按 Excel 序列数格式化为 yyyy-mm-dd 类目标签（等距分类槽，不发明连续时间轴）；趋势线可带官方式实线 c:spPr（纯色 a:ln，或不带填充的线宽，用默认墨色，不发明本地化图例）；误差线、降线或高低线也可带官方式实线 c:spPr；气泡图 showNegBubbles 可画出负 y 的气泡（不发明负尺寸空心画法）；气泡图 bubble3D 可按相同二维位置和大小加接近的高光（不是 view3d 投影）；面积系列可带官方式 a:gradFill（在绘图区矩形上采样，省略 a:lin 时按水平默认，不发明路径渐变）；包裹或系列上的个别 dLbl 可在系列默认关闭时只画出该点的 showVal（不发明未打开的系列名或类目名）；折线涨跌柱可带官方式实心 upBars/downBars 填色（缺省仍用白/黑）；堆积折线或面积上的空跌落线从堆顶落到坐标轴；散点上的 dropLines 官方并不画，幻灯片只接受该元素、不发明跌落线；柱或条系列可带官方式 a:gradFill（在柱条自身矩形上采样，省略 a:lin 时按水平默认，不发明路径渐变）、官方式图案填充或 noFill；百分比堆积折线或面积上的空跌落线从 100% 堆顶落到坐标轴；散点上的空 hiLowLines 或空涨跌柱官方并不画，幻灯片只接受这些元素、不发明高低线或涨跌柱；堆积柱或条上带官方式实线 spPr 的 serLines 按该颜色和线宽连接堆顶（不发明其它线型）；簇状柱或条的个别 dPt 可带官方式实心、线性渐变（在该柱条矩形上采样，省略 a:lin 时沿用水平默认）、图案填充或 noFill；堆积或百分比堆积柱或条系列也可带同样的官方式填充；幻灯片可画出图表区或绘图区上显式写出的纯色、官方式图案或官方式线性渐变填色（缺省仍透明，不画 Excel 圆角外框，不把解析扩回全量 read_frame_with），也可带官方式不透明实线 a:ln（直角描边，不发明圆角）；折线或散点系列标记的 a:noFill 按空心描边画出；簇状柱或条系列可带官方式实线 a:ln 描边；气泡 sizeRepresents=w 按包内尺寸做相对宽度（标签开关关闭时不发明尺寸标签）；类目轴同时写 crosses=autoZero 与 crossesAt 时，幻灯片按 crossesAt 画交叉（与官方只写 crossesAt 相同），簇状条形同样按该交叉画条，Excel leftover 仍拒绝该组合；散点 scatterStyle=line 官方与 lineMarker 相同，幻灯片按连线散点接受该包装、不发明无标记样式（scatterStyle=none 官方无法打开，仍拒绝）；类目轴 tickLblPos=none 时隐藏类目标签、保留刻度线；tickLblPos=high 时数值标签放在远端、类目标签放在绘图区顶部（tickLblPos=low 官方与缺省相同，不发明）；tickLblSkip 按每隔 n 个类目显示标签；坐标轴上的官方式实线 a:ln 只给已有 1px 轴线着色，不发明虚线、复合线或线宽对齐；数值轴 crosses=min 官方与缺省侧相同，幻灯片接受以免跳过该图；crosses=max 把数值轴和标签放到远端；Excel leftover 仍拒绝非 autoZero 的数值轴 crosses，也不发明数值轴 crossesAt；数值轴或簇状条形数值轴 majorGridlines 上的官方式实线 a:ln 只给已有 1px 网格着色，不发明虚线或线宽对齐；类目轴 majorGridlines 在类目中心画 1px 竖向网格，簇状条形则在类目中心画 1px 横向网格（Excel leftover 仍拒绝该编码），其上的官方式实线 a:ln 同样只着色、不发明线宽对齐；簇状柱、折线或面积图的类目轴 orientation=maxMin 会颠倒类目顺序并把数值轴放到远端；类目轴 delete=1 在簇状柱、折线、面积图和簇状条形上隐藏类目轴线和标签（与 tickLblPos=none 保留轴线不同；Excel leftover 仍忽略或拒绝该编码）；簇状柱或折线 valAx crossBetween=midCat 把首尾类目放在绘图区边缘（复用面积图 midCat 槽），簇状条形 midCat 沿类目方向同样把首尾类目放在边缘并裁切首尾条，堆积或百分比堆积的柱、条和折线 midCat 复用同一类目中心槽，Excel leftover 仍拒绝柱形、折线和条形 midCat；散点图 x/y 轴 orientation=maxMin 按已有数值映射翻转坐标，delete=1 隐藏该轴线和标签，面积图 valAx delete=1 与气泡图 x/y 轴 delete=1 同样隐藏该轴线和标签，堆积或百分比堆积的柱、条、折线和面积图 valAx delete=1 同样隐藏该轴线和标签，orientation=maxMin 按已有数值映射翻转坐标，这些图上的 showVal（不写显式 dLblPos）按已有堆积标签位置出图，堆积柱、条、折线和面积图 valAx logBase=10 按已有对数刻度出图，普通面积图 valAx logBase=10 与散点图 x/y 轴 logBase=10 同样按已有对数映射出图，幻灯片上对数轴可与 showVal 同时出图（柱、条、折线、面积，含堆积），dLbl numFmt formatCode=0.00（配合 showVal，含簇状或堆积柱）按两位小数出图、formatCode=0.0 按一位小数出图、formatCode=0.000 按三位小数出图，幻灯片上簇状柱形图 valAx numFmt formatCode=0.000（sourceLinked=0）按三位小数刻度出图，幻灯片上散点图系列可带官方式 a:prstDash（沿已有虚线笔），堆积或百分比堆积折线系列 c:smooth=1 按已有平滑折线出图，幻灯片上面积图系列可带官方式 a:prstDash（沿已有虚线笔，含簇状、堆积与百分比堆积），Excel leftover 仍拒绝散点、面积、气泡或堆积轴反向或删除以及堆积可见数值标签、堆积或面积或散点对数坐标、对数轴上的可见数值标签、非常规 numFmt、散点虚线笔、堆积或百分比堆积平滑折线以及面积虚线笔；柱或条形 dLblPos=inBase/ctr、折线 dLblPos=t/ctr/l/b、散点 dLblPos=t/ctr/l/b 与气泡 dLblPos=t/b 的可见数值标签按接近官方的位置出图，Excel leftover 仍拒绝这些位置；饼或圆环系列可带官方式 a:gradFill（省略 a:lin 时按水平默认，在饼图正方形上采样）或官方式 a:pattFill（含单个 dPt；按已有图案规则在画布像素上采样，不发明扇区描边）；气泡系列的 a:noFill 不画气泡（标签开关关闭时不发明尺寸标签）；折线包装 c:smooth=1 且系列 smooth=0 时官方不画曲线，幻灯片只接受该包装、不发明平滑线。均接近 Office，残差保持待审，不自动标通过。缺省图表区透明，透出幻灯片底色。xlsx 的既有出图门限不变。其它还不能画的不完整或未列出图表变体会跳过该图表，不再因此整页失败。不是 InkML 的 contentPart 会跳过该对象，不再因此整页失败。平铺、带颜色变换或不对齐的 `blipFill` 不再静默跳过，整页失败。单元格文字按 run 的字号来画；没写字号时用 18 磅，并按单元格边距靠左靠上。缺字体时用主题 minor。中等样式 2 - 强调 1 的首行加粗、白字。幻灯片上的簇状柱形图不画 Excel 的圆角外框。有标题时，绘图区比 Excel 再低 7 像素。右侧图例按 GDI+ 默认排版宽度留空，类目槽不用字形前进宽度来撑。纯色矩形的 `flipH` 和 `flipV` 不改变像素框。后画的盖住先画的。半透明椭圆叠在已画像素上，描边只留外接矩形外侧的一圈。超出页面的部分裁掉。包不写回。像素不进 inspect。对不齐的 `srcRect` 裁剪也会绘制。未知的 `spTree` 子节点和无法解码的图片会跳过；其它绘制错误可能使整页失败。xlsx 与 docx 直接拒绝。

椭圆和圆角矩形可按 `a:xfrm/@rot` 绕框中心旋转，并支持 `flipH` / `flipV`。已覆盖的填充、描边和外阴影随形状一起转。未旋转（以及仅翻转的纯色）仍走原来的设备路径；旋转或需要翻转渐变方向时走软件覆盖，接近 Office，残差不自动标通过。已列出的预设形状（三角形、箭头、星形等）以及旋转或翻转的矩形、椭圆和圆角矩形也可画两停点线性渐变（含非直角）和多停点 `circle`/`rect`/`shape` 路径渐变（`a:path`），以及 `blipFill`（简单拉伸、平铺或非负 `fillRect` 内缩），按局部框取样，接近 Office，残差不自动标通过。

SmartArt 有 drawing 缓存时按缓存画。没有缓存时按 uniqueId 专用回退画；对不上的再按算法族画通用方块。库插入的 `default` 与 `cycle2` 走专用回退。Word 无缓存时复用同一套专用回退。像素不写回包。

没有描边的实心矩形，填充也可以是没有颜色变换的 `schemeClr`。线写成 `noFill` 时，旁边的虚线和空的效果列表不画。取色和页底同一套配色表、主题槽。带了颜色变换，或主题里没有这一档，整页失败。

组合里已经会画的对象，子矩形先绕自己的中心转 90 度的倍数，再按 `layoutCheck` 的组合换算落到幻灯片坐标后取像素。子矩形的直角可以和组合自己的直角或翻转叠在一起。子矩形自己的水平或垂直翻转不改变这块纯色。组合可以再套一层，换算从内到外。里层也可以绕中心转 90 度。里层也可以水平翻转，外层保持原样。里层和外层可以同时绕中心转 90 度。组合可以绕中心转任意角度，也可以水平或垂直翻转。90 度倍数仍走原来的整数换算；其它角度把组内已覆盖的形状和图片绕中心旋转后贴回，溢出组合外框的部分可能被裁切。

普通簇状柱形图的数值轴主网格线可按 59.7 契约取主题色。基础主题走母版关系。色板按图表、幻灯片、基础主题的已验证顺序选择。色表按图表、幻灯片、版式、母版选择。该网格线的 `lumMod` 与 `lumOff` 按通道计算。只给已有网格着色，不改 Excel、Word 或其它图表元素。

幻灯片普通二维饼图在共享绘制器中处理 `outEnd`、点级显隐、factor 位移和部分引导线。59.6 的标签位置和折线覆盖仍有偏差。Excel 与 Word 不使用这条路径。

`a:srcRect` 四边落到整像素，且裁完宽高等于目标像素时，原样拷贝这块原图。百分比在像素中间，或裁完还要缩放，整页失败。

本页有 `p:bg` 就用本页，否则用版式，再否则用母版。`schemeClr` 按配色表取主题色。`bgRef` 只认没有变换的 `phClr` 纯色档。`idx` 为 `0` 或 `1000` 时铺白。`showMasterSp` 不改变页底。

母版和版式上已经会画的对象画在本页内容下面。本页 `showMasterSp` 为假时不画。版式 `showMasterSp` 为假时不画母版上的对象。没写这个属性时照样画。

### exportPageImage

调用方给出源 docx、页 id 和本地目标路径。库打开包，按节的 `w:pgSz` 取像素，把没有字的那一页画成白图。可选整数 `dpi`（24 到 600）按该分辨率原生换算；省略或 96 与现有出图一致。可选布尔 `includeSupported` 只改失败文案，不改出图结果。空段按 Calibri 11 磅的单倍行距分页。包不写回。像素不进 inspect。有字、表格、图或行距对不上，则失败。xlsx 与 pptx 直接拒绝。

## 硬约束

- 自己实现 OPC。不要把 `office_oxide` 写进 `Cargo.toml`，不要加它的 git 子模块，不要在仓库里放它的源码目录。
- 查规范用 `standards/md/` 的章节索引。
- xlsx 单元格见 ECMA-376 §18.3.1.4，公式见 §18.3.1.96 与 §18.17，共享字符串见 §18.4，计算属性见 §18.2.2。
- 工作表图与 `graphicFrame` 见 §20.5，图表部件见 §21.2，透视表见 §18.10。线程化批注见 MS-XLSX §2.1.17 / §2.1.18 / §2.3.7 / §2.6.203–2.6.207，占位批注见 ECMA-376 §18.7。
- docx 主文档见 §11.3.10，段落见 §17.3.1.22，样式见 §17.7，页眉页脚见 §17.10，批注见 §17.13，编号见 §17.9，域见 §17.16，图表见 §21.2。
- SmartArt / diagram 见 §21.4，`w14:paraId` 见 MS-DOCX §2.6.2.3，`commentEx` 见 MS-DOCX §2.5.3.1。
- pptx Presentation 部件见 §13.3.6，幻灯片见 §13.3.8 与 §19.3，页名单见 §19.2.1.34，自定义放映见 §19.2.1.5–19.2.1.7。
- 形状与文本框见 §19.3.1.45 / §19.3.1.51，图片 `p:pic` 见 §19.3.1.37，`cNvPr` 见 §19.3.1.12，`p:graphicFrame` 见 §19.3.1.21。
- 嵌入对象 `p:oleObj` 见 §19.3.2.4，Zoom 见 MS-PPTX §2.2.15 / §2.9–2.11，备注页见 §13.3.5 与 §19.3.2，讲义母版见 §19.3.1.24。
- 现代批注见 MS-PPTX 2018/8（`p188:cmLst` / `p188:authorLst`）。包结构见 §9 与 §12.2。
- 不实现 Excel 计算引擎、PowerPoint 放映引擎。SmartArt 版式算法要做：按布局 uniqueId 和可见点算出形状框、连接线和文字位置，apply / create 写成 drawing 缓存，只读 PNG 优先画这份缓存。不追求与 Office 逐像素一致。Word 整页排版不一次做完。只读 PNG 出图已放开：金样用 Office 16.0 导出，按实测容差比较，不把像素写回包，也不塞进 inspect。能和 Word 逐页对上像素的页面才画，对不上的版面报未实现。像素差在绘制引擎里修。对照脚本只标红区，不改输出，也不靠放宽容差过关。不接受把整棵 `<p:timing>` 当 JSON 写入。
- 不支持 `.doc`、`.xls`、`.ppt`。
- XML 编辑是手术刀：不认识的命名空间、属性、子元素，只要没被当前 op 点到，就原样保留。

## 实现时允许的依赖（文档约定，代码阶段再写入 Cargo.toml）

库可以依赖常见的 ZIP 与 XML crate，例如 `zip`、`quick-xml`、`serde`、`serde_json`。xlsx / docx 写保护哈希可用 `sha2`、`getrandom`、`base64`。
簇状柱形图、簇状条形图、普通折线图、带标记的散点图、普通面积图和普通饼图的 PNG 用 `png` 编码。外框是半径 14 的圆角。类目轴和数值轴都画主刻度、次刻度，刻度穿过轴线。数值轴横坐标是 9 加最宽刻度字宽再加 11。图里没写字体时，Windows 上用 GDI+ 的 AntiAliasGridFit 画 10 磅「等线」，标题加粗。别处用 `fontdue` 的 Calibri。没有这套字体时仍画柱和网格，不调用 Office。
禁止依赖任何把整份 Office 文档建成自己那套对象模型、再整包写出的高层 Office crate。

## 阶段边界

xlsx 与 docx 第一期已做完，人工打开见 [checklist-xlsx.md](checklist-xlsx.md)、[checklist-docx.md](checklist-docx.md)。
pptx 第一期实现已落地，人工打开见 [checklist-pptx.md](checklist-pptx.md)。
