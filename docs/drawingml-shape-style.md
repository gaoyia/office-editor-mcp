# Excel 与 Word 的原生形状样式

## 圆角

- Excel 的 `workbook.sheets[].shapes[]` 和 `insertShape`、Word 的段落 `shapes[]` 和 `insertShape`，在 `prst` 为 `roundRect` 时可传 `adj`。
- Word 的段落 `textBoxes[]` 和 `insertTextBox` 也可传 `prst: "roundRect"` 与 `adj`。省略 `prst` 时保持矩形文本框。
- `adj` 是 0 到 50000 的整数。半径等于形状短边乘以 `adj / 100000`。省略 `adj` 时使用原生默认值。
- `setShapeGeom` 用 `id` 和 `adj` 修改已有 `roundRect`。传 `adj: null` 恢复默认。其他预设和自定义路径不接受这种调整。
- Excel 可点名工作表或图表工作表上的普通形状。Word 可点名普通形状或文本框。锚点、文字、填充、边线和对象 ID 保持不变。
- `inspect` 仅在相应形状节点有可读的显式圆角调整值时返回 `adj`。Word 文本框为圆角预设时，节点也返回 `prst: "roundRect"`。

## 填充

- Excel 的 `setShapeFill` 可点名普通形状或文本框，Word 的 `setShapeFill` 可点名普通形状。Word 文本框使用 `setTextBoxFill`。
- 上述写入操作接受与 [PPTX 形状填充](json-contract-pptx.md#setshapefill) 相同的 `color`、`fill` 和 `alpha` 规则。Word 文本框使用此接口时不新增图片填充能力。
- `fill` 为 `null` 时写 `a:noFill`。纯色和线性渐变写 `a:solidFill` 与 `a:gradFill`。换填充不改文字、描边、坐标或圆角。
- 普通形状新建和插入、Word 文本框新建和插入也可带 `fill`，接受 `null`、RGB 字符串或 `solid` / `grad` 对象。未给 `fill` 时保持各格式原有默认值。新建和插入不通过这项功能嵌入图片。
- `inspect` 仅在节点的本地填充可读成同一接口支持的纯色或线性渐变时返回 `fill`。主题解析、无法无损表示的颜色变换和图片仍沿用原有读取方式。
- 一张圆角卡片可以用同一个形状承载色带。顶部占 14% 时，设 `ang: 5400000`，让 `0` 和 `14000` 两停点取色带色，让 `14001` 和 `100000` 两停点取底色。
- 可直接运行 [Excel 形状与单元格渐变示例](examples/xlsx-create-native-fills.json) 和 [Word 圆角文本框示例](examples/docx-create-rounded-textbox.json)。

本功能只增加原生文件的读写能力，不扩大 `exportSheetImage` 或 `exportPageImage` 的绘制范围。
