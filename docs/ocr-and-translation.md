# OCR and translation

**English** | [简体中文](zh-CN/ocr-and-translation.md)

## Text recognition

By default Mark Shot recognizes text locally with PP-OCRv5 models running on the built-in MNN
inference engine. With the local engine no image leaves your machine, and no separate runtime,
Python or external OCR program is involved. Ordinary screenshots never load the models.

### First use

The inference engine is built in, so only language models are needed. Models are never downloaded
automatically; the OCR panel shows a download button, the size and the progress for each pack.

| Resource | Content |
| --- | --- |
| Inference engine | Built-in MNN runtime (no separate download required) |
| Language models | Latin, Cyrillic, Arabic, Greek, Chinese and Japanese, Korean, or Thai (verified by SHA-256) |

Downloads can be cancelled and resumed, and remain open when managed from
**Settings → OCR → Manage language packs** so multiple language packs can be installed or removed
in one session. Once installed, OCR works offline. For optional Vulkan GPU acceleration when
building from source, see [Installation](installation.md).

If direct GitHub downloads are slow or blocked, configure an HTTP/HTTPS mirror prefix (such as
`https://ghfast.top/` or `https://gh-proxy.com/`) on the OCR settings page, in
`[ocr].download_mirror`, or through `MARK_SHOT_OCR_MIRROR`. Mirror failures fall back to direct
GitHub automatically, and every downloaded model file is verified against its pinned SHA-256
digest.

### Starting recognition

| From | How |
| --- | --- |
| Command line | `mark-shot --ocr`, then select a region |
| Editor | Press `O`, or use the OCR button on the action toolbar |
| Pinned image | Right-click menu: **Copy Image Text** or **Text Selection Copy** |

Enable **Settings → Pins & frames → Select text automatically in new pins** to recognize new
pinned images and drag to select text after recognition completes. The option is off by default
and requires installed OCR resources. Its configuration key is `[pinned].auto_text_selection`.

### Result window

Recognition opens a separate result window.

- **Text page.** The recognized text is editable, with undo and redo. `Ctrl+C` copies the
  selection and `Ctrl+Shift+C` copies everything.
- **Image page.** The original region; scroll to zoom, drag to pan, double-click to reset.
- **Table page.** Shown when recognized content forms rows and columns (from local grid detection
  or HTML/Markdown tables returned by cloud OCR). Cells are editable; drag across cells, click or
  drag row and column headers, click the top-left corner, press `Ctrl+A` or use `Shift+Arrow` to
  select multiple rows and cells. `Ctrl+C` copies the selected range as TSV, and the copy menu
  exports the selection or full table as TSV, CSV, Markdown, HTML or LaTeX (`tabular`).
- **Formula page.** Shown when mathematical formulas are detected (for example from DeepSeek OCR
  equation blocks or LaTeX math expressions). Displays a readable Unicode preview alongside an
  editable LaTeX source box, with one-click copy as raw LaTeX, inline (`$...$`), display
  (`$$...$$`), `\[...\]` or all formulas.
- **Translation.** Translates the text into the target language next to the original.

The capture process exits once the result window is ready, so the models do not stay in memory.

To select text directly on the screenshot instead of opening the window:

```toml
[ocr]
result_panel = false
```

### Engine options

```toml
[ocr]
download_mirror = ""      # optional HTTP/HTTPS GitHub mirror prefix
threads = 4
mode = "on-demand"        # on-demand | at-launch | daemon
device = "auto"           # auto | cpu | gpu; used by the daemon
daemon_idle_secs = 900    # 0 keeps the daemon running
```

| Mode | Behaviour |
| --- | --- |
| `on-demand` | The engine is built when OCR is first used in a capture. Default |
| `at-launch` | The engine is built at every launch |
| `daemon` | A background process keeps the engine ready and exits after the idle time |

Local model OCR is the default on every platform (`ocr.engine = "paddle"`). Windows also supports
an explicit **Windows OCR** choice using installed system OCR language packs. Existing `ask` and
`system` settings are preserved and can be changed on the OCR settings page.

The system engine reuses its recognizer and enlarges small text regions. Recognition is cancelled
after fifteen seconds with guidance to use local models. System language packs and the WinRT
service still affect recognition quality.

### DeepSeek OCR API

Recognition can also be delegated to the DeepSeek OCR API instead of the local models. Pick the
engine in **Settings → OCR**; the page shows the cloud fields or the local model fields to match.

```toml
[ocr]
engine = "deepseek"

[ocr.deepseek]
api_key = ""                                      # or MARK_SHOT_DEEPSEEK_API_KEY
endpoint = "https://api.deepseek.com/v1/tools/ocr"
purpose = "rich_layout_recognition"
```

The service returns each page as `<|ref|>`/`<|box|>` marked text with boxes normalized to 0–1000,
which Mark Shot maps back onto the capture. Equation blocks and HTML/Markdown tables returned by
`rich_layout_recognition` are parsed automatically for the **Formula** and **Table** pages. Boxes
are block level, so every block is split into one selectable row per text line. Unlike local
recognition, each scan uploads the cropped region and is billed per page by the service. If the
layout pass finds no text, or splits a UI screenshot into hundreds of repeated fragments, Mark Shot
retries with `text_recognition` and lays the plain text rows evenly over the region, which costs a
second page. Without an API key the engine reports an error instead of silently falling back to the
local models.

## Translation

Translation is available in three places: the translate button in the editor, which translates the
text inside the selection; the OCR result window; and the menu of a pinned image.

Text is sent to a service only when you start a translation. Opening the settings window sends
nothing.

### Services

| Service | Needs |
| --- | --- |
| Bilibili Index-Translate | Nothing; this is the default when no other service is configured |
| OpenAI Chat Completions, or any compatible endpoint | Address, API key, model |
| OpenAI Responses | Address, API key, model |
| Anthropic Messages | API key, model |
| Gemini | API key, model |
| Tencent Machine Translation | Secret ID, secret key, region |
| Baidu Translate | App ID, key |
| Youdao Translate | App key, app secret |
| Custom command | A command that performs the translation |

### Setting up a service

1. Open **Settings → Translation**.
2. Choose the target language and the service.
3. Fill in the address and credentials. Each field is saved separately.
4. For model-based services, click **Query models** to list the models of the endpoint, or type a
   model name.

Keys are masked on screen but stored as plain text in the configuration file. To keep a key out of
the file, set it in the environment instead:

| Service | Variables |
| --- | --- |
| OpenAI-compatible | `MARK_SHOT_LLM_API_BASE`, `MARK_SHOT_LLM_API_KEY`, `MARK_SHOT_LLM_MODEL` |
| Gemini | `MARK_SHOT_GEMINI_API_BASE`, `MARK_SHOT_GEMINI_API_KEY`, `MARK_SHOT_GEMINI_MODEL` |
| Anthropic | `MARK_SHOT_ANTHROPIC_API_KEY`, `MARK_SHOT_ANTHROPIC_MODEL` |
| Tencent | `MARK_SHOT_TENCENT_SECRET_ID`, `MARK_SHOT_TENCENT_SECRET_KEY`, `MARK_SHOT_TENCENT_REGION` |
| Baidu | `MARK_SHOT_BAIDU_APP_ID`, `MARK_SHOT_BAIDU_APP_KEY` |
| Youdao | `MARK_SHOT_YOUDAO_APP_KEY`, `MARK_SHOT_YOUDAO_APP_SECRET` |

The file stores the general choice in `[translation]`:

```toml
[translation]
target_language = "Simplified Chinese"
provider = "auto"
command = ""
```

### Model options

Two switches apply to model-based services:

- **Request thinking off** asks the model not to reason before answering. Not every model
  supports this; turn the switch off if the service rejects the request. When **Extra request
  body** already sets a thinking control field such as `reasoning_effort`, `thinking`,
  `enable_thinking` or `chat_template_kwargs`, Mark Shot does not inject the default parameter.
- **Filter thinking tags** removes `<think>` blocks from the answer. It is on by default.

**System prompt** and **User prompt** accept multiline templates. They support `{{to}}` and
`{{from}}` (plus `{{target_language}}` and `{{source_language}}`); the user prompt can also use
`{{segments}}` for the ID-mapped JSON or `{{text}}` for plain text. Leaving the user prompt empty
keeps the built-in ID-mapped JSON request; a custom prompt without JSON is returned as plain text
and matched to the segments. Placeholders from Immersive Translate such as `{{title_prompt}}`,
`{{summary_prompt}}`, `{{terms_prompt}}` and `{{imt_style_guide}}` are removed. Empty prompts reset
to the defaults.

**Extra request body** accepts a multiline JSON object merged into the request, for parameters
such as `temperature` or `reasoning_effort`. The model, the text to translate and the response
mode cannot be replaced this way.

```json
{ "temperature": 0.1 }
```

API addresses accept either a base URL or a complete endpoint, including Gemini
`:generateContent` URLs. OpenAI-compatible responses may return message content as text or as an
array of text content blocks.

For Tencent Machine Translation policy changes and an evaluation of alternative services, see
[Translation alternatives](translation-alternatives.md).
