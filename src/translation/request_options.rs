//! 【翻译服务】【请求选项】统一自定义正文、思考开关和正文过滤

use super::{Error, ErrorKind, Provider, Result, Segment, resolve::Llm};
use serde_json::{Map, Value, json};

const OPTIONAL_CONTEXT_VARS: &[&str] = &[
    "{{title_prompt}}",
    "{{summary_prompt}}",
    "{{terms_prompt}}",
    "{{imt_style_guide}}",
];

/// 【翻译服务】【目标规范】按 target 返回非空目标语言名称，缺省沿用简体中文
fn normalized_target(target: &str) -> &str {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        "Simplified Chinese"
    } else {
        trimmed
    }
}

/// 【翻译服务】【占位清理】移除沉浸式翻译可选上下文占位符并折叠多余空行
fn strip_optional_vars(template: &str) -> String {
    let mut rendered = template.to_owned();
    let mut removed = false;
    for var in OPTIONAL_CONTEXT_VARS {
        if rendered.contains(var) {
            rendered = rendered.replace(var, "");
            removed = true;
        }
    }
    if removed {
        let normalized = rendered.replace("\r\n", "\n");
        let mut out = String::with_capacity(normalized.len());
        let mut newlines = 0usize;
        for ch in normalized.chars() {
            if ch == '\n' {
                newlines += 1;
                if newlines <= 2 {
                    out.push(ch);
                }
            } else {
                newlines = 0;
                out.push(ch);
            }
        }
        return out.trim().to_owned();
    }
    rendered
}

/// 【翻译服务】【系统提示渲染】按 template 与 target 替换语言与可选占位符，保留普通文本和 JSON 花括号
pub(crate) fn render_system_prompt(template: &str, target: &str) -> String {
    let to = normalized_target(target);
    let rendered = template
        .replace("{{to}}", to)
        .replace("{{target_language}}", to)
        .replace("{{from}}", "auto")
        .replace("{{source_language}}", "auto");
    strip_optional_vars(&rendered)
}

/// 【翻译服务】【用户提示渲染】按 template、segments 与 target 替换主流模板变量，支持沉浸式翻译语法
pub(crate) fn render_user_prompt(template: &str, segments: &[Segment], target: &str) -> String {
    let to = normalized_target(target);
    let text = segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let segments_json = serde_json::to_string(segments).unwrap_or_else(|_| "[]".into());
    let rendered = template
        .replace("{{to}}", to)
        .replace("{{target_language}}", to)
        .replace("{{from}}", "auto")
        .replace("{{source_language}}", "auto")
        .replace("{{segments}}", &segments_json)
        .replace("{{text}}", &text);
    strip_optional_vars(&rendered)
}

/// 【翻译服务】【扩展校验】按 value 解析对象或 JSON 字符串，返回字段映射；错误不回显原始内容
pub(crate) fn parse_extra(value: Option<&Value>) -> Result<Map<String, Value>> {
    let parsed = match value {
        None | Some(Value::Null) => return Ok(Map::new()),
        Some(Value::String(text)) if text.trim().is_empty() => return Ok(Map::new()),
        Some(Value::String(text)) if text.len() <= 65536 => serde_json::from_str(text).ok(),
        Some(Value::Object(object)) => return Ok(object.clone()),
        _ => None,
    };
    parsed
        .and_then(|value: Value| value.as_object().cloned())
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Configuration,
                "自定义请求体必须是 JSON 对象 / Custom body must be a JSON object",
            )
        })
}

/// 【翻译服务】【递归覆盖】将 extra 合并到 body，返回空值；对象递归覆盖，数组和空值整体替换
pub(crate) fn merge(body: &mut Value, extra: &Value) {
    if let (Some(target), Some(source)) = (body.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            merge(target.entry(key.clone()).or_insert(Value::Null), value);
        }
    } else {
        *body = extra.clone();
    }
}

/// 【翻译服务】【思考冲突】判断 extra_body 是否已显式声明思考控制参数，避免同时下发冲突字段
fn has_thinking_override(extra_body: &Map<String, Value>) -> bool {
    if [
        "reasoning_effort",
        "reasoning",
        "thinking",
        "enable_thinking",
        "chat_template_kwargs",
    ]
    .iter()
    .any(|key| extra_body.contains_key(*key))
    {
        return true;
    }
    extra_body
        .get("generationConfig")
        .and_then(Value::as_object)
        .is_some_and(|config| config.contains_key("thinkingConfig"))
}

/// 【翻译服务】【思考设置】按 config 为 body 增加协议选项，无返回值；extraBody 已自定义思考参数时不重复注入
pub(crate) fn thinking(config: &Llm, body: &mut Value) {
    if !config.disable_thinking || has_thinking_override(&config.extra_body) {
        return;
    }
    let options = match config.provider {
        Provider::Bilibili => json!({"chat_template_kwargs":{"enable_thinking":false}}),
        Provider::OpenAi => json!({"reasoning_effort":"none"}),
        Provider::Responses => json!({"reasoning":{"effort":"none"}}),
        Provider::Anthropic => json!({"thinking":{"type":"disabled"}}),
        Provider::Gemini => json!({"generationConfig":{"thinkingConfig":{"thinkingBudget":0}}}),
        _ => return,
    };
    if config.provider == Provider::Gemini {
        body["generationConfig"]
            .as_object_mut()
            .unwrap()
            .remove("thinkingConfig");
    }
    merge(body, &options);
}

/// 【翻译服务】【思考过滤】从 text 去除成对或未闭合的 think、thinking 标签，返回剩余正文，保留标签外原文
pub(crate) fn filter(text: &str) -> String {
    let mut result = text.to_owned();
    for tag in ["think", "thinking"] {
        let opening = format!("<{tag}>");
        let closing = format!("</{tag}>");
        loop {
            let lower = result.to_ascii_lowercase();
            let Some(start) = lower.find(&opening) else {
                break;
            };
            let end = lower[start + opening.len()..]
                .find(&closing)
                .map_or(result.len(), |offset| {
                    start + opening.len() + offset + closing.len()
                });
            result.replace_range(start..end, "");
        }
    }
    result.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【翻译选项测试】【协议请求】无参数，验证默认服务、必填字段保护及不同思考参数，返回空值
    #[test]
    fn default_and_protocol_options_preserve_translation_input() {
        let automatic = super::super::resolve::service(&json!({}), "auto", &|_| None).unwrap();
        assert_eq!(automatic.provider(), Provider::Bilibili);
        for (id, vendor, pointer, expected) in [
            (
                "bilibili",
                "bilibili",
                "/chat_template_kwargs/enable_thinking",
                json!(false),
            ),
            (
                "openai-compatible",
                "openai",
                "/reasoning_effort",
                json!("none"),
            ),
            (
                "openai-responses",
                "responses",
                "/reasoning/effort",
                json!("none"),
            ),
            (
                "anthropic",
                "anthropic",
                "/thinking/type",
                json!("disabled"),
            ),
            (
                "gemini",
                "gemini",
                "/generationConfig/thinkingConfig/thinkingBudget",
                json!(0),
            ),
        ] {
            let root = json!({vendor:{"apiKey":"test","disableThinking":true,"extraBody":{
                "model":"wrong","messages":[],"input":[],"contents":[],"stream":true,"custom":null}}});
            let super::super::resolve::Service::Llm(config) =
                super::super::resolve::service(&root, &format!("plugin:{id}"), &|_| None).unwrap()
            else {
                panic!()
            };
            let body = super::super::providers::llm::payload(
                &config,
                &[super::super::Segment {
                    id: 3,
                    text: "source".into(),
                }],
                "Japanese",
            );
            assert_eq!(body.pointer(pointer), Some(&expected));
            assert_ne!(body["model"], "wrong");
            if id != "gemini" {
                assert_eq!(body["stream"], false);
            }
            assert!(body.to_string().contains("source"));
        }
    }

    /// 【翻译选项测试】【正文过滤】无参数，验证思考标签、UTF-8 和扩展 JSON 对象，返回空值
    #[test]
    fn reasoning_filter_preserves_unicode_and_json() {
        assert_eq!(
            filter("<THINK>{\"wrong\":1}</THINK>\n{\"translations\":[]}"),
            "{\"translations\":[]}"
        );
        assert_eq!(filter("译文<thinking>private"), "译文");
        assert_eq!(filter("<think>one</think><think>two</think>译文"), "译文");
        assert!(parse_extra(Some(&json!("[]"))).is_err());
        assert!(
            parse_extra(Some(&json!("{\"temperature\":null}"))).unwrap()["temperature"].is_null()
        );
    }

    /// 【翻译选项测试】【模板与兼容】验证沉浸式翻译占位符、完整 Gemini 地址、内容块数组和自由提示纯文本回退
    #[test]
    fn immersive_translate_templates_and_compat_formats_work() {
        let segments = vec![
            Segment {
                id: 0,
                text: "Hello".into(),
            },
            Segment {
                id: 1,
                text: "World".into(),
            },
        ];
        let system = render_system_prompt(
            "Translate to {{to}} (from {{from}}).\n\n{{title_prompt}}{{summary_prompt}}{{terms_prompt}}\n\n{{imt_style_guide}}\nKeep tone.",
            "Japanese",
        );
        assert_eq!(system, "Translate to Japanese (from auto).\n\nKeep tone.");
        let user = render_user_prompt("Translate to {{to}}:\n\n{{text}}", &segments, "Chinese");
        assert_eq!(user, "Translate to Chinese:\n\nHello\nWorld");
        let root = json!({
            "gemini": {
                "apiKey": "k",
                "baseUrl": "https://example.com/v1beta/models/gemini-2.5-flash:generateContent",
                "temperature": 0.0,
                "userPrompt": "Translate to {{to}}:\n\n{{text}}"
            }
        });
        let super::super::resolve::Service::Llm(config) =
            super::super::resolve::service(&root, "plugin:gemini", &|_| None).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            super::super::providers::llm::endpoint(&config),
            "https://example.com/v1beta/models/gemini-2.5-flash:generateContent"
        );
        let body = super::super::providers::llm::payload(&config, &segments, "Chinese");
        assert_eq!(body["generationConfig"]["temperature"], json!(0.0));
        assert!(body["generationConfig"].get("responseMimeType").is_none());
        let text = super::super::providers::model_response::extract_text(
            Provider::OpenAi,
            &json!({"choices":[{"message":{"content":[{"type":"text","text":"```\n你好\n世界\n```"}]}}]}),
            true,
        )
        .unwrap();
        let mapped =
            super::super::response::content_or_plain(Provider::OpenAi, &text, &segments).unwrap();
        assert_eq!(mapped.get(&0).map(String::as_str), Some("你好"));
        assert_eq!(mapped.get(&1).map(String::as_str), Some("世界"));
        assert!(
            super::super::response::content_or_plain(Provider::OpenAi, "only one line", &segments)
                .is_err()
        );
    }

    /// 【翻译选项测试】【思考去重】extraBody 已声明思考控制字段时，不再额外注入协议默认 disableThinking 字段
    #[test]
    fn extra_body_thinking_override_suppresses_conflicting_default() {
        let root = json!({
            "openai": {
                "apiKey": "k",
                "disableThinking": true,
                "extraBody": {"thinking": {"type": "disabled"}}
            }
        });
        let super::super::resolve::Service::Llm(config) =
            super::super::resolve::service(&root, "plugin:openai-compatible", &|_| None).unwrap()
        else {
            panic!()
        };
        let body = super::super::providers::llm::payload(
            &config,
            &[Segment {
                id: 0,
                text: "hi".into(),
            }],
            "Chinese",
        );
        assert_eq!(body["thinking"]["type"], json!("disabled"));
        assert!(body.get("reasoning_effort").is_none());
    }
}
