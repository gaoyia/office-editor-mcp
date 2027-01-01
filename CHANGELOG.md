# 变更记录

从 0.1.3 起，每次发布在这里写这一版改了什么。更早的版本不补。

## 0.2.7

本版包含未能发布的 0.2.6 中的全部改动。

- 修正 PowerPoint SmartArt 无缓存出图的跨平台测试。带文字的节点仍检查指定位置的填色，但不再因单个取样点被字形覆盖而失败。
- SmartArt 插入后写出 drawing 缓存。改字、改点、改布局、改尺寸、改锚点、改色板或改样式后，按当前宿主框和布局重写缓存。layout 解不出时报错，不再用空 uniqueId。
- Word 页图、幻灯片和工作表出图在没有 drawing 缓存时，按已支持的布局画出 SmartArt。工作表画不出时在锚点框画报错占位，整表继续。
- Excel 普通饼图可以画右侧手动图例。叠加图例不占用绘图区。簇状柱形图图例可以画主题实底。
- PowerPoint 普通饼图补上外侧标签、单点布局和折线引导线。簇状柱主网格按有效主题取色。无字单表，以及 Medium Style 1 和 Medium Style 4，补上默认网格。
- PowerPoint 连接符、WMF、墨迹、漏斗曲线、整数倍率图案画刷、透明 PNG 和若干细描边按已测规则修正。
- Word 页图按页面盒规则换算 PNG 画布。正文最小行距、跟段与孤行、表格样式条带按已测规则修正。
- Word 页图对能认出的对象尽量画出 PNG。像素可以与 Word 有残差，不再因为对不上像素就整页失败。这一版覆盖默认字号、多 run 显式换行、反向省略号、合字括号、文本框、形状、连接线、组合、OLE 预览、3D 海报、墨迹、注内图表和 SmartArt、渐变或图片页面背景、装订线和镜像边距。
- Excel 外部引用求值改走调用方提供的文件字节。相对路径相对源工作簿目录。另存和 `dryRun` 用同一目录。
- 命令行 `help` 在省略 `locale` 时跟随 `--lang`。浏览器绑定缺包和默认错误语言与库门口一致。演示页显示 JSON 结果，并在省略时写入界面语言。
- `exportSheetImage` 拒绝对话表和宏表。`insertDocPartContent` 把词汇表里被引用的关系和媒体一并拷进主文档。图案页底带 `shadeToTitle` 时铺白。
- 对照官方导出的残差保持待审，不自动标通过。

## 0.2.6

发布检查未通过，未生成 Release。改动随 0.2.7 发布。

## 0.2.5

- 修复 PowerPoint 导出 PNG 时，圆角矩形的简单不透明实线与填充之间露出页底的问题。直边和圆弧改由一条闭合轮廓绘制。
- 轴对齐时，四边位置和线宽按设备像素取整，右边和下边按起点加长度后再取整。带简单实线时，填充与描边共用这个外接框。
- 大于零的线宽至少画 1 个输出像素。默认居中描边。`algn="in"` 让描边留在轮廓内侧。无填充的边不画，导出不改写源包。
- 简单实线的抗锯齿接近 PowerPoint，这一版不声明逐像素一致。

## 0.2.4

- 修复 PowerPoint 导出 PNG 时，直角矩形上不足 1 像素的不透明实线描边消失的问题。这类描边按 1 设备像素绘制。恰好 1 或 2 像素的描边仍按原规则。无填充的边不画。
- 在 Windows 上，普通形状里原字体没有的独立符号会另找字体。U+2300–U+23FF 试 Cambria，U+2700–U+27BF 试 Segoe UI Symbol。带组合标记、变体选择符或 ZWJ 的整行不换字体。表格、SmartArt、Excel、Word 和非 Windows 不换。
- PowerPoint 形状描边的 `width` 写明单位是 EMU。`12700` 是 1 磅，`25400` 是 2 磅，不能填 `1` 表示 1 磅。
- 宋体和微软雅黑普通形状文字的竖直位置这一版仍走原来的算法。

## 0.2.3

- Excel 普通形状可以读写原生圆角。形状和文本框可以设置纯色、线性渐变或无填充。
- Word 普通形状和文本框可以读写原生圆角，并设置纯色、线性渐变或无填充。文本框里的文字仍可编辑。
- Excel 单元格和命名样式可以读写线性渐变与路径渐变。修改一个单元格不会改写其他格共用的原样式。
- PowerPoint 形状可以用 `adj` 读写原生圆角。自定义路径仍只用于 PowerPoint。
- PowerPoint 的 SmartArt 出图补上缓存形状、连线、箭头、项目符号、文字位置和轮廓。画不了的对象仍让整页失败。
- MCP 提示词要求进度页在进入后自动播放整组动画，避免每个对象都要点击一次。
- Excel 单元格渐变，以及 Excel 与 Word 的这批形状填充，不扩大 PNG 出图范围。

## 0.2.2

- 修复 PowerPoint 圆角矩形导出 PNG 时亚像素线宽的实线边框消失的问题。
- 修复 PowerPoint 形状文字的位置和换行：圆角矩形文字按预设矩形内缩，显式空行计入高度，中文和拉丁文字混排时可在中文字符间折行。
- 在中英文 MCP 提示词中加入 PowerPoint 视觉设计指引，明确风格、配色、版式和装饰素材的选择。用户未指定的细节由模型自行决定，默认直接生成。
- 指引模型让幻灯片进页即有可读内容，将后续对象动画按讲解节奏分组，并在适合时使用持续动态装饰。生成后可用 `inspect` 核对动画时间轴。

## 0.2.1

- Word 和 PowerPoint 出图继续补齐此前未实现的文字、段落、表格、形状和页面效果。画不了的仍让整页失败。
- 修复 PowerPoint 导出时部分图表被跳过的问题，恢复堆积对数图表及其数值标签的绘制。
- Excel 图表出图补上散点、气泡、雷达、股价、曲面、三维图、组合图和 ChartEx 等子类型，并修正自动数值轴、组合图、自动标题、类别刻度和锚点。
- Excel 工作表和图表出图按请求的 dpi 做原生换算。
- 浏览器预览修正透明图片缩放后丢失或留下异色边缘，以及 Word 字宽放大后横笔断开。
- 修正 WebAssembly 发布包的初始化入口，使浏览器可以按文档调用 `await init()`。
- 对照官方导出的残差保持待审，不自动标通过。

## 0.2.0

- `exportPageImage` 已按官方 Word 16 Export typo 画出有字页：单节或多节拉丁或东亚文字（缩进、段距、对齐、显式行距、页眉页脚等），表（网格、单元格边距、`single`/`nil` 边、单元格 shd/themeFill 填到网格线、合并与可落地的表样式），OMML 公式（用 Cambria Math 的数学斜体字形），以及按 extent 缩放的 inline PNG。画不了的仍让整页失败。不改包，像素不进 inspect。细节与限制见 `docs/json-contract.md`。
- 无 `tblCellMar`/`tcMar` 的默认表不再发明 108 twip 左右边距；官方 Export 与页边齐平。显式 `tblCellMar` 仍按解析结果应用。
- 公式里的拉丁或希腊斜体字母按 Cambria Math 数学斜体字母表画出，不再用正文字体斜体面。
- 单元格 shd / themeFill 纯色填到单元格网格线，边框叠在填色之上。不把官方 PDF 的 1 通道色差或表线抗锯齿拟合成填色。官方未上色的带填色不发明。
- 文字已覆盖合同写明的斜体、大小写、小型大写、字距、颜色、缺省 11 磅上标下标、字符缩放等排法；官方 Export 无痕迹的部分属性按忽略处理。
- `exportSlideImage` 覆盖范围扩大：已落地的形状填色、渐变、阴影、useBgFill、style fillRef、连接线与线端，更多图表与坐标轴标签，以及 Light / Medium / Dark 等表样式的带色、网格和 lastRow 等。画不了的仍让整页失败。限制见合同。
- 对照官方栅格的残差保持待审，不自动标通过。

## 0.1.7

- 新增只读动作 `exportChartImage`。按图表 id 把 xlsx 簇状柱形图画成 PNG。不改包，像素不进 inspect。
- 新增只读动作 `exportSparklineImage`。按迷你图组 id 把一条折线画成 PNG。不改包，像素不进 inspect。
- 新增只读动作 `exportSheetImage`。按工作表 id 把已用区域画成 PNG。格子按 Excel 复制为图片的 100% 尺寸，不乘工作表缩放。不改包，像素不进 inspect。
- 新增只读动作 `exportSlideImage`。按幻灯片 id 把页底、PNG、矩形、圆角矩形、椭圆、两色渐变、形状文字、簇状柱形图和纯色单元格的表写成图。画不了的对象让整页失败。不改包，像素不进 inspect。
- 新增只读动作 `exportPageImage`。按页 id 把没有字的 Word 页写成 PNG。有字、表格和图还不画。不改包，像素不进 inspect。
- `exportSheetImage` 与 Excel 16.0 差 0 的范围包括：关掉网格、隐藏行列、没有文字时的从右到左翻转、图案、虚线双线和点划线、主题色亮度、没有描边的纯色矩形和不缩放的 PNG、整像素裁剪、纯色组合的缩放旋转和翻转、两层组合、公式条件格式的纯色和已对齐边框、非负柱形迷你图。斜线边框、单元格渐变、图标集、负数数据条和要缩放的裁剪仍不画。
- `exportSlideImage` 与 PowerPoint 16.0 差 0 的范围补上母版形状、整像素裁剪、没有颜色变换的主题色矩形和页底，以及纯色组合的旋转、翻转和两层嵌套。描边外角、线条、连接符、渐变页底和图片页底仍不画。
- `exportChartImage` 在图内没有数值缓存时改读格子。簇状柱形图的字形灰度仍未与 Excel 差 0。
- `create` 和会改公式的 `apply` 在写完后求值，能算的写入缓存 `<v>`。算不了的不写新缓存，也不删已有的 `<v>`。可以新建数据表公式。
- 求值覆盖逻辑、信息、数学与三角、文本、日期、统计、查找与引用、数据库、财务和工程里有 Excel 16.0 样本的函数。没有连接的多维数据集函数写入 `#N/A`。
- 依赖都能排进顺序时写出 `/xl/calcChain.xml`。有环、数据表、解析不了，或用了 `INDIRECT` / `OFFSET`，就删掉这条链。
- 图表系列可以写三维引用，或能落到格子上的定义名。求出格子后重写数值缓存。
- 能确定的透视版式会把合计写进 `sheetData`。多个列字段再同时加多个行字段或多个值时，仍留给 Excel。`GETPIVOTDATA` 按已经写入的透视格子回答。
- inspect 的条件格式在能判断时带 `hits`。数据验证在能判断时带 `results`。这两项不写回文件。
- 迷你图在范围是一张表上的连续区域时，inspect 带 `values`，取已经写入的格子缓存。
- xlsx 顶层批注可以改 `visible`、`width`、`height`。按格子的行、列找到 Note。
- 窗体控件可以 `setFormControl`、`insertFormControl`、`deleteFormControl`。认按钮、复选框和下拉。
- 只有 `legacyDrawingHF` 的旧式页眉图可以单独查看，并用 `replaceLegacyPicture`、`deleteLegacyPicture` 换图或删除。
- 工作表背景用 `setSheetBackground`、`deleteSheetBackground`。媒体走 picture 关系，不进 drawing。
- `setCell` 的 limits 写明：不要把共享公式的从属格当成主格来写。
- 说明分成中文 `README.zh-CN.md` 和英文 `README.md`，并换上三份演示示例。

## 0.1.6

- `help` 里 xlsx 单元格的 `font`、`fill`、`border`、`align` 指向 `cellFont`、`cellFill`、`cellBorder`、`cellAlign`，不再指向整条 `setCellStyleOp`。
- `shapePaint` 按 `solid`、`grad`、`blip` 分成三支。`grad` 不收 `color`，`blip` 不收 `alpha`。
- `help` 写明：docx 图表省略 `kind` 时为 `anchor`，绕排为 `square`。表的 `style` 是 `style:` 加上 `styleId`。`after` 从 1 起，`0` 表示插在第一段之前。
- `createRequest` 的 `required` 包含 `path`。
- `ooxp --help` 写明 `mcp`、stdout 与 stderr。新增 `ooxp --version`。

## 0.1.5

- `help` 不带参数时，`ask` 是可原样提交的完整请求，每条都带 `action`。
- `help` 打开定义或操作时，单独的 `$ref` 只展开一层，里面的 `$ref` 仍只留定义名。完整请求 schema 在 `docs/json-schema/request.schema.json`。
- create 的帮助写明：目标路径已存在则覆盖。改已有内容仍用 `apply`。
- `setParaText` 与 `setShapeText` 的 limits 写明：只留第一个有字的 run 上已有的字符格式，其余 run 清掉。
- pptx create 的 limits 写明：`slides` 为空则生成一页空文本框，某一页 `shapes` 为空则生成一个空文本框。create 不写画布尺寸，建好后用 `setSlideSize`。
- pptx 形状 id 写明：该宿主 `p:spTree` 的 `cNvPr/@id` 是 `1`，不是形状。新建形状至少从 `2` 起。
- xlsx create 单元格的 `font`、`fill`、`border`、`align` 与 `setCellStyle` 使用同一份字段。填充色的字段名是 `fg`。
- 形状的 `align`、`textAnchor`、`underline`、`prst` 在 schema 里是封闭词表。连接线的几何名不在形状 `prst` 里。
- inspect 的 limits 写明：不带 `scope` 只返回名单。xlsx 公式格的 `value` 是包内缓存，没有缓存则为 `null`，库不算。
- `cellColor.rgb` 写明：6 位或 8 位，写入时改为大写，6 位前面补 `FF`。
- docx 段落的 `num` 写明：从 1 起，指向 `document.numberings` 的下标。
- 对图表工作表带 `sheet` 和 `range` 读单元格时，错误指出改用 `scope.charts`，不要带 `range`。
- pptx 建表说明写明：格子对象没有字号、颜色、加粗。改文字用 `setTableCellText`，改字色用 `setShapeFormat`。
- README 写明预编译包在 GitHub Releases，Windows 用 `Get-FileHash` 对照 `SHASUMS256.txt`。没有 `win32-arm64`。`--lang` 省略时错误文案是英文。

## 0.1.4

- 已从 crates.io 撤回，由 0.1.5 代替。变更内容见上一节。

## 0.1.3

- `help` 的 `name` 为 `inspectScope` 且带了 `format` 时，只返回该格式认的键。不带 `format` 时仍返回 `chooseFormat`，不给字段表。
- `apply` 失败时，错误可以带 `objectId` 和 `objectName`。`objectId` 是该条操作的 `id`。`objectName` 只在该条操作顶层有字符串 `name` 时出现。`path` 仍指向入参字段。
- `apply` 可以写 `dryRun: true`。各条操作仍在内存里执行，成功时返回 `opsApplied` 和标脏的部件名 `parts`，不写盘。
- 新增只读动作 `layoutCheck`。它检查 pptx 每页形状的包围盒、越界、重叠和文字溢出估算，不写文件，也不生成图片。
- pptx 的 `setPageBackground` 可以写本页背景，纯色、两停点渐变或图片。`color` 为 `null` 时删掉背景。
- pptx 的 `setShapeFill` 可以写透明度、渐变和图片填充。
- pptx 的 `insertShape` 和 `insertPicture` 可以用 `index`、`before` 或 `after` 指定图层。create 的图片可以用 `index`。
- pptx 形状的坐标可以为负。连接线和图片的坐标仍从 0 起。
- pptx 的 create 可以在 `shapes` 里直接写预设几何、坐标、尺寸、填充和线条。这些都省略时，缺省文本框与上一版字节相同。
- 命令行压缩包的根上直接是可执行文件和 `LICENSE`，不再套同名目录。Release 另外附上同一份 `LICENSE`。`SHASUMS256.txt` 包含这份许可证和各个压缩包。
