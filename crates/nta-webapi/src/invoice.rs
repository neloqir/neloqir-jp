//! 適格請求書発行事業者公表システム Web-API（Ver.1.0）。応答形式は JSON（`type=21`）を使います。

use crate::{check_range, Error};
use jp_corporate_number::InvoiceNumber;
use serde::{Deserialize, Serialize};

/// 既定の URL（バージョン 1 まで含む）。
pub const DEFAULT_BASE_URL: &str = "https://web-api.invoice-kohyo.nta.go.jp/1";

/// 応答（ヘッダと公表情報の一覧）。数値の項目も、API の応答どおり文字列です。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Response {
    /// 最終更新年月日。
    pub last_update_date: String,
    /// 総件数。
    pub count: String,
    /// 分割番号。
    pub divide_number: String,
    /// 分割数。500 件を超えると分割されます。
    pub divide_size: String,
    /// 公表情報。
    pub announcement: Vec<Announcement>,
}

impl Response {
    /// 分割数（数値）。
    pub fn divide_size(&self) -> u32 {
        self.divide_size.parse().unwrap_or(1)
    }
}

/// 適格請求書発行事業者の公表情報（リソース定義書の項目）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Announcement {
    /// 一連番号。
    pub sequence_number: String,
    /// 登録番号（`T` + 13桁）。API の項目名は `registratedNumber`。
    pub registrated_number: String,
    /// 事業者処理区分（`01` 新規、`02` 公表内容の変更、`03` 登録の失効、`04` 登録の取消、`99` 削除）。
    pub process: String,
    /// 訂正区分（`0` 訂正以外、`1` 訂正）。
    pub correct: String,
    /// 人格区分（`1` 個人、`2` 法人）。
    pub kind: String,
    /// 国内外区分（`1` 国内事業者、`2` 特定国外事業者、`3` それ以外の国外事業者）。
    pub country: String,
    /// 最新履歴（`1` 最新情報、`0` 過去情報）。
    pub latest: String,
    /// 登録年月日。
    pub registration_date: String,
    /// 更新年月日。
    pub update_date: String,
    /// 取消年月日。
    pub disposal_date: String,
    /// 失効年月日。
    pub expire_date: String,
    /// 本店又は主たる事務所の所在地（法人）。
    pub address: String,
    /// 所在地の都道府県コード。
    pub address_prefecture_code: String,
    /// 所在地の市区町村コード。
    pub address_city_code: String,
    /// 本店又は主たる事務所の所在地（公表申出）。
    pub address_request: String,
    /// 公表申出の所在地の都道府県コード。
    pub address_request_prefecture_code: String,
    /// 公表申出の所在地の市区町村コード。
    pub address_request_city_code: String,
    /// 日本語（カナ）。
    pub kana: String,
    /// 氏名又は名称。
    pub name: String,
    /// 国内において行う資産の譲渡等に係る事務所等。
    pub address_inside: String,
    /// その都道府県コード。
    pub address_inside_prefecture_code: String,
    /// その市区町村コード。
    pub address_inside_city_code: String,
    /// 主たる屋号（個人）。
    pub trade_name: String,
    /// 通称・旧姓（個人）。API の項目名は `popularName_previousName`。
    #[serde(rename = "popularName_previousName")]
    pub popular_name_previous_name: String,
}

impl Announcement {
    /// 登録が有効な状態の公表情報か（事業者処理区分が「新規」または「公表内容の変更」で、
    /// 取消・失効の日付がない）。
    ///
    /// 取引日時点で有効かを確かめるには、[`Client::valid_on`]（`valid`）で日付を指定して取得し、
    /// その結果に対してこのメソッドを使います。
    pub fn is_registered(&self) -> bool {
        matches!(self.process.as_str(), "01" | "02")
            && self.disposal_date.is_empty()
            && self.expire_date.is_empty()
    }

    /// 法人か。
    pub fn is_corporation(&self) -> bool {
        self.kind == "2"
    }
}

/// 応答の JSON（`type=21`）を解析します。
pub fn parse_json(json: &str) -> Result<Response, Error> {
    serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| Error::Parse(e.to_string()))
}

/// 登録番号の一覧を検証し、`number=...` を作ります（1〜10 件、`T` + 13桁）。
///
/// 個人事業者の登録番号はチェックデジットの検証をしません（法人番号と同じ計算式とは限らないため）。
pub fn numbers_param(numbers: &[&str]) -> Result<String, Error> {
    if numbers.is_empty() || numbers.len() > 10 {
        return Err(Error::Invalid(format!(
            "登録番号は 1〜10 件です（{} 件を指定）",
            numbers.len()
        )));
    }
    let parsed: Vec<String> = numbers
        .iter()
        .map(|n| {
            InvoiceNumber::parse(n)
                .map(|i| i.to_string())
                .map_err(|e| Error::Invalid(format!("登録番号 {n:?}: {e}")))
        })
        .collect::<Result<_, _>>()?;
    Ok(format!("number={}", parsed.join(",")))
}

/// 期間を指定する検索（diff）のクエリ文字列を作ります。
///
/// `division` は `Some(true)` で法人だけ、`Some(false)` で個人だけ、`None` で両方です。
pub fn diff_query(
    from: &str,
    to: &str,
    division: Option<bool>,
    divide: u32,
) -> Result<String, Error> {
    check_range(from, to, "2021-10-01")?;
    if !(1..=999_999).contains(&divide) {
        return Err(Error::Invalid("分割番号は 1〜999999 です".into()));
    }
    let mut q = format!("from={from}&to={to}");
    if let Some(corp) = division {
        q.push_str(if corp { "&division=2" } else { "&division=1" });
    }
    if divide != 1 {
        q.push_str(&format!("&divide={divide}"));
    }
    Ok(q)
}

/// 適格請求書発行事業者公表システム Web-API のクライアント。
#[cfg(feature = "client")]
pub struct Client {
    app_id: String,
    base_url: String,
    agent: ureq::Agent,
}

#[cfg(feature = "client")]
impl Client {
    /// アプリケーション ID を指定して作ります。
    pub fn new(app_id: &str) -> Self {
        Self::with_base_url(app_id, DEFAULT_BASE_URL)
    }

    /// URL を指定して作ります（試験用のサーバーなど）。
    pub fn with_base_url(app_id: &str, base_url: &str) -> Self {
        Self {
            app_id: app_id.trim().to_string(),
            base_url: base_url.trim_end_matches('/').to_string(),
            agent: crate::http::agent(),
        }
    }

    fn get(&self, func: &str, query: &str) -> Result<Response, Error> {
        if self.app_id.is_empty() {
            return Err(Error::Invalid(
                "アプリケーション ID を指定してください".into(),
            ));
        }
        let url = format!(
            "{}/{func}?id={}&{query}&type=21",
            self.base_url,
            crate::percent_encode(&self.app_id)
        );
        parse_json(&crate::http::get(&self.agent, &url)?)
    }

    /// 登録番号を指定して取得します（10件まで）。`history` で履歴情報も取得します。
    pub fn by_numbers(&self, numbers: &[&str], history: bool) -> Result<Response, Error> {
        self.get(
            "num",
            &format!("{}&history={}", numbers_param(numbers)?, history as u8),
        )
    }

    /// 登録番号と日付（`YYYY-MM-DD`）を指定し、その日時点の情報を取得します（10件まで）。
    pub fn valid_on(&self, numbers: &[&str], day: &str) -> Result<Response, Error> {
        crate::parse_date(day, "day")?;
        self.get("valid", &format!("{}&day={day}", numbers_param(numbers)?))
    }

    /// 期間を指定して、更新のあった公表情報を取得します（分割された1回分）。
    pub fn diff(
        &self,
        from: &str,
        to: &str,
        division: Option<bool>,
        divide: u32,
    ) -> Result<Response, Error> {
        self.get("diff", &diff_query(from, to, division, divide)?)
    }

    /// 期間を指定して、分割されたものをすべて取得します。
    pub fn diff_all(
        &self,
        from: &str,
        to: &str,
        division: Option<bool>,
    ) -> Result<Vec<Announcement>, Error> {
        let first = self.diff(from, to, division, 1)?;
        let size = first.divide_size().max(1);
        let mut all = first.announcement;
        for d in 2..=size {
            all.extend(self.diff(from, to, division, d)?.announcement);
        }
        Ok(all)
    }
}
