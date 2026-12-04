#![cfg(feature = "client")]

//! ローカルの簡易 HTTP サーバーを相手に、リクエストの組み立てと
//! レスポンスの解析を確かめる。

use elaws::{Client, Error, KeywordQuery, LawType, LawsQuery};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

const SAMPLE_XML: &str = include_str!("sample_law.xml");

/// 受けたリクエストのパス（クエリ付き）を返しつつ、パスに応じた応答を返すサーバー。
fn serve(n: usize) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming().take(n) {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h == "\r\n" || h.is_empty() {
                    break;
                }
            }
            let target = request_line
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .to_string();
            tx.send(target.clone()).unwrap();

            let (status, ctype, body): (&str, &str, String) = if target.starts_with("/api/2/laws?")
            {
                ("200 OK", "application/json", r#"{"total_count":1,"count":1,"laws":[{"law_info":{"law_id":"407AC0000000099","law_num":"令和七年法律第九十九号"},"revision_info":{"law_title":"見本の手続に関する法律"}}]}"#.into())
            } else if target.starts_with("/api/2/keyword?") {
                ("200 OK", "application/json", r#"{"total_count":1,"sentence_count":1,"items":[{"law_info":{"law_id":"X"},"sentences":[{"position":"mainprovision","text":"<span>審査</span>を開始"}]}]}"#.into())
            } else if target.starts_with("/api/2/law_file/xml/") {
                ("200 OK", "application/xml", SAMPLE_XML.to_string())
            } else {
                (
                    "404 Not Found",
                    "application/json",
                    r#"{"code":"404","message":"not found"}"#.into(),
                )
            };
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {ctype}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
        }
    });
    (format!("http://{addr}/api/2"), rx)
}

#[test]
fn search_keyword_and_xml() {
    let (base, rx) = serve(4);
    let client = Client::with_base_url(&base);

    let laws = client
        .search_laws(
            &LawsQuery::new()
                .law_title("見本")
                .law_type(&[LawType::Act])
                .limit(5),
        )
        .unwrap();
    let path = rx.recv().unwrap();
    assert!(path.starts_with("/api/2/laws?"), "{path}");
    assert!(path.contains("law_title=%E8%A6%8B%E6%9C%AC"), "{path}");
    assert!(path.contains("law_type=Act"), "{path}");
    assert!(path.contains("limit=5"), "{path}");
    assert!(path.contains("response_format=json"), "{path}");
    assert_eq!(laws.total_count, Some(1));
    assert_eq!(laws.laws[0].title(), Some("見本の手続に関する法律"));

    let hits = client
        .keyword(&KeywordQuery::new("審査").asof("2026-12-01"))
        .unwrap();
    let path = rx.recv().unwrap();
    assert!(
        path.contains("keyword=%E5%AF%A9%E6%9F%BB") && path.contains("asof=2026-12-01"),
        "{path}"
    );
    assert_eq!(hits.items[0].sentences[0].plain_text(), "審査を開始");

    // 法令番号（日本語）で取得 → パスがエンコードされる
    let law = client
        .law_xml("令和七年法律第九十九号", Some("2026-12-01"))
        .unwrap();
    let path = rx.recv().unwrap();
    assert!(path.starts_with("/api/2/law_file/xml/%E4%BB%A4"), "{path}");
    assert!(path.ends_with("?asof=2026-12-01"), "{path}");
    assert_eq!(law.title, "見本の手続に関する法律");
    assert_eq!(law.article("2_2").unwrap().title, "第二条の二");

    match client.law_revisions("NOPE") {
        Err(Error::Http { status, body }) => {
            assert_eq!(status, 404);
            assert!(body.contains("not found"));
        }
        other => panic!("expected 404, got {other:?}"),
    }
}
