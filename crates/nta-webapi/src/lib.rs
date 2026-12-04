//! # nta-webapi
//!
//! 国税庁の2つの Web-API のクライアントです。
//!
//! - [`houjin`]: 法人番号システム Web-API（Ver.4.0）— 法人番号・期間・法人名で法人の情報を取得
//! - [`invoice`]: 適格請求書発行事業者公表システム Web-API（Ver.1.0）— 登録番号・期間・日付で登録の情報を取得
//!
//! どちらもアプリケーション ID（国税庁に届け出て発行される 13 桁）が必要です。
//! 法人番号システムで発行された ID は、適格請求書発行事業者公表システムでもそのまま使えます。
//!
//! リクエストを送る前に、番号の形式とチェックデジット、件数（10件まで）、日付の範囲（50日以内）を
//! 手元で確かめるため、送っても必ずエラーになるリクエストで回数を使いません。
//!
//! ```no_run
//! # #[cfg(feature = "client")] {
//! use nta_webapi::{houjin, invoice};
//!
//! let app_id = std::env::var("NTA_APP_ID").unwrap();
//! let h = houjin::Client::new(&app_id);
//! let res = h.by_numbers(&["7000012050002"], false)?;
//! println!("{}", res.corporations[0].name);
//!
//! let inv = invoice::Client::new(&app_id);
//! let res = inv.valid_on(&["T7000012050002"], "2024-04-01")?;
//! println!("{}", res.announcement[0].is_registered());
//! # }
//! # Ok::<(), nta_webapi::Error>(())
//! ```

use std::fmt;

pub mod houjin;
pub mod invoice;

/// エラー。
#[derive(Debug)]
pub enum Error {
    /// 送る前に分かった入力の誤り。
    Invalid(String),
    /// API がエラーを返した（HTTP ステータスと、国税庁のエラーコード・メッセージ）。
    Api {
        /// HTTP ステータス。
        status: u16,
        /// エラーコード（`041` や `0001` など）。分からなければ空。
        code: String,
        /// メッセージ。
        message: String,
    },
    /// 通信の失敗。
    Transport(String),
    /// 応答の解析の失敗。
    Parse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Invalid(m) => write!(f, "invalid request: {m}"),
            Error::Api {
                status,
                code,
                message,
            } => write!(f, "API error (HTTP {status}, code {code}): {message}"),
            Error::Transport(m) => write!(f, "transport error: {m}"),
            Error::Parse(m) => write!(f, "parse error: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// エラー時の応答本文（`コード,メッセージ` の CSV）からエラーを作ります。
/// `client` 機能を使わずに自分で通信する場合に使えます。
pub fn api_error(status: u16, body: &str) -> Error {
    let line = body
        .trim_start_matches('\u{feff}')
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    match line.split_once(',') {
        Some((code, msg)) if !code.is_empty() && code.chars().all(|c| c.is_ascii_digit()) => {
            Error::Api {
                status,
                code: code.to_string(),
                message: msg.trim().trim_matches('"').to_string(),
            }
        }
        _ => Error::Api {
            status,
            code: String::new(),
            message: line.to_string(),
        },
    }
}

/// `YYYY-MM-DD` の日付を検証し、1970-01-01 からの日数を返す。
pub(crate) fn parse_date(s: &str, what: &str) -> Result<i64, Error> {
    let bad = || Error::Invalid(format!("{what} は YYYY-MM-DD 形式の日付です: {s:?}"));
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(bad());
    }
    let num = |r: std::ops::Range<usize>| s[r].parse::<i64>().map_err(|_| bad());
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=12).contains(&m) || d < 1 || d > days_in[(m - 1) as usize] {
        return Err(bad());
    }
    // days_from_civil（Howard Hinnant のアルゴリズム）
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok(era * 146_097 + doe - 719_468)
}

/// 期間（from〜to）を検証する。`earliest` より前と、50 日を超える範囲はエラー。
pub(crate) fn check_range(from: &str, to: &str, earliest: &str) -> Result<(), Error> {
    let (f, t, e) = (
        parse_date(from, "from")?,
        parse_date(to, "to")?,
        parse_date(earliest, "earliest")?,
    );
    if f < e {
        return Err(Error::Invalid(format!("from は {earliest} 以降の日付です")));
    }
    if t < f {
        return Err(Error::Invalid("to は from 以降の日付です".into()));
    }
    if t - f > 50 {
        return Err(Error::Invalid(format!(
            "期間は 50 日以内です（{} 日を指定）",
            t - f
        )));
    }
    Ok(())
}

/// URL のクエリ用に UTF-8 でパーセントエンコードする。
pub(crate) fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(feature = "client")]
pub(crate) mod http {
    use super::{api_error, Error};

    pub(crate) fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent(concat!("nta-webapi/", env!("CARGO_PKG_VERSION")))
            .build()
    }

    pub(crate) fn get(agent: &ureq::Agent, url: &str) -> Result<String, Error> {
        match agent.get(url).call() {
            Ok(resp) => resp
                .into_string()
                .map_err(|e| Error::Transport(e.to_string())),
            Err(ureq::Error::Status(status, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(api_error(status, &body))
            }
            Err(ureq::Error::Transport(t)) => Err(Error::Transport(t.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_date("1970-01-01", "d").unwrap(), 0);
        assert_eq!(
            parse_date("2024-02-29", "d").unwrap() - parse_date("2024-02-28", "d").unwrap(),
            1
        );
        assert!(parse_date("2023-02-29", "d").is_err());
        assert!(parse_date("2024/01/01", "d").is_err());
        assert!(check_range("2024-01-01", "2024-02-20", "2015-12-01").is_ok()); // 50 日
        assert!(check_range("2024-01-01", "2024-02-21", "2015-12-01").is_err()); // 51 日
        assert!(check_range("2015-11-30", "2015-12-01", "2015-12-01").is_err());
        assert!(check_range("2024-01-02", "2024-01-01", "2015-12-01").is_err());
    }

    #[test]
    fn errors_and_encoding() {
        match api_error(400, "041,法人番号は10件以内で指定してください。\r\n") {
            Error::Api {
                status,
                code,
                message,
            } => {
                assert_eq!((status, code.as_str()), (400, "041"));
                assert_eq!(message, "法人番号は10件以内で指定してください。");
            }
            e => panic!("{e:?}"),
        }
        assert!(
            matches!(api_error(404, "Not Found"), Error::Api { ref code, .. } if code.is_empty())
        );
        assert_eq!(percent_encode("国税 A&B"), "%E5%9B%BD%E7%A8%8E%20A%26B");
    }
}
