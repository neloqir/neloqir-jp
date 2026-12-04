//! 法人番号システム Web-API（Ver.4.0）。応答形式は XML（Unicode, `type=12`）を使います。

use crate::{check_range, percent_encode, Error};
use jp_corporate_number::CorporateNumber;

/// 既定の URL（バージョン 4 まで含む）。
pub const DEFAULT_BASE_URL: &str = "https://api.houjin-bangou.nta.go.jp/4";

/// 応答（ヘッダと法人の一覧）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Response {
    /// 最終更新年月日。
    pub last_update_date: String,
    /// 総件数。
    pub count: u32,
    /// 分割番号。
    pub divide_number: u32,
    /// 分割数。2,000 件を超えると分割されます。
    pub divide_size: u32,
    /// 法人。
    pub corporations: Vec<Corporation>,
}

/// 法人等の情報（リソース定義書の項目）。値は文字列のままです。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corporation {
    /// 一連番号。
    pub sequence_number: String,
    /// 法人番号。
    pub corporate_number: String,
    /// 処理区分（`01` 新規、`11` 商号の変更、`12` 国内所在地の変更、`21` 登記記録の閉鎖等 …）。
    pub process: String,
    /// 訂正区分。
    pub correct: String,
    /// 更新年月日。
    pub update_date: String,
    /// 変更年月日。
    pub change_date: String,
    /// 商号又は名称。
    pub name: String,
    /// 商号又は名称イメージ ID。
    pub name_image_id: String,
    /// 法人種別（`101` 国の機関、`201` 地方公共団体、`301` 株式会社、`305` 合同会社 …）。
    pub kind: String,
    /// 国内所在地（都道府県）。
    pub prefecture_name: String,
    /// 国内所在地（市区町村）。
    pub city_name: String,
    /// 国内所在地（丁目番地等）。
    pub street_number: String,
    /// 国内所在地イメージ ID。
    pub address_image_id: String,
    /// 都道府県コード。
    pub prefecture_code: String,
    /// 市区町村コード。
    pub city_code: String,
    /// 郵便番号。
    pub post_code: String,
    /// 国外所在地。
    pub address_outside: String,
    /// 国外所在地イメージ ID。
    pub address_outside_image_id: String,
    /// 登記記録の閉鎖等年月日。
    pub close_date: String,
    /// 登記記録の閉鎖等の事由。
    pub close_cause: String,
    /// 承継先法人番号。
    pub successor_corporate_number: String,
    /// 変更事由の詳細。
    pub change_cause: String,
    /// 法人番号指定年月日。
    pub assignment_date: String,
    /// 最新履歴（`1` 最新、`0` 過去）。
    pub latest: String,
    /// 商号又は名称（英語表記）。
    pub en_name: String,
    /// 国内所在地（都道府県）（英語表記）。
    pub en_prefecture_name: String,
    /// 国内所在地（市区町村丁目番地等）（英語表記）。
    pub en_city_name: String,
    /// 国外所在地（英語表記）。
    pub en_address_outside: String,
    /// フリガナ。
    pub furigana: String,
    /// 検索対象除外。
    pub hihyoji: String,
}

impl Corporation {
    /// 所在地（都道府県＋市区町村＋丁目番地等、国外なら国外所在地）。
    pub fn address(&self) -> String {
        if self.prefecture_name.is_empty() && !self.address_outside.is_empty() {
            return self.address_outside.clone();
        }
        format!(
            "{}{}{}",
            self.prefecture_name, self.city_name, self.street_number
        )
    }

    /// 登記記録が閉鎖等されているか。
    pub fn is_closed(&self) -> bool {
        !self.close_date.is_empty()
    }

    /// 法人種別の名前。
    pub fn kind_name(&self) -> &'static str {
        match self.kind.as_str() {
            "101" => "国の機関",
            "201" => "地方公共団体",
            "301" => "株式会社",
            "302" => "有限会社",
            "303" => "合名会社",
            "304" => "合資会社",
            "305" => "合同会社",
            "399" => "その他の設立登記法人",
            "401" => "外国会社等",
            "499" => "その他",
            _ => "",
        }
    }
}

/// 応答の XML（`type=12`）を解析します。
pub fn parse_xml(xml: &str) -> Result<Response, Error> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| Error::Parse(e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "corporations" {
        return Err(Error::Parse(format!(
            "ルート要素が corporations ではありません: {}",
            root.tag_name().name()
        )));
    }
    let text = |n: roxmltree::Node, name: &str| -> String {
        n.children()
            .find(|c| c.is_element() && c.tag_name().name() == name)
            .and_then(|c| c.text())
            .unwrap_or("")
            .to_string()
    };
    let num = |n: roxmltree::Node, name: &str| -> Result<u32, Error> {
        let t = text(n, name);
        if t.is_empty() {
            return Ok(0);
        }
        t.parse()
            .map_err(|_| Error::Parse(format!("{name} が数値ではありません: {t}")))
    };
    let mut res = Response {
        last_update_date: text(root, "lastUpdateDate"),
        count: num(root, "count")?,
        divide_number: num(root, "divideNumber")?,
        divide_size: num(root, "divideSize")?,
        corporations: Vec::new(),
    };
    for c in root
        .children()
        .filter(|c| c.is_element() && c.tag_name().name() == "corporation")
    {
        res.corporations.push(Corporation {
            sequence_number: text(c, "sequenceNumber"),
            corporate_number: text(c, "corporateNumber"),
            process: text(c, "process"),
            correct: text(c, "correct"),
            update_date: text(c, "updateDate"),
            change_date: text(c, "changeDate"),
            name: text(c, "name"),
            name_image_id: text(c, "nameImageId"),
            kind: text(c, "kind"),
            prefecture_name: text(c, "prefectureName"),
            city_name: text(c, "cityName"),
            street_number: text(c, "streetNumber"),
            address_image_id: text(c, "addressImageId"),
            prefecture_code: text(c, "prefectureCode"),
            city_code: text(c, "cityCode"),
            post_code: text(c, "postCode"),
            address_outside: text(c, "addressOutside"),
            address_outside_image_id: text(c, "addressOutsideImageId"),
            close_date: text(c, "closeDate"),
            close_cause: text(c, "closeCause"),
            successor_corporate_number: text(c, "successorCorporateNumber"),
            change_cause: text(c, "changeCause"),
            assignment_date: text(c, "assignmentDate"),
            latest: text(c, "latest"),
            en_name: text(c, "enName"),
            en_prefecture_name: text(c, "enPrefectureName"),
            en_city_name: text(c, "enCityName"),
            en_address_outside: text(c, "enAddressOutside"),
            furigana: text(c, "furigana"),
            hihyoji: text(c, "hihyoji"),
        });
    }
    Ok(res)
}

/// 法人種別（検索条件）。応答の法人種別コードとは値が違います。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 国の機関（`01`）。
    National,
    /// 地方公共団体（`02`）。
    LocalGovernment,
    /// 設立登記法人（`03`）。
    Registered,
    /// 外国会社等・その他（`04`）。
    ForeignOrOther,
}

impl Kind {
    fn code(self) -> &'static str {
        match self {
            Kind::National => "01",
            Kind::LocalGovernment => "02",
            Kind::Registered => "03",
            Kind::ForeignOrOther => "04",
        }
    }
}

fn check_address(address: &str) -> Result<(), Error> {
    let ok = address.chars().all(|c| c.is_ascii_digit())
        && match address.len() {
            2 => address == "99" || (1..=47).contains(&address.parse::<u32>().unwrap_or(0)),
            5 => (1..=47).contains(&address[..2].parse::<u32>().unwrap_or(0)),
            _ => false,
        };
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(format!(
            "所在地は都道府県コード2桁（01〜47、国外は99）か、都道府県＋市区町村コードの5桁です: {address:?}"
        )))
    }
}

fn push_common(
    q: &mut String,
    address: &Option<String>,
    kinds: &[Kind],
    divide: u32,
) -> Result<(), Error> {
    if let Some(a) = address {
        check_address(a)?;
        q.push_str(&format!("&address={a}"));
    }
    if kinds.len() > 4 {
        return Err(Error::Invalid("法人種別は4つまでです".into()));
    }
    if !kinds.is_empty() {
        q.push_str("&kind=");
        q.push_str(&kinds.iter().map(|k| k.code()).collect::<Vec<_>>().join(","));
    }
    if !(1..=99_999).contains(&divide) {
        return Err(Error::Invalid("分割番号は 1〜99999 です".into()));
    }
    if divide != 1 {
        q.push_str(&format!("&divide={divide}"));
    }
    Ok(())
}

/// 取得期間を指定する検索（diff）の条件。
#[derive(Debug, Clone, PartialEq)]
pub struct DiffQuery {
    /// 取得期間の開始日（`YYYY-MM-DD`、2015-12-01 以降）。
    pub from: String,
    /// 取得期間の終了日（`YYYY-MM-DD`、開始日から 50 日以内）。
    pub to: String,
    /// 所在地（都道府県コード2桁、または都道府県＋市区町村の5桁）。
    pub address: Option<String>,
    /// 法人種別（4つまで）。
    pub kinds: Vec<Kind>,
    /// 分割番号（1 から）。
    pub divide: u32,
}

impl DiffQuery {
    /// 期間だけを指定した条件。
    pub fn new(from: &str, to: &str) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            address: None,
            kinds: Vec::new(),
            divide: 1,
        }
    }

    /// クエリ文字列（`id` と `type` 以外）を作ります。
    pub fn to_query(&self) -> Result<String, Error> {
        check_range(&self.from, &self.to, "2015-12-01")?;
        let mut q = format!("from={}&to={}", self.from, self.to);
        push_common(&mut q, &self.address, &self.kinds, self.divide)?;
        Ok(q)
    }
}

/// 法人名の検索方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// 前方一致（`1`、既定）。
    #[default]
    Prefix,
    /// 部分一致（`2`）。
    Partial,
}

/// 法人名の検索対象。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    /// JIS 第一・第二水準、あいまい検索（`1`、既定）。
    #[default]
    Fuzzy,
    /// JIS 第一〜第四水準、完全一致検索（`2`）。
    Exact,
    /// 英語表記（`3`）。
    English,
}

/// 法人名を指定する検索（name）の条件。
#[derive(Debug, Clone, PartialEq)]
pub struct NameQuery {
    /// 商号又は名称（1つ）。
    pub name: String,
    /// 検索方式。
    pub mode: Mode,
    /// 検索対象。
    pub target: Target,
    /// 所在地。
    pub address: Option<String>,
    /// 法人種別（4つまで）。
    pub kinds: Vec<Kind>,
    /// 変更履歴（過去の商号・所在地）も検索するか（既定: しない）。
    pub change: bool,
    /// 登記記録の閉鎖等された法人も含めるか（既定: 含める）。
    pub close: bool,
    /// 法人番号指定年月日の範囲（`YYYY-MM-DD`、2015-10-05 以降）。
    pub assignment: Option<(String, String)>,
    /// 分割番号（1 から）。
    pub divide: u32,
}

impl NameQuery {
    /// 名前だけを指定した条件（前方一致・あいまい検索、閉鎖等を含む）。
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            mode: Mode::default(),
            target: Target::default(),
            address: None,
            kinds: Vec::new(),
            change: false,
            close: true,
            assignment: None,
            divide: 1,
        }
    }

    /// クエリ文字列（`id` と `type` 以外）を作ります。
    pub fn to_query(&self) -> Result<String, Error> {
        if self.name.trim().is_empty() {
            return Err(Error::Invalid("法人名を指定してください".into()));
        }
        let mut q = format!(
            "name={}&mode={}&target={}&change={}&close={}",
            percent_encode(self.name.trim()),
            match self.mode {
                Mode::Prefix => 1,
                Mode::Partial => 2,
            },
            match self.target {
                Target::Fuzzy => 1,
                Target::Exact => 2,
                Target::English => 3,
            },
            self.change as u8,
            self.close as u8
        );
        if let Some((from, to)) = &self.assignment {
            let (f, t) = (
                crate::parse_date(from, "from")?,
                crate::parse_date(to, "to")?,
            );
            if f < crate::parse_date("2015-10-05", "")? {
                return Err(Error::Invalid(
                    "法人番号指定年月日の開始は 2015-10-05 以降です".into(),
                ));
            }
            if t < f {
                return Err(Error::Invalid("to は from 以降の日付です".into()));
            }
            q.push_str(&format!("&from={from}&to={to}"));
        }
        push_common(&mut q, &self.address, &self.kinds, self.divide)?;
        Ok(q)
    }
}

/// 法人番号の一覧を検証し、クエリ文字列（`number=...&history=...`）を作ります。
///
/// 1〜10 件で、各番号はチェックデジットまで正しくなければなりません。
pub fn numbers_query(numbers: &[&str], history: bool) -> Result<String, Error> {
    if numbers.is_empty() || numbers.len() > 10 {
        return Err(Error::Invalid(format!(
            "法人番号は 1〜10 件です（{} 件を指定）",
            numbers.len()
        )));
    }
    let parsed: Vec<String> = numbers
        .iter()
        .map(|n| {
            CorporateNumber::parse(n)
                .map(|c| c.as_str().to_string())
                .map_err(|e| Error::Invalid(format!("法人番号 {n:?}: {e}")))
        })
        .collect::<Result<_, _>>()?;
    Ok(format!(
        "number={}&history={}",
        parsed.join(","),
        history as u8
    ))
}

/// 法人番号システム Web-API のクライアント。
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
            "{}/{func}?id={}&{query}&type=12",
            self.base_url,
            percent_encode(&self.app_id)
        );
        parse_xml(&crate::http::get(&self.agent, &url)?)
    }

    /// 法人番号を指定して取得します（10件まで）。`history` で変更履歴も取得します。
    pub fn by_numbers(&self, numbers: &[&str], history: bool) -> Result<Response, Error> {
        self.get("num", &numbers_query(numbers, history)?)
    }

    /// 取得期間を指定して、更新のあった法人を取得します（分割された1回分）。
    pub fn diff(&self, q: &DiffQuery) -> Result<Response, Error> {
        self.get("diff", &q.to_query()?)
    }

    /// 法人名を指定して取得します（分割された1回分）。
    pub fn by_name(&self, q: &NameQuery) -> Result<Response, Error> {
        self.get("name", &q.to_query()?)
    }

    /// 取得期間を指定して、分割されたものをすべて取得します。
    pub fn diff_all(&self, q: &DiffQuery) -> Result<Vec<Corporation>, Error> {
        let mut q = q.clone();
        q.divide = 1;
        collect_all(|d| {
            q.divide = d;
            self.diff(&q)
        })
    }

    /// 法人名を指定して、分割されたものをすべて取得します。
    pub fn by_name_all(&self, q: &NameQuery) -> Result<Vec<Corporation>, Error> {
        let mut q = q.clone();
        collect_all(|d| {
            q.divide = d;
            self.by_name(&q)
        })
    }
}

#[cfg(feature = "client")]
fn collect_all(
    mut fetch: impl FnMut(u32) -> Result<Response, Error>,
) -> Result<Vec<Corporation>, Error> {
    let first = fetch(1)?;
    let size = first.divide_size.max(1);
    let mut all = first.corporations;
    for d in 2..=size {
        all.extend(fetch(d)?.corporations);
    }
    Ok(all)
}
