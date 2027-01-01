# 浏览器演示

日期：2026-11-10

这是临时页面，不是新的领域动作。领域 JSON 仍以各契约分册为准。绑定只调用 `run_bytes`。

页面在 `demo/web`。绑定在 `crates/ooxp-wasm`。推到 `main` 后，`.github/workflows/pages.yml` 编出 wasm 并发布到 GitHub Pages。

页面标题是 Office Open XML Patch。页头的描述和关键词包含 `office-edit`、`xlsx-edit`、`docx-edit`、`pptx-edit`，以及 `office-edit-mcp`、`xlsx-edit-mcp`、`docx-edit-mcp`、`pptx-edit-mcp`。标题下面写明这是 ooxp 的 WebAssembly 示例。页面可以在中文和 English 之间切换，示例请求里的可见文字跟着切换。请求框提交时，若 JSON 没写 `locale`，页面按当前界面语言写入 `zh` 或 `en`。介绍页说明支持的格式。演示文稿那一卡顺带写了一句：支持写入动画。页面也说明文件如何写入目录、MCP 接入，以及按最新 GitHub Release 拼出的下载地址。下载里有 TypeScript 包 `ooxp-v<版本>-wasm.tar.gz`。许可证仍是 Business Source License 1.0。每种格式两份请求：一份创建，一份就地修改。请求可以改。当前标签会换成对应的按钮颜色。每种格式还可以导出 PNG，并立刻在页面上预览。

示例写这些文件：

- `ooxp-example-销售经营看板.xlsx`
  - 两张数据表加一张说明
  - 总览有 KPI、月度公式、数据条、色阶、冻结窗格、筛选、柱状图，以及购物车/奖杯嵌入图标
- 说明表含贴纸旋转/翻转与祥云水平翻转对照
  - 区域明细有色阶
  - 修改格是 `cell:总览!A1` 和 `cell:总览!C10`
  - 英文界面写成 `ooxp-example-sales.xlsx`，工作表「总览」写成 Overview
- `ooxp-example-经营分析报告.docx`
  - 页眉页脚、水印、页边、标题层级、混排、项目符号和带底纹表格
  - 柱状图、公式、行内循环图示、环形图、字距、拼音、控件、脚注、尾注、批注和交叉引用
  - 正文嵌入增长示意图片；另有一节用不对称贴纸和祥云演示旋转、水平翻转与垂直翻转（图片在 `demo/web/samples/media`，create 的 `file` 指向该相对路径）
  - 修改段是 `para:00000001`
  - 英文界面写成 `ooxp-example-report.docx`
- `ooxp-example-产品战略发布.pptx`
  - 五页。切换分别是淡入、左推、下擦、左覆盖和向内缩放
- 封面嵌入产品晶体展台图；目录页含贴纸旋转/翻转与祥云水平翻转对照
  - 封面和结束页进页自动播放
  - 目录每单击展开一张议题卡
  - 数据页单击后出图，目标页单击后出表
  - 修改形状是 `slide:1/shape:7`
  - 英文界面写成 `ooxp-example-strategy.pptx`

修改请求不写 `output`，结果覆盖 `path`。目录里还没有该文件时，修改会失败。


## 导出预览

每种格式都可以在页面上导出 PNG，并立刻显示。不必先授权目录。可以预览刚才在会话里用 create 或 apply 得到的包，也可以用文件选择器打开本地的 .docx、.xlsx、.pptx。库和 WASM 的 `run_bytes` 接受五种出图的可选 `dpi`（24 到 600；省略按 96）。演示页只给工作表预览提供 `dpi` 输入，并且只在格式是 xlsx、且填写值不是 96 时把 `dpi` 写进请求。幻灯片和文档页预览不提供该输入，请求里也不写 `dpi`，因此走库的缺省 96。页面也不写 `tilePx` 或 `includeSupported`。

预览的是会话里刚创建或修改得到的文件，也可以选择本地文件。库尚未实现的绘制会按错误显示出来，这是后续要补齐的部分。浏览器里的 wasm 没有 Windows GDI+，带文字的页面也可能受影响。这是库的近似预览，不是和 Office 逐像素相同。若已授权目录，也可以把当前这张 PNG 写进去。

- 幻灯片预览缩放带透明像素的嵌入图片时，按预乘透明度插值，再合成到页底。
  普通、旋转及翻转图片使用同一采样规则。不缩放时保留原像素。
- 文档页预览改变字宽时，按目标像素与字形像素的横向重叠面积计算覆盖率。
  这不会改变文字基线；`scale: 100` 仍使用未缩放路径。不改变 `DATE` 域的求值规则。

## 本地目录

必须先授权一个目录。页面不下载。运行结果只按 `path` 或 `output` 写进这个目录，旁边列出目录里的文件，并标出这次新增或改过的名字。
inspect、help、`layoutCheck` 和 apply 的 `dryRun` 返回 JSON。页面把这份 JSON 显示在状态区，不写文件。

- 只能读写这一个目录，路径相对该目录，不能带盘符，也不能含 `..`
- 文件正被 Word、Excel 或 PowerPoint 打开时，浏览器会报缓存状态已变。页面改写成「文件被占用」，请先关掉那个程序再写入
- 库不按路径读磁盘。页面读出字节交给 `run_bytes`，再把结果写回去。create 示例里的 `file` 若以 `samples/media/` 开头，页面会先 fetch 这些随站发布的图片并 put_file，再调用 run_bytes
- 绑定在缺包时不自己拼错误，交给 `run_bytes`。同一失败与库门口一样，码是 `InvalidField`，文案是「缺少文件字节」
- 绑定在请求省略 `locale` 时，错误文案默认英文，与 [errors.md](errors.md) 相同
- 浏览器要有目录选择接口。没有时，页面提示换新版 Chrome 或 Edge，并用 `https` 或 `localhost` 打开
- 授权句柄存在这个站点的 IndexedDB 里。刷新后权限还在就接着用，掉了要点「恢复授权」
- 目录已经打开时，「取消授权」会忘掉这次保存的句柄。浏览器自己记住的站点权限还在，下次选同一目录可能不再询问

## 时钟

`wasm32` 上库没有系统时间和随机数。绑定在创建会话时用页面的 `Date` 和 `crypto.getRandomValues` 装入。进程号固定为 1。

压缩包上的部件时间不走这个时钟。`zip` 的 `time` 特性会在取默认时间时调用系统时钟，`wasm32` 上没有，所以浏览器里打出来的包用 1980-01-01。本机命令行仍用系统时间。

## 本地打开

在 `demo/web` 下先编出 `pkg/`，再起一个本机 http 服务。不要双击 html。

```text
cargo build -p ooxp-wasm --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/ooxp_wasm.wasm --out-dir demo/web/pkg --target web
```

`wasm-bindgen` 命令行的版本必须和 `crates/ooxp-wasm` 里锁定的 `wasm-bindgen` 相同。当前是 `0.2.127`。

样式表、页面脚本、三份示例 JSON、wasm 胶水脚本和 wasm 本体的地址都带 `__OOXP_BUILD__`。发布打包时把它换成当次的 UTC 时间戳，格式是 `YYYYMMDDHHMMSS`。同一次发布只用这一个值。本地打开不替换，占位符本身也是固定的。赞赏码在 jsDelivr 上，地址自带版本，不走这个占位符。
