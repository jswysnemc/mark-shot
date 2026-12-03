//! 【文字识别】【公式提取】从云端多模态 OCR 文本中提取 LaTeX 公式、生成多格式复制文本与可读 Unicode 预览

/// 【文字识别】【公式分隔样式】记录识别出的公式在原文中的原始呈现形态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaStyle {
    Inline,
    Display,
}

/// 【文字识别】【公式条目】保存去边界后的规范 LaTeX 源码与原始行内/块级样式
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaItem {
    pub latex: String,
    pub style: FormulaStyle,
}

/// 【文字识别】【公式导出格式】提供面向 Markdown、LaTeX 与纯源码的一键复制选项
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaFormat {
    RawLatex,
    InlineDollar,
    DisplayDollar,
    LatexBlock,
    AllDisplay,
}

impl FormulaFormat {
    /// 【文字识别】【格式文案】无参数，返回当前公式复制格式的界面标签
    pub fn label(self) -> &'static str {
        match self {
            Self::RawLatex => "Copy raw LaTeX",
            Self::InlineDollar => "Copy as inline formula ($...$)",
            Self::DisplayDollar => "Copy as display formula ($$...$$)",
            Self::LatexBlock => "Copy as LaTeX block (\\[...\\])",
            Self::AllDisplay => "Copy all formulas ($$...$$)",
        }
    }
}

/// 【文字识别】【公式格式化】按 format 将单条 latex 或全部 formulas 转换为可直接粘贴的公式文本
pub fn format_export(latex: &str, all: &[FormulaItem], format: FormulaFormat) -> String {
    let body = latex.trim();
    match format {
        FormulaFormat::RawLatex => body.to_owned(),
        FormulaFormat::InlineDollar => format!("${body}$"),
        FormulaFormat::DisplayDollar => format!("$$\n{body}\n$$"),
        FormulaFormat::LatexBlock => format!("\\[\n{body}\n\\]"),
        FormulaFormat::AllDisplay => all
            .iter()
            .map(|item| format!("$$\n{}\n$$", item.latex.trim()))
            .collect::<Vec<_>>()
            .join("\n\n"),
    }
}

/// 【文字识别】【公式提取】扫描 OCR 文本 text，按出现顺序提取全部有效 LaTeX 公式并去重嵌套边界
pub fn extract(text: &str) -> Vec<FormulaItem> {
    let mut items = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        // 1. 【文字识别】【公式提取】跳过反斜杠转义的普通美元符号 \$
        if bytes[i] == b'\\' && i + 1 < bytes.len() && bytes[i + 1] == b'$' {
            i += 2;
            continue;
        }
        // 2. 【文字识别】【公式提取】优先匹配块级 $$...$$
        if text[i..].starts_with("$$")
            && let Some(rel_end) = find_unescaped(&text[i + 2..], "$$")
        {
            let raw = text[i + 2..i + 2 + rel_end].trim();
            if !raw.is_empty() {
                items.push(FormulaItem {
                    latex: raw.to_owned(),
                    style: FormulaStyle::Display,
                });
            }
            i = i + 2 + rel_end + 2;
            continue;
        }
        // 3. 【文字识别】【公式提取】匹配 LaTeX 块级 \[...\] 与行内 \(...\)
        if text[i..].starts_with("\\[")
            && let Some(rel_end) = text[i + 2..].find("\\]")
        {
            let raw = text[i + 2..i + 2 + rel_end].trim();
            if !raw.is_empty() {
                items.push(FormulaItem {
                    latex: raw.to_owned(),
                    style: FormulaStyle::Display,
                });
            }
            i = i + 2 + rel_end + 2;
            continue;
        }
        if text[i..].starts_with("\\(")
            && let Some(rel_end) = text[i + 2..].find("\\)")
        {
            let raw = text[i + 2..i + 2 + rel_end].trim();
            if !raw.is_empty() {
                items.push(FormulaItem {
                    latex: raw.to_owned(),
                    style: FormulaStyle::Inline,
                });
            }
            i = i + 2 + rel_end + 2;
            continue;
        }
        // 4. 【文字识别】【公式提取】匹配独立数学环境 \begin{equation|align|gather|multline|eqnarray}[*]
        if text[i..].starts_with("\\begin{")
            && let Some((end, body)) = match_math_env(&text[i..])
        {
            items.push(FormulaItem {
                latex: body,
                style: FormulaStyle::Display,
            });
            i += end;
            continue;
        }
        // 5. 【文字识别】【公式提取】严格匹配单美元行内公式 $...$，避免误把价格 $5 和 $10 识别成公式
        if bytes[i] == b'$'
            && let Some((end, body)) = match_inline_dollar(&text[i..])
        {
            items.push(FormulaItem {
                latex: body,
                style: FormulaStyle::Inline,
            });
            i += end;
            continue;
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }

    items
}

/// 【文字识别】【边界查找】在 text 中查找首个未被反斜杠转义的 delimiter 字节偏移
fn find_unescaped(text: &str, delimiter: &str) -> Option<usize> {
    let mut offset = 0;
    while let Some(pos) = text[offset..].find(delimiter) {
        let abs = offset + pos;
        let backslashes = text[..abs]
            .bytes()
            .rev()
            .take_while(|&b| b == b'\\')
            .count();
        if backslashes.is_multiple_of(2) {
            return Some(abs);
        }
        offset = abs + delimiter.len();
    }
    None
}

/// 【文字识别】【数学环境】若 slice 以受支持的 LaTeX 数学环境开头，返回完整消耗长度与源码
fn match_math_env(slice: &str) -> Option<(usize, String)> {
    const ENVS: &[&str] = &[
        "equation",
        "equation*",
        "align",
        "align*",
        "aligned",
        "gather",
        "gather*",
        "multline",
        "multline*",
        "eqnarray",
        "eqnarray*",
        "cases",
    ];
    let after = slice.strip_prefix("\\begin{")?;
    let close_brace = after.find('}')?;
    let name = after[..close_brace].trim();
    if !ENVS.contains(&name) {
        return None;
    }
    let end_tag = format!("\\end{{{name}}}");
    let end_pos = slice.find(&end_tag)?;
    let total = end_pos + end_tag.len();
    Some((total, slice[..total].trim().to_owned()))
}

/// 【文字识别】【行内公式】按 Pandoc/KaTeX 规则校验以 `$` 开头的单行数学表达式，排除货币金额
fn match_inline_dollar(slice: &str) -> Option<(usize, String)> {
    let rest = slice.strip_prefix('$')?;
    let first = rest.chars().next()?;
    if first.is_whitespace() || first == '$' {
        return None;
    }
    let line_end = rest.find('\n').unwrap_or(rest.len());
    let line = &rest[..line_end];
    let close = find_unescaped(line, "$")?;
    if close == 0 {
        return None;
    }
    let inner = &line[..close];
    if inner.ends_with(char::is_whitespace) {
        return None;
    }
    let after_close = line[close + 1..].chars().next();
    if after_close.is_some_and(|ch| ch.is_ascii_digit()) {
        return None;
    }
    if !looks_like_math(inner) {
        return None;
    }
    Some((1 + close + 1, inner.trim().to_owned()))
}

/// 【文字识别】【数学判定】判断行内候选 inner 是否具备数学命令、运算符或单字母变量特征，排除纯数字金额
fn looks_like_math(inner: &str) -> bool {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '%' | ' '))
    {
        return false;
    }
    if trimmed.chars().count() == 1 {
        return trimmed.chars().all(|c| c.is_ascii_alphabetic());
    }
    trimmed.contains('\\')
        || trimmed.contains('^')
        || trimmed.contains('_')
        || trimmed.contains('=')
        || trimmed.contains('+')
        || trimmed.contains('-')
        || trimmed.contains('*')
        || trimmed.contains('/')
        || trimmed.contains('<')
        || trimmed.contains('>')
        || trimmed.contains('{')
        || trimmed.chars().any(is_math_unicode)
}

/// 【文字识别】【数学符号】判断字符 ch 是否属于希腊字母或常见数学运算 Unicode 区段
fn is_math_unicode(ch: char) -> bool {
    matches!(ch as u32, 0x0391..=0x03C9 | 0x2200..=0x22FF | 0x00B1 | 0x00D7 | 0x00F7)
}

/// 【文字识别】【可读预览】将常见 LaTeX 数学命令转换为紧凑 Unicode 预览文本，便于在原生窗口内快速核对
pub fn preview_unicode(latex: &str) -> String {
    let mut text = latex.trim().replace("\r\n", " ").replace('\n', " ");
    // 1. 【文字识别】【可读预览】展开常见双参分式与单参根号命令
    text = expand_binary_command(&text, "\\frac", |a, b| format!("({a})/({b})"));
    text = expand_binary_command(&text, "\\dfrac", |a, b| format!("({a})/({b})"));
    text = expand_unary_command(&text, "\\sqrt", |a| format!("√({a})"));
    for wrapper in [
        "\\text",
        "\\mathrm",
        "\\mathbf",
        "\\mathit",
        "\\operatorname",
        "\\boldsymbol",
    ] {
        text = expand_unary_command(&text, wrapper, |a| a.to_owned());
    }
    // 2. 【文字识别】【可读预览】替换常见希腊字母与数学算子命令
    const SYMBOLS: &[(&str, &str)] = &[
        ("\\infty", "∞"),
        ("\\partial", "∂"),
        ("\\nabla", "∇"),
        ("\\sum", "∑"),
        ("\\prod", "∏"),
        ("\\int", "∫"),
        ("\\oint", "∮"),
        ("\\approx", "≈"),
        ("\\equiv", "≡"),
        ("\\neq", "≠"),
        ("\\ne", "≠"),
        ("\\leq", "≤"),
        ("\\le", "≤"),
        ("\\geq", "≥"),
        ("\\ge", "≥"),
        ("\\pm", "±"),
        ("\\mp", "∓"),
        ("\\times", "×"),
        ("\\div", "÷"),
        ("\\cdot", "·"),
        ("\\cdots", "⋯"),
        ("\\ldots", "…"),
        ("\\rightarrow", "→"),
        ("\\leftarrow", "←"),
        ("\\Rightarrow", "⇒"),
        ("\\Leftarrow", "⇐"),
        ("\\Leftrightarrow", "⇔"),
        ("\\to", "→"),
        ("\\in", "∈"),
        ("\\notin", "∉"),
        ("\\subset", "⊂"),
        ("\\subseteq", "⊆"),
        ("\\cup", "∪"),
        ("\\cap", "∩"),
        ("\\forall", "∀"),
        ("\\exists", "∃"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\delta", "δ"),
        ("\\epsilon", "ε"),
        ("\\varepsilon", "ε"),
        ("\\zeta", "ζ"),
        ("\\eta", "η"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\nu", "ν"),
        ("\\xi", "ξ"),
        ("\\pi", "π"),
        ("\\rho", "ρ"),
        ("\\sigma", "σ"),
        ("\\tau", "τ"),
        ("\\phi", "φ"),
        ("\\varphi", "φ"),
        ("\\chi", "χ"),
        ("\\psi", "ψ"),
        ("\\omega", "ω"),
        ("\\Gamma", "Γ"),
        ("\\Delta", "Δ"),
        ("\\Theta", "Θ"),
        ("\\Lambda", "Λ"),
        ("\\Pi", "Π"),
        ("\\Sigma", "Σ"),
        ("\\Phi", "Φ"),
        ("\\Psi", "Ψ"),
        ("\\Omega", "Ω"),
        ("\\left", ""),
        ("\\right", ""),
        ("\\,", " "),
        ("\\;", " "),
        ("\\quad", " "),
        ("\\qquad", "  "),
    ];
    for &(cmd, sym) in SYMBOLS {
        text = replace_command(&text, cmd, sym);
    }
    // 3. 【文字识别】【可读预览】收拢多余空白
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 【文字识别】【命令替换】仅在 cmd 后不紧跟 ASCII 字母时替换为 sym，避免把 \in 误替换进 \infty
fn replace_command(input: &str, cmd: &str, sym: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let is_alpha_cmd = cmd.chars().last().is_some_and(|c| c.is_ascii_alphabetic());
    while let Some(pos) = rest.find(cmd) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + cmd.len()..];
        let boundary_ok = !is_alpha_cmd
            || !after
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic());
        if boundary_ok {
            out.push_str(sym);
        } else {
            out.push_str(cmd);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// 【文字识别】【单参展开】把形如 `\cmd{arg}` 的单参命令按 format 展开为可读字符串
fn expand_unary_command(input: &str, cmd: &str, format: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(cmd) {
        out.push_str(&rest[..pos]);
        let after = rest[pos + cmd.len()..].trim_start();
        if let Some((arg, next)) = take_braced(after) {
            out.push_str(&format(arg));
            rest = next;
        } else {
            out.push_str(cmd);
            rest = &rest[pos + cmd.len()..];
        }
    }
    out.push_str(rest);
    out
}

/// 【文字识别】【双参展开】把形如 `\cmd{a}{b}` 的双参命令按 format 展开为可读字符串
fn expand_binary_command(input: &str, cmd: &str, format: impl Fn(&str, &str) -> String) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(cmd) {
        out.push_str(&rest[..pos]);
        let after = rest[pos + cmd.len()..].trim_start();
        if let Some((first, rem)) = take_braced(after)
            && let Some((second, next)) = take_braced(rem.trim_start())
        {
            out.push_str(&format(first, second));
            rest = next;
        } else {
            out.push_str(cmd);
            rest = &rest[pos + cmd.len()..];
        }
    }
    out.push_str(rest);
    out
}

/// 【文字识别】【花括号提取】提取以 `{` 开头并正确配对的 `{...}` 内部切片及后续剩余文本
fn take_braced(input: &str) -> Option<(&str, &str)> {
    let body = input.strip_prefix('{')?;
    let mut depth = 1usize;
    for (idx, ch) in body.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&body[..idx], &body[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_display_inline_and_environment_formulas() {
        let text = "已知 $E = mc^2$，且满足：\n$$\\frac{a+b}{2} \\ge \\sqrt{ab}$$\n另有 \\[\\int_0^1 x^2 dx = \\frac{1}{3}\\] 与 \\begin{align}x &= 1\\end{align}";
        let items = extract(text);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].latex, "E = mc^2");
        assert_eq!(items[0].style, FormulaStyle::Inline);
        assert_eq!(items[1].latex, "\\frac{a+b}{2} \\ge \\sqrt{ab}");
        assert_eq!(items[1].style, FormulaStyle::Display);
        assert_eq!(items[2].latex, "\\int_0^1 x^2 dx = \\frac{1}{3}");
        assert_eq!(items[3].latex, "\\begin{align}x &= 1\\end{align}");
    }

    #[test]
    fn ignores_currency_amounts_and_escaped_dollars() {
        assert!(extract("Price is $5 and $10 today.").is_empty());
        assert!(extract("Total cost: \\$20 to \\$30.").is_empty());
        assert!(extract("Budget $100$ is plain text.").is_empty());
    }

    #[test]
    fn formats_exports_and_unicode_preview() {
        let items = vec![
            FormulaItem {
                latex: "\\frac{a}{b} + \\alpha".into(),
                style: FormulaStyle::Display,
            },
            FormulaItem {
                latex: "x^2 + y^2 = r^2".into(),
                style: FormulaStyle::Inline,
            },
        ];
        assert_eq!(
            format_export(&items[0].latex, &items, FormulaFormat::RawLatex),
            "\\frac{a}{b} + \\alpha"
        );
        assert_eq!(
            format_export(&items[0].latex, &items, FormulaFormat::InlineDollar),
            "$\\frac{a}{b} + \\alpha$"
        );
        assert_eq!(
            format_export(&items[0].latex, &items, FormulaFormat::DisplayDollar),
            "$$\n\\frac{a}{b} + \\alpha\n$$"
        );
        assert_eq!(
            format_export(&items[0].latex, &items, FormulaFormat::LatexBlock),
            "\\[\n\\frac{a}{b} + \\alpha\n\\]"
        );
        assert!(
            format_export(&items[0].latex, &items, FormulaFormat::AllDisplay)
                .contains("$$\nx^2 + y^2 = r^2\n$$")
        );
        assert_eq!(
            preview_unicode("\\frac{a}{b} \\le \\sqrt{x} + \\infty"),
            "(a)/(b) ≤ √(x) + ∞"
        );
    }
}
