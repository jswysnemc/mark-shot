//! 【文字识别】【标记表格】解析云端多模态 OCR 输出的 HTML 与 Markdown 表格，重建标准矩形行列

use super::table::Table;

const MAX_COLUMNS: usize = 64;
const MAX_ROWS: usize = 4096;

/// 【文字识别】【表格解析】按 text 依次尝试解析 HTML <table> 与 Markdown 管道表格，返回首个有效矩形表格
pub fn parse(text: &str) -> Option<Table> {
    parse_html(text).or_else(|| parse_markdown(text))
}

/// 【文字识别】【HTML 表格】解析 text 中首个 <table>...</table> 片段，支持 th/td、colspan 与常见实体转义，返回标准表格
pub fn parse_html(text: &str) -> Option<Table> {
    let lower = text.to_ascii_lowercase();
    let table_start = lower.find("<table")?;
    let body_start = lower[table_start..].find('>')? + table_start + 1;
    let table_end = lower[body_start..]
        .find("</table>")
        .map_or(text.len(), |offset| body_start + offset);
    let inner = &text[body_start..table_end];
    let inner_lower = &lower[body_start..table_end];

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cursor = 0usize;
    // 1. 【文字识别】【HTML 表格】逐个定位 <tr> 区块并提取内部单元格
    while let Some(rel_tr) = inner_lower[cursor..].find("<tr") {
        let tr_open = cursor + rel_tr;
        let Some(rel_gt) = inner_lower[tr_open..].find('>') else {
            break;
        };
        let tr_body_start = tr_open + rel_gt + 1;
        let tr_body_end = inner_lower[tr_body_start..]
            .find("</tr>")
            .map_or(inner.len(), |offset| tr_body_start + offset);
        let row = parse_html_row(
            &inner[tr_body_start..tr_body_end],
            &inner_lower[tr_body_start..tr_body_end],
        );
        if !row.is_empty() {
            rows.push(row);
            if rows.len() >= MAX_ROWS {
                break;
            }
        }
        cursor = (tr_body_end + "</tr>".len()).min(inner.len());
    }
    normalize_rows(rows)
}

/// 【文字识别】【HTML 行解析】从单行片段 raw 及其小写副本 lower 提取所有 <th>/<td> 单元格内容
fn parse_html_row(raw: &str, lower: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cursor = 0usize;
    while cursor < lower.len() {
        let next_td = lower[cursor..].find("<td").map(|i| (cursor + i, "</td>"));
        let next_th = lower[cursor..].find("<th").map(|i| (cursor + i, "</th>"));
        let Some((cell_start, close_tag)) = (match (next_td, next_th) {
            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        }) else {
            break;
        };
        let Some(rel_gt) = lower[cell_start..].find('>') else {
            break;
        };
        let open_tag = &lower[cell_start..cell_start + rel_gt];
        let colspan = parse_colspan(open_tag);
        let content_start = cell_start + rel_gt + 1;
        let content_end = lower[content_start..]
            .find(close_tag)
            .map_or(raw.len(), |offset| content_start + offset);
        let cell_text = clean_html_cell(&raw[content_start..content_end]);
        cells.push(cell_text);
        for _ in 1..colspan {
            if cells.len() >= MAX_COLUMNS {
                break;
            }
            cells.push(String::new());
        }
        cursor = (content_end + close_tag.len()).min(raw.len());
        if cells.len() >= MAX_COLUMNS {
            break;
        }
    }
    cells
}

/// 【文字识别】【跨列读取】从小写起始标签 tag 中提取 colspan 数值，未声明或非法时返回 1
fn parse_colspan(tag: &str) -> usize {
    let Some(pos) = tag.find("colspan") else {
        return 1;
    };
    let rest = tag[pos + "colspan".len()..].trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return 1;
    };
    let rest = rest.trim_start().trim_start_matches(['"', '\'']);
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<usize>().ok().unwrap_or(1).clamp(1, 16)
}

/// 【文字识别】【单元格清理】去除 HTML 标签、将 <br> 转为换行并还原常见 HTML 实体，返回纯文本单元格内容
fn clean_html_cell(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for next in chars.by_ref() {
                if next == '>' {
                    break;
                }
                tag.push(next);
            }
            let lower = tag.trim().to_ascii_lowercase();
            if lower == "br" || lower.starts_with("br ") || lower.starts_with("br/") {
                out.push('\n');
            }
        } else {
            out.push(ch);
        }
    }
    decode_html_entities(&out).trim().to_owned()
}

/// 【文字识别】【实体解码】还原常见命名与十进制 HTML 字符实体，返回可读文本
fn decode_html_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// 【文字识别】【Markdown 表格】从 text 提取首个合法的管道分隔 Markdown 表格（表头 + 分隔行 + 数据行）
pub fn parse_markdown(text: &str) -> Option<Table> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for idx in 0..lines.len().saturating_sub(1) {
        if !is_markdown_separator(lines[idx + 1]) {
            continue;
        }
        let header = split_markdown_row(lines[idx]);
        let sep_cols = split_markdown_row(lines[idx + 1]).len();
        if header.len() < 2 || header.len() > MAX_COLUMNS || sep_cols != header.len() {
            continue;
        }
        let mut rows = vec![header];
        for row_line in &lines[idx + 2..] {
            if row_line.is_empty() || !row_line.contains('|') {
                break;
            }
            if is_markdown_separator(row_line) {
                continue;
            }
            let cells = split_markdown_row(row_line);
            if cells.is_empty() {
                break;
            }
            rows.push(cells);
            if rows.len() >= MAX_ROWS {
                break;
            }
        }
        if let Some(table) = normalize_rows(rows) {
            return Some(table);
        }
    }
    None
}

/// 【文字识别】【分隔行判定】判断 line 是否为 Markdown 表格分隔行（如 | --- | :---: | ---: |）
fn is_markdown_separator(line: &str) -> bool {
    if !line.contains('|') || !line.contains('-') {
        return false;
    }
    let cells = split_markdown_row(line);
    cells.len() >= 2
        && cells.iter().all(|cell| {
            let trimmed = cell.trim();
            !trimmed.is_empty()
                && trimmed.contains('-')
                && trimmed.chars().all(|c| matches!(c, '-' | ':' | ' '))
        })
}

/// 【文字识别】【管道切分】按未转义的 `|` 将 Markdown 表格行 line 拆分为单元格文本列表
fn split_markdown_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return Vec::new();
    }
    let inner = trimmed
        .strip_prefix('|')
        .unwrap_or(trimmed)
        .strip_suffix('|')
        .unwrap_or_else(|| trimmed.strip_prefix('|').unwrap_or(trimmed));
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            cells.push(current.trim().to_owned());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if escaped {
        current.push('\\');
    }
    cells.push(current.trim().to_owned());
    cells
}

/// 【文字识别】【矩形归一】补齐不足列并校验至少两行两列，返回合法 Table
fn normalize_rows(mut rows: Vec<Vec<String>>) -> Option<Table> {
    if rows.len() < 2 {
        return None;
    }
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if !(2..=MAX_COLUMNS).contains(&columns) {
        return None;
    }
    for row in &mut rows {
        row.resize(columns, String::new());
    }
    Some(Table { rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_html_table_with_colspan_entities_and_line_breaks() {
        let html = r#"<table><tr><th>名称</th><th>数值 &amp; 单位</th><th>备注</th></tr><tr><td>密度</td><td>1.2<br>g/cm^3</td><td>正常</td></tr><tr><td colspan="2">汇总</td><td>OK</td></tr></table>"#;
        let table = parse(html).expect("HTML table should parse");
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.columns(), 3);
        assert_eq!(table.rows[0], vec!["名称", "数值 & 单位", "备注"]);
        assert_eq!(table.rows[1], vec!["密度", "1.2\ng/cm^3", "正常"]);
        assert_eq!(table.rows[2], vec!["汇总", "", "OK"]);
    }

    #[test]
    fn parses_markdown_pipe_table_with_escaped_pipes() {
        let md = "说明文字\n| 符号 | 含义 |\n| :--- | ---: |\n| a\\|b | 或运算 |\n| x | 变量 |\n后续段落";
        let table = parse(md).expect("Markdown table should parse");
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.rows[0], vec!["符号", "含义"]);
        assert_eq!(table.rows[1], vec!["a|b", "或运算"]);
        assert_eq!(table.rows[2], vec!["x", "变量"]);
    }

    #[test]
    fn ignores_non_table_paragraphs() {
        assert!(parse("普通段落没有表格\n第二行也没有").is_none());
        assert!(parse("| 只有一列 |\n| --- |\n| 1 |").is_none());
    }
}
