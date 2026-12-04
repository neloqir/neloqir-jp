//! 法令API Version2 のクライアント（同期）。

use crate::types::{FileType, KeywordResponse, LawType, LawsResponse};
use crate::xml::{parse_law, Law, XmlError};
use serde_json::Value;
use std::fmt;
use std::io::Read;
use std::time::Duration;

/// 既定のエンドポイント。
pub const DEFAULT_BASE_URL: &str = "https://laws.e-gov.go.jp/api/2";

/// クライアントのエラー。
#[derive(Debug)]
pub enum Error {
    /// HTTP ステータスがエラー。
    Http {
        /// ステータスコード。
        status: u16,
        /// レスポンス本文（先頭のみ）。
        body: String,
    },
    /// 通信エラー。
    Transport(String),
    /// JSON の解析エラー。
    Json(serde_json::Error),
    /// 法令XMLの解析エラー。
    Xml(XmlError),
    /// 読み込みエラー。
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Http { status, body } => write!(f, "HTTP {status}: {body}"),
            Error::Transport(e) => write!(f, "transport error: {e}"),
            Error::Json(e) => write!(f, "invalid JSON: {e}"),
            Error::Xml(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::Status(status, resp) => {
                let mut body = resp.into_string().unwrap_or_default();
                body.truncate(body.char_indices().nth(500).map_or(body.len(), |(i, _)| i));
                Error::Http { status, body }
            }
            ureq::Error::Transport(t) => Error::Transport(t.to_string()),
        }
    }
}

/// クエリパラメータの組み立て。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params(Vec<(String, String)>);

impl Params {
    fn set(&mut self, key: &str, value: impl Into<String>) {
        self.0.retain(|(k, _)| k != key);
        self.0.push((key.to_string(), value.into()));
    }

    /// 設定済みのパラメータ。
    pub fn as_slice(&self) -> &[(String, String)] {
        &self.0
    }
}

macro_rules! param_setters {
    ($ty:ident { $( $(#[$m:meta])* $name:ident : $arg:ty ),* $(,)? }) => {
        impl $ty {
            $(
                $(#[$m])*
                pub fn $name(mut self, value: $arg) -> Self {
                    self.params.set(stringify!($name), value.to_string());
                    self
                }
            )*

            /// 型に用意していないパラメータを設定します。
            pub fn param(mut self, key: &str, value: impl Into<String>) -> Self {
                self.params.set(key, value);
                self
            }

            /// 法令種別で絞り込みます（複数可）。
            pub fn law_type(mut self, types: &[LawType]) -> Self {
                let v: Vec<&str> = types.iter().map(|t| t.as_str()).collect();
                self.params.set("law_type", v.join(","));
                self
            }

            /// 設定済みのパラメータ。
            pub fn params(&self) -> &Params {
                &self.params
            }
        }
    };
}

/// `/laws`（法令一覧）の検索条件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LawsQuery {
    params: Params,
}

impl LawsQuery {
    /// 条件なし。
    pub fn new() -> Self {
        Self::default()
    }
}

param_setters!(LawsQuery {
    /// 法令名または略称（部分一致）。
    law_title: &str,
    /// 法令名の読み。
    law_title_kana: &str,
    /// 法令ID。
    law_id: &str,
    /// 法令番号。
    law_num: &str,
    /// 時点（YYYY-MM-DD）。
    asof: &str,
    /// 分類コード。
    category_cd: &str,
    /// 公布日（から）。
    promulgation_date_from: &str,
    /// 公布日（まで）。
    promulgation_date_to: &str,
    /// 廃止の状態。
    repeal_status: &str,
    /// 取得件数（既定 100）。
    limit: u32,
    /// 取得開始位置。
    offset: u32,
    /// 並び順。
    order: &str,
});

/// `/keyword`（キーワード検索）の検索条件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordQuery {
    params: Params,
}

impl KeywordQuery {
    /// キーワードを指定して作ります。
    pub fn new(keyword: &str) -> Self {
        let mut params = Params::default();
        params.set("keyword", keyword);
        Self { params }
    }
}

param_setters!(KeywordQuery {
    /// 法令番号。
    law_num: &str,
    /// 時点（YYYY-MM-DD）。
    asof: &str,
    /// 分類コード。
    category_cd: &str,
    /// 公布日（から）。
    promulgation_date_from: &str,
    /// 公布日（まで）。
    promulgation_date_to: &str,
    /// 取得件数（既定 100、上限 1000）。
    limit: u32,
    /// 取得開始位置。
    offset: u32,
    /// 並び順。
    order: &str,
    /// 1法令あたりの文の件数。
    sentences_limit: u32,
    /// 文の長さ（既定 100）。
    sentence_text_size: u32,
    /// ハイライトのタグ（既定 span）。
    highlight_tag: &str,
});

/// 法令API Version2 のクライアント。
///
/// ```no_run
/// use elaws::{Client, LawsQuery};
///
/// let client = Client::new();
/// let laws = client.search_laws(&LawsQuery::new().law_title("行政手続法"))?;
/// let id = laws.laws[0].law_id().unwrap();
/// let law = client.law_xml(id, None)?;
/// println!("{}", law.article("1").unwrap());
/// # Ok::<(), elaws::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    base_url: String,
    agent: ureq::Agent,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// 既定のエンドポイントを使うクライアント。
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// エンドポイントを指定します（テストやプロキシ向け）。
    pub fn with_base_url(base_url: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("elaws-rs/", env!("CARGO_PKG_VERSION")))
            .build();
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            agent,
        }
    }

    fn url(&self, segments: &[&str]) -> String {
        let mut url = self.base_url.clone();
        for s in segments {
            url.push('/');
            url.push_str(&encode_segment(s));
        }
        url
    }

    fn get(&self, url: &str, params: &[(String, String)]) -> Result<ureq::Response, Error> {
        let mut req = self.agent.get(url);
        for (k, v) in params {
            req = req.query(k, v);
        }
        Ok(req.call()?)
    }

    fn get_bytes(&self, url: &str, params: &[(String, String)]) -> Result<Vec<u8>, Error> {
        let resp = self.get(url, params)?;
        let mut buf = Vec::new();
        resp.into_reader()
            .read_to_end(&mut buf)
            .map_err(Error::Io)?;
        Ok(buf)
    }

    /// 任意のパスに GET し、JSON を返します（型を用意していないエンドポイント向け）。
    pub fn get_json(&self, segments: &[&str], params: &[(String, String)]) -> Result<Value, Error> {
        let mut p = params.to_vec();
        if !p.iter().any(|(k, _)| k == "response_format") {
            p.push(("response_format".into(), "json".into()));
        }
        let bytes = self.get_bytes(&self.url(segments), &p)?;
        serde_json::from_slice(&bytes).map_err(Error::Json)
    }

    /// 法令一覧を検索します（`GET /laws`）。
    pub fn search_laws(&self, query: &LawsQuery) -> Result<LawsResponse, Error> {
        let v = self.get_json(&["laws"], query.params().as_slice())?;
        serde_json::from_value(v).map_err(Error::Json)
    }

    /// 条文をキーワードで検索します（`GET /keyword`）。
    pub fn keyword(&self, query: &KeywordQuery) -> Result<KeywordResponse, Error> {
        let v = self.get_json(&["keyword"], query.params().as_slice())?;
        serde_json::from_value(v).map_err(Error::Json)
    }

    /// 法令の改正履歴の一覧（`GET /law_revisions/{law_id_or_num}`）。
    pub fn law_revisions(&self, law_id_or_num: &str) -> Result<Value, Error> {
        self.get_json(&["law_revisions", law_id_or_num], &[])
    }

    /// 法令本文を JSON で取得します（`GET /law_data/{id}`）。
    ///
    /// JSON 形式は API 側で暫定とされているため、`Value` のまま返します。
    /// 構造化して使う場合は [`Client::law_xml`] を推奨します。
    pub fn law_data_json(&self, id: &str, asof: Option<&str>) -> Result<Value, Error> {
        let params: Vec<(String, String)> = asof
            .map(|a| vec![("asof".to_string(), a.to_string())])
            .unwrap_or_default();
        self.get_json(&["law_data", id], &params)
    }

    /// 法令本文ファイルを取得します（`GET /law_file/{file_type}/{id}`）。
    pub fn law_file(
        &self,
        file_type: FileType,
        id: &str,
        asof: Option<&str>,
    ) -> Result<Vec<u8>, Error> {
        let params: Vec<(String, String)> = asof
            .map(|a| vec![("asof".to_string(), a.to_string())])
            .unwrap_or_default();
        self.get_bytes(&self.url(&["law_file", file_type.as_str(), id]), &params)
    }

    /// 法令XMLを取得して構造化します。
    ///
    /// `id` には法令ID・法令番号・法令履歴IDのいずれかを指定できます。
    /// `asof`（YYYY-MM-DD）を指定すると、その時点の条文を取得します。
    pub fn law_xml(&self, id: &str, asof: Option<&str>) -> Result<Law, Error> {
        let bytes = self.law_file(FileType::Xml, id, asof)?;
        let text = String::from_utf8(bytes)
            .map_err(|e| Error::Transport(format!("response is not UTF-8: {e}")))?;
        parse_law(&text).map_err(Error::Xml)
    }
}

/// パスの1セグメントをパーセントエンコードする（法令番号の日本語など）。
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_law_num() {
        assert_eq!(encode_segment("415AC0000000057"), "415AC0000000057");
        assert_eq!(encode_segment("平成"), "%E5%B9%B3%E6%88%90");
        assert_eq!(encode_segment("a/b c"), "a%2Fb%20c");
    }

    #[test]
    fn builds_queries() {
        let q = LawsQuery::new()
            .law_title("行政手続")
            .law_type(&[LawType::Act, LawType::CabinetOrder])
            .limit(10)
            .limit(20);
        assert_eq!(
            q.params().as_slice(),
            &[
                ("law_title".to_string(), "行政手続".to_string()),
                ("law_type".to_string(), "Act,CabinetOrder".to_string()),
                ("limit".to_string(), "20".to_string()),
            ]
        );
        let k = KeywordQuery::new("人工知能")
            .asof("2026-04-01")
            .param("x", "y");
        assert_eq!(k.params().as_slice().len(), 3);
    }
}
