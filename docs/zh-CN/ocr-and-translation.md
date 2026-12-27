# 文字识别与翻译

[English](../ocr-and-translation.md) | **简体中文**

## 文字识别

Mark Shot 默认使用内置 MNN 推理引擎运行 PP-OCRv5 模型在本地识别文字。图片不会离开本机，
无需额外下载推理库，也不调用 Python 或外部识别程序。普通截图不会加载模型。

### 首次使用

推理引擎已内置在程序中，首次使用只需按需下载语言模型。程序不会自动下载，文字识别面板会为每个语言包提供下载按钮并显示体积与进度。

| 资源 | 内容 |
| --- | --- |
| 推理引擎 | 内置 MNN 引擎（无需单独下载运行库） |
| 语言模型 | 拉丁文、西里尔文、阿拉伯文、希腊文、中文与日文、韩文、泰文（下载后校验 SHA-256） |

下载支持取消与断点续传；从**设置 → 文字识别 → 管理语言包**打开时，窗口保持常驻，可连续安装或移除多个语言包。
安装完成后即可离线使用。从源码构建时如需启用 Vulkan GPU 加速，见[安装说明](installation.md)。

直连 GitHub 速度较慢时，可在文字识别设置页面、`[ocr].download_mirror` 或环境变量
`MARK_SHOT_OCR_MIRROR` 中配置 HTTP/HTTPS 镜像前缀（如 `https://ghfast.top/` 或
`https://gh-proxy.com/`）。镜像请求失败时程序自动回退直连 GitHub，且所有模型文件均强制校验固定
SHA-256 摘要。

### 开始识别

| 入口 | 方法 |
| --- | --- |
| 命令行 | 运行 `mark-shot --ocr` 后框选区域 |
| 编辑器 | 按 `O`，或点击动作工具栏的文字识别按钮 |
| 贴图 | 右键菜单中的**复制图片文字**或**拖选复制文字** |

在**设置 → 贴图与外框 → 贴图后自动启用划词选择**中开启选项，新贴图会自动识别，识别完成后
可直接拖动选字。该选项默认关闭，需要已安装的识别资源；配置键为 `[pinned].auto_text_selection`。

### 结果窗口

识别完成后打开独立的结果窗口。

- **文字页。** 识别出的文字可以编辑，支持撤销和重做。`Ctrl+C` 复制所选内容，`Ctrl+Shift+C` 复制全文。
- **原图页。** 显示原始区域，滚轮缩放，拖动平移，双击复位。
- **表格页。** 识别结果构成多行多列（包括本地表格排列检测以及云端识别返回的 HTML/Markdown 表格）时显示。单元格可以编辑；支持鼠标拖选单元格、点击或拖选行号与列标、点击左上角全选、`Ctrl+A` 与 `Shift+方向键` 进行多行多格选择。`Ctrl+C` 以 TSV 格式复制所选区域，复制菜单支持将所选区域或整表复制为 TSV、CSV、Markdown、HTML 或 LaTeX（`tabular`）。
- **公式页。** 识别结果包含数学公式（如 DeepSeek OCR 返回的公式块或 LaTeX 数学表达式）时显示。上方展示可读 Unicode 预览，下方提供可编辑的 LaTeX 源码，并支持一键复制为纯 LaTeX、行内公式（`$...$`）、行间公式（`$$...$$`）、`\[...\]` 或复制全部公式。
- **翻译。** 把文字翻译为目标语言，译文显示在原文旁。

结果窗口就绪后截图进程随即退出，模型不会继续占用内存。

如果希望直接在截图上选择文字，不打开结果窗口：

```toml
[ocr]
result_panel = false
```

### 引擎选项

```toml
[ocr]
download_mirror = ""      # 可选 HTTP/HTTPS GitHub 下载镜像前缀
threads = 4
mode = "on-demand"        # on-demand | at-launch | daemon
device = "auto"           # auto | cpu | gpu，仅常驻进程使用
daemon_idle_secs = 900    # 设为 0 时常驻进程不退出
```

| 模式 | 行为 |
| --- | --- |
| `on-demand` | 在一次截图中首次使用文字识别时创建引擎，默认值 |
| `at-launch` | 每次启动时创建引擎 |
| `daemon` | 由后台进程保持引擎就绪，空闲超过设定时间后退出 |

所有平台默认推荐**本地模型 OCR**（`ocr.engine = "paddle"`）。Windows 也可明确选择
**Windows 系统 OCR**，使用系统已安装的 OCR 语言包。已有的 `ask` 或 `system` 配置保持原值，
可以在设置的文字识别页面修改。

系统引擎复用识别对象，小型文字选区会适度放大。系统识别超过十五秒会取消并提示切换本地模型；
缺少语言包时会显示安装指引。系统语言包和 WinRT 服务状态仍会影响识别效果。

### DeepSeek OCR API

也可以把识别交给 DeepSeek OCR 接口，而不使用本地模型。在**设置 → OCR** 里切换引擎，
页面会按所选引擎显示云端字段或本地模型选项。

```toml
[ocr]
engine = "deepseek"

[ocr.deepseek]
api_key = ""                                      # 或使用 MARK_SHOT_DEEPSEEK_API_KEY
endpoint = "https://api.deepseek.com/v1/tools/ocr"
purpose = "rich_layout_recognition"
```

接口按页返回带 `<|ref|>`/`<|box|>` 标记的文本，坐标归一化到 0–1000，Mark Shot 会按原图尺寸映射回截图；
`rich_layout_recognition` 返回的公式块与 HTML/Markdown 表格会自动解析至结果窗口的**公式页**和**表格页**。
区块框会按文字行数切成可逐行选择的区域。与本地识别不同，每次识别都会上传裁剪后的区域，并按页计费。
如果排版识别在截图里找不到文字，或把界面截图拆成大量重复碎片，会再用 `text_recognition` 识别一次，
把纯文本行按等高铺在区域上，这一路会多消耗一页。未配置 API Key 时该引擎直接报错，不会静默回退到本地模型。

## 翻译

翻译有三个入口：编辑器中的翻译按钮，用于翻译选区内的文字；文字识别结果窗口；贴图的右键菜单。

只有主动发起翻译时，文字才会发送到翻译服务。打开设置窗口不会发送任何内容。

### 翻译服务

| 服务 | 所需信息 |
| --- | --- |
| 哔哩哔哩 Index-Translate | 无；未配置其他服务时默认使用该服务 |
| OpenAI Chat Completions 及兼容接口 | 地址、密钥、模型 |
| OpenAI Responses | 地址、密钥、模型 |
| Anthropic Messages | 密钥、模型 |
| Gemini | 密钥、模型 |
| 腾讯机器翻译 | Secret ID、Secret Key、地域 |
| 百度翻译 | 应用编号、密钥 |
| 有道翻译 | 应用 Key、应用密钥 |
| 自定义命令 | 一条执行翻译的命令 |

### 配置服务

1. 打开**设置 → 翻译服务**。
2. 选择目标语言和服务。
3. 填写地址和凭据，每个字段单独保存。
4. 对于基于模型的服务，点击**查询模型**可以列出该接口提供的模型，也可以直接输入模型名称。

密钥在界面上以遮蔽形式显示，但在配置文件中以明文保存。如果不希望把密钥写入文件，可以改用环境变量：

| 服务 | 变量 |
| --- | --- |
| OpenAI 兼容接口 | `MARK_SHOT_LLM_API_BASE`、`MARK_SHOT_LLM_API_KEY`、`MARK_SHOT_LLM_MODEL` |
| Gemini | `MARK_SHOT_GEMINI_API_BASE`、`MARK_SHOT_GEMINI_API_KEY`、`MARK_SHOT_GEMINI_MODEL` |
| Anthropic | `MARK_SHOT_ANTHROPIC_API_KEY`、`MARK_SHOT_ANTHROPIC_MODEL` |
| 腾讯 | `MARK_SHOT_TENCENT_SECRET_ID`、`MARK_SHOT_TENCENT_SECRET_KEY`、`MARK_SHOT_TENCENT_REGION` |
| 百度 | `MARK_SHOT_BAIDU_APP_ID`、`MARK_SHOT_BAIDU_APP_KEY` |
| 有道 | `MARK_SHOT_YOUDAO_APP_KEY`、`MARK_SHOT_YOUDAO_APP_SECRET` |

配置文件的 `[translation]` 保存通用选择：

```toml
[translation]
target_language = "Simplified Chinese"
provider = "auto"
command = ""
```

### 模型选项

基于模型的服务有两个开关：

- **请求关闭思考**要求模型不经推理直接作答。并非所有模型都支持该参数；服务拒绝请求时请关闭这个开关。
  当**请求体扩展**已设置 `reasoning_effort`、`thinking`、`enable_thinking`、`chat_template_kwargs`
  等思考控制字段时，Mark Shot 不再注入默认参数。
- **过滤译文中的思考标签**移除回答中的 `<think>` 块，默认开启。

**系统提示词**与**用户提示词**支持多行模板，可使用 `{{to}}`、`{{from}}`（以及
`{{target_language}}`、`{{source_language}}`）；用户提示词还可使用 `{{segments}}` 引用带编号的
JSON 分段，或用 `{{text}}` 引用纯文本。用户提示词留空时继续使用内置的编号 JSON 请求；自定义
提示词未返回 JSON 时按纯文本处理并匹配到各分段。沉浸式翻译的 `{{title_prompt}}`、
`{{summary_prompt}}`、`{{terms_prompt}}` 与 `{{imt_style_guide}}` 占位符会被移除。留空即可恢复
默认提示词。

**请求体扩展**接受多行 JSON 对象，并将其合并到请求中，可用于设置 `temperature`、
`reasoning_effort` 等参数。模型、待翻译的文字和响应模式不能通过这种方式替换。

```json
{ "temperature": 0.1 }
```

接口地址既可以填基础地址，也可以填完整端点，包括 Gemini 的 `:generateContent` 地址。
OpenAI 兼容接口的返回内容既可以是字符串，也可以是文本内容块数组。

腾讯机器翻译的政策变化及替代服务评估见[翻译替代方案](translation-alternatives.md)。
