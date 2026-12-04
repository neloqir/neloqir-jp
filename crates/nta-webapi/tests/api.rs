//! 応答の解析、リクエストの組み立て、ローカルの簡易 HTTP サーバーを相手にした通信の確認。
//! 応答の見本は、国税庁のリソース定義書の項目に合わせて作ったものです。

use nta_webapi::{houjin, invoice, Error};

const HOUJIN_XML: &str = include_str!("sample_houjin.xml");
const INVOICE_JSON: &str = include_str!("sample_invoice.json");

#[test]
fn parse_houjin() {
    let r = houjin::parse_xml(HOUJIN_XML).unwrap();
    assert_eq!((r.count, r.divide_number, r.divide_size), (1, 1, 1));
    let c = &r.corporations[0];
    assert_eq!(c.corporate_number, "7000012050002");
    assert_eq!(c.name, "国税庁");
    assert_eq!(c.kind_name(), "国の機関");
    assert_eq!(c.address(), "東京都千代田区霞が関３丁目１－１");
    assert_eq!(c.en_name, "National Tax Agency");
    assert_eq!(c.furigana, "コクゼイチョウ");
    assert!(!c.is_closed());
    assert!(houjin::parse_xml("<other/>").is_err());
}

#[test]
fn parse_invoice() {
    let r = invoice::parse_json(INVOICE_JSON).unwrap();
    assert_eq!(r.divide_size(), 1);
    let a = &r.announcement[0];
    assert_eq!(a.registrated_number, "T7000012050002");
    assert!(a.is_registered());
    assert!(a.is_corporation());
    let revoked = invoice::Announcement {
        process: "04".into(),
        disposal_date: "2024-01-31".into(),
        ..a.clone()
    };
    assert!(!revoked.is_registered());
    // 項目名を API と同じにして書き戻せる
    let back = serde_json::to_value(&r).unwrap();
    assert_eq!(back["announcement"][0]["popularName_previousName"], "");
    assert_eq!(
        back["announcement"][0]["registratedNumber"],
        "T7000012050002"
    );
}

#[test]
fn houjin_queries() {
    assert_eq!(
        houjin::numbers_query(&["7000012050002"], false).unwrap(),
        "number=7000012050002&history=0"
    );
    // チェックデジットの誤り・11件以上は送る前にエラー
    assert!(matches!(
        houjin::numbers_query(&["7000012050003"], false),
        Err(Error::Invalid(_))
    ));
    let many = vec!["7000012050002"; 11];
    assert!(houjin::numbers_query(&many, false).is_err());

    let mut d = houjin::DiffQuery::new("2024-04-01", "2024-04-30");
    d.address = Some("13101".into());
    d.kinds = vec![houjin::Kind::Registered, houjin::Kind::ForeignOrOther];
    d.divide = 3;
    assert_eq!(
        d.to_query().unwrap(),
        "from=2024-04-01&to=2024-04-30&address=13101&kind=03,04&divide=3"
    );
    d.address = Some("101".into());
    assert!(d.to_query().is_err(), "市区町村コードだけは不可");
    assert!(houjin::DiffQuery::new("2015-11-30", "2015-12-10")
        .to_query()
        .is_err());
    assert!(houjin::DiffQuery::new("2024-01-01", "2024-03-01")
        .to_query()
        .is_err());

    let mut n = houjin::NameQuery::new("国税 庁");
    n.mode = houjin::Mode::Partial;
    n.close = false;
    assert_eq!(
        n.to_query().unwrap(),
        "name=%E5%9B%BD%E7%A8%8E%20%E5%BA%81&mode=2&target=1&change=0&close=0"
    );
    assert!(houjin::NameQuery::new("  ").to_query().is_err());
}

#[test]
fn invoice_queries() {
    assert_eq!(
        invoice::numbers_param(&["T7000012050002", "Ｔ７０００ー０１２０ー５０００２"])
            .unwrap()
            .len(),
        36
    );
    assert!(
        invoice::numbers_param(&["7000012050002"]).is_err(),
        "T がない"
    );
    assert_eq!(
        invoice::diff_query("2024-04-01", "2024-04-10", Some(true), 1).unwrap(),
        "from=2024-04-01&to=2024-04-10&division=2"
    );
    assert!(invoice::diff_query("2021-09-30", "2021-10-05", None, 1).is_err());
}

#[cfg(feature = "client")]
mod client {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// `responses` を順に返し、受けたリクエストのパスを送るサーバー。
    fn serve(responses: Vec<(u16, String)>) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (stream, (status, body)) in listener.incoming().zip(responses) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    if h == "\r\n" || h.is_empty() {
                        break;
                    }
                }
                tx.send(line.split_whitespace().nth(1).unwrap_or("").to_string())
                    .unwrap();
                let resp = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).unwrap();
            }
        });
        (format!("http://{addr}"), rx)
    }

    #[test]
    fn houjin_request_and_error() {
        let (url, rx) = serve(vec![
            (200, HOUJIN_XML.into()),
            (400, "041,法人番号は10件以内で指定してください。".into()),
        ]);
        let c = houjin::Client::with_base_url("ABCDEFGHIJKLM", &format!("{url}/4"));
        let r = c.by_numbers(&["7000012050002"], true).unwrap();
        assert_eq!(r.corporations[0].name, "国税庁");
        assert_eq!(
            rx.recv().unwrap(),
            "/4/num?id=ABCDEFGHIJKLM&number=7000012050002&history=1&type=12"
        );
        match c.by_name(&houjin::NameQuery::new("国税庁")) {
            Err(Error::Api {
                status: 400, code, ..
            }) => assert_eq!(code, "041"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn houjin_divided_results() {
        let page = |n: u32| {
            HOUJIN_XML.replace(
                "<divideNumber>1</divideNumber><divideSize>1</divideSize>",
                &format!("<divideNumber>{n}</divideNumber><divideSize>3</divideSize>"),
            )
        };
        let (url, rx) = serve(vec![(200, page(1)), (200, page(2)), (200, page(3))]);
        let c = houjin::Client::with_base_url("X", &url);
        let all = c
            .diff_all(&houjin::DiffQuery::new("2024-04-01", "2024-04-02"))
            .unwrap();
        assert_eq!(all.len(), 3);
        let paths: Vec<String> = rx.iter().take(3).collect();
        assert!(!paths[0].contains("divide="));
        assert!(paths[1].contains("&divide=2&"));
        assert!(paths[2].contains("&divide=3&"));
    }

    #[test]
    fn invoice_request() {
        let (url, rx) = serve(vec![(200, INVOICE_JSON.into()), (404, "Not Found".into())]);
        let c = invoice::Client::with_base_url("APPID", &format!("{url}/1"));
        let r = c.valid_on(&["T7000012050002"], "2024-04-01").unwrap();
        assert!(r.announcement[0].is_registered());
        assert_eq!(
            rx.recv().unwrap(),
            "/1/valid?id=APPID&number=T7000012050002&day=2024-04-01&type=21"
        );
        assert!(matches!(
            c.by_numbers(&["T7000012050002"], false),
            Err(Error::Api { status: 404, .. })
        ));
        // 送る前のエラー（サーバーには届かない）
        assert!(matches!(
            c.valid_on(&["T7000012050002"], "2024/04/01"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            invoice::Client::new("").by_numbers(&["T7000012050002"], false),
            Err(Error::Invalid(_))
        ));
    }
}
