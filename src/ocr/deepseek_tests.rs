//! 【识别引擎】【云端结果回归】验证标记解析、区块行切分、坐标还原与表单编码

use super::*;

/// 【识别引擎】【单行映射】无参数，验证全角标记与归一化坐标被还原成画布坐标，无返回值
#[test]
fn parses_fullwidth_markers_and_maps_normalized_boxes() {
    let lines = parse_page(
        "<｜ref｜>text<｜/ref｜><｜box｜>[[100, 100, 200, 200]]<｜/box｜>标题",
        1000,
        500,
        (10.0, 20.0),
    );
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.text, "标题");
    assert!((line.bounds.left() - 110.0).abs() < 0.01);
    assert!((line.bounds.top() - 70.0).abs() < 0.01);
    assert!((line.bounds.right() - 210.0).abs() < 0.01);
    assert!((line.bounds.bottom() - 120.0).abs() < 0.01);
    assert_eq!(line.char_x.len(), 3);
    assert!((line.char_x[0] - 110.0).abs() < 0.01);
    assert!((line.char_x[2] - 210.0).abs() < 0.01);
}

/// 【识别引擎】【区块行切分】无参数，验证一个区块内的多行文字被等分成可逐行选择的区域，无返回值
#[test]
fn splits_one_block_into_rows_with_stacked_bounds() {
    let lines = parse_page(
        "<|ref|>text<|/ref|><|box|>[[0, 0, 100, 300]]<|/box|>第一行\n第二行\n第三行",
        1000,
        1000,
        (0.0, 0.0),
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].text, "第一行");
    assert!((lines[0].bounds.top() - 0.0).abs() < 0.01);
    assert!((lines[0].bounds.bottom() - 100.0).abs() < 0.01);
    assert!((lines[2].bounds.top() - 200.0).abs() < 0.01);
    assert!((lines[2].bounds.bottom() - 300.0).abs() < 0.01);
}

/// 【识别引擎】【多段结果】无参数，验证同一页的多个引用按顺序输出且各自带框，无返回值
#[test]
fn keeps_every_reference_in_page_order() {
    let lines = parse_page(
        "<|ref|>title<|/ref|><|box|>[[0, 0, 100, 100]]<|/box|>A<|ref|>text<|/ref|><|box|>[[500, 500, 600, 600]]<|/box|>B",
        100,
        100,
        (0.0, 0.0),
    );
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "A");
    assert_eq!(lines[1].text, "B");
    assert!((lines[1].bounds.left() - 50.0).abs() < 0.01);
}

/// 【识别引擎】【多框合并】无参数，验证一个区块对应多个框时取外接矩形，无返回值
#[test]
fn merges_multiple_boxes_into_one_bound() {
    let lines = parse_page(
        "<|ref|>text<|/ref|><|box|>[[0, 0, 100, 100], [0, 100, 100, 200]]<|/box|>两行\n第二行",
        1000,
        1000,
        (0.0, 0.0),
    );
    assert_eq!(lines.len(), 2);
    assert!((lines[0].bounds.top() - 0.0).abs() < 0.01);
    assert!((lines[1].bounds.bottom() - 200.0).abs() < 0.01);
}

/// 【识别引擎】【无标记忽略】无参数，验证没有坐标标记或没有文字的区块不产生可选区域，无返回值
#[test]
fn ignores_text_without_boxes_and_boxes_without_text() {
    assert!(parse_page("# 纯文本，没有坐标", 100, 100, (0.0, 0.0)).is_empty());
    assert!(
        parse_page(
            "<|ref|>image<|/ref|><|box|>[[0, 0, 100, 100]]<|/box|>",
            100,
            100,
            (0.0, 0.0)
        )
        .is_empty()
    );
}

/// 【识别引擎】【表单编码】无参数，验证 multipart 请求体包含用途与 PNG 文件字段，无返回值
#[test]
fn multipart_carries_purpose_and_file() {
    let body = multipart(PURPOSE, b"png-bytes");
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("name=\"purpose\""));
    assert!(text.contains(PURPOSE));
    assert!(text.contains("name=\"file\"; filename=\"capture.png\""));
    assert!(text.contains("image/png"));
    assert!(text.contains("png-bytes"));
    assert!(text.trim_end().ends_with(&format!("--{BOUNDARY}--")));
}

/// 【识别引擎】【接口往返】无参数，用本地桩服务验证请求与响应解析，返回画布坐标结果
#[test]
fn talks_to_the_endpoint_and_maps_the_reply() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1/tools/ocr", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        std::io::Read::read_exact(&mut reader, &mut body).unwrap();
        let reply = r#"{"page_count":1,"pages":[{"index":0,"text":"<|ref|>text<|/ref|><|box|>[[100, 100, 200, 200]]<|/box|>标题","finish_reason":"stop"}]}"#;
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            reply.len(),
            reply
        )
        .unwrap();
        body
    });

    let backend = Backend {
        endpoint,
        api_key: "test-key".into(),
        purpose: PURPOSE.into(),
    };
    let image = OcrImage {
        rgb: vec![0; 8 * 4 * 3],
        width: 8,
        height: 4,
        origin: (5.0, 6.0),
    };
    let text = backend.recognize(image, &|| false).unwrap();
    let sent = server.join().unwrap();

    assert_eq!(text.lines.len(), 1);
    assert_eq!(text.lines[0].text, "标题");
    assert!((text.lines[0].bounds.left() - (5.0 + 0.8)).abs() < 0.01);
    assert!((text.lines[0].bounds.top() - (6.0 + 0.4)).abs() < 0.01);
    let request = String::from_utf8_lossy(&sent);
    assert!(request.contains(&format!("--{BOUNDARY}")));
    assert!(request.contains("name=\"file\"; filename=\"capture.png\""));
    assert!(request.contains("image/png"));
}

/// 【识别引擎】【真实接口】无参数，按环境变量调用真实接口，未提供样本或密钥时返回
#[test]
#[ignore = "needs MARK_SHOT_DEEPSEEK_API_KEY and MARK_SHOT_OCR_SAMPLE"]
fn live_request_returns_selectable_lines() {
    let key = std::env::var(API_KEY_ENV).unwrap();
    let path = std::env::var("MARK_SHOT_OCR_SAMPLE").unwrap();
    let file = std::fs::read(path).unwrap();
    let image = image::load_from_memory(&file).unwrap().to_rgb8();
    let (width, height) = image.dimensions();
    let backend = Backend {
        endpoint: ENDPOINT.into(),
        api_key: key,
        purpose: PURPOSE.into(),
    };
    let text = backend
        .recognize(
            OcrImage {
                rgb: image.into_raw(),
                width,
                height,
                origin: (0.0, 0.0),
            },
            &|| false,
        )
        .unwrap();
    eprintln!("lines={} first={:?}", text.lines.len(), text.lines.first());
    assert!(!text.lines.is_empty());
}

/// 【识别引擎】【纯文本成行】无参数，验证缺少坐标时按文字行数均分整幅图高度，无返回值
#[test]
fn plain_text_rows_fill_the_image_height() {
    let lines = plain_lines(&["第一行\n第二行".to_string()], 200, 400, (10.0, 20.0));
    assert_eq!(lines.len(), 2);
    assert!((lines[0].bounds.height() - 200.0).abs() < 0.01);
    assert!((lines[0].bounds.left() - 10.0).abs() < 0.01);
    assert!((lines[1].bounds.top() - 220.0).abs() < 0.01);
    assert!((lines[1].bounds.right() - 210.0).abs() < 0.01);
}

/// 【识别引擎】【纯文本回退】无参数，用本地桩服务验证只返回 image 标记时改用纯文本识别，无返回值
#[test]
fn falls_back_to_plain_text_when_grounding_returns_nothing() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1/tools/ocr", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut purposes = Vec::new();
        for reply in [
            r#"{"page_count":1,"pages":[{"index":0,"text":"<|ref|>image<|/ref|><|box|>[[0, 0, 1000, 1000]]<|/box|>","finish_reason":"stop"}]}"#,
            r#"{"page_count":1,"pages":[{"index":0,"text":"第一行\n第二行","finish_reason":"stop"}]}"#,
        ] {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            std::io::Read::read_exact(&mut reader, &mut body).unwrap();
            purposes.push(String::from_utf8_lossy(&body).into_owned());
            let mut stream = stream;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.len(),
                reply
            )
            .unwrap();
        }
        purposes
    });

    let backend = Backend {
        endpoint,
        api_key: "test-key".into(),
        purpose: PURPOSE.into(),
    };
    let image = OcrImage {
        rgb: vec![0; 8 * 4 * 3],
        width: 8,
        height: 4,
        origin: (0.0, 0.0),
    };
    let text = backend.recognize(image, &|| false).unwrap();
    let purposes = server.join().unwrap();

    assert_eq!(text.lines.len(), 2);
    assert!(purposes[0].contains(PURPOSE));
    assert!(purposes[1].contains("text_recognition"));
}

/// 【识别引擎】【异常排版】无参数，验证过多文本行或重复短块会触发纯文本回退，正常结果不触发
#[test]
fn degenerate_layouts_fall_back_to_plain_text() {
    let line = |text: &str| OcrLine {
        text: text.to_string(),
        bounds: Rect::from_ltrb(0.0, 0.0, 100.0, 10.0).unwrap(),
        char_x: vec![0.0, 100.0],
    };
    let many: Vec<_> = (0..201).map(|index| line(&format!("行 {index}"))).collect();
    assert!(degenerate(&many));

    let mut repeated: Vec<_> = (0..30).map(|_| line("sh")).collect();
    repeated.extend((0..10).map(|index| line(&format!("命令 {index}"))));
    assert!(degenerate(&repeated));

    let normal: Vec<_> = (0..17)
        .map(|index| line(&format!("> Bash · 第 {index} 行")))
        .collect();
    assert!(!degenerate(&normal));
    assert!(!degenerate(&[line("sh"), line("copy")]));
}

/// 【识别引擎】【公式与表格区块】验证 equation 自动补齐边界与 HTML table 转为可读 Markdown 表格行
#[test]
fn preserves_equation_delimiters_and_converts_html_table_blocks() {
    let raw = "<|ref|>equation<|/ref|><|box|>[[0, 0, 1000, 200]]<|/box|>E = mc^2\
               <|ref|>table<|/ref|><|box|>[[0, 250, 1000, 900]]<|/box|><table><tr><th>列1</th><th>列2</th></tr><tr><td>A</td><td>1</td></tr></table>";
    let lines = parse_page(raw, 1000, 1000, (0.0, 0.0));
    assert_eq!(lines[0].text, "$$E = mc^2$$");
    let joined: String = lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let formulas = crate::features::ocr_result::formula::extract(&joined);
    assert_eq!(formulas.len(), 1);
    assert_eq!(formulas[0].latex, "E = mc^2");
    let table = crate::features::ocr_result::table::infer_document(&joined, &lines)
        .expect("table should infer from converted markdown");
    assert_eq!(table.rows, vec![vec!["列1", "列2"], vec!["A", "1"]]);
}
