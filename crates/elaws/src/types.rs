//! 法令API v2 の JSON レスポンスの型。
//!
//! API 側の項目追加や型の揺れ（数値と文字列）で壊れないよう、項目はすべて
//! `Option` にし、文字列・数値・真偽値のどれでも受け付けます。
//! 型にない項目は `extra` に残ります。

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

fn lenient_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Null => None,
        Value::String(s) => Some(s),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        other => Some(other.to_string()),
    })
}

fn lenient_u64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    })
}

macro_rules! lenient_struct {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $field:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            $(
                $(#[$fm])*
                #[serde(default, deserialize_with = "lenient_string", skip_serializing_if = "Option::is_none")]
                pub $field: Option<String>,
            )*
            /// 型に定義していない項目。
            #[serde(flatten)]
            pub extra: Map<String, Value>,
        }
    };
}

lenient_struct! {
    /// 法令の基本情報（`law_info`）。
    LawInfo {
        /// 法令種別（`Act` など）。
        law_type,
        /// 法令ID。
        law_id,
        /// 法令番号。
        law_num,
        /// 法令番号の元号。
        law_num_era,
        /// 法令番号の年。
        law_num_year,
        /// 法令番号の種別。
        law_num_type,
        /// 法令番号の番号。
        law_num_num,
        /// 公布日。
        promulgation_date,
    }
}

lenient_struct! {
    /// 法令履歴の情報（`revision_info` / `current_revision_info`）。
    RevisionInfo {
        /// 法令履歴ID。
        law_revision_id,
        /// 法令種別。
        law_type,
        /// 題名。
        law_title,
        /// 題名の読み。
        law_title_kana,
        /// 略称。
        abbrev,
        /// 分類。
        category,
        /// 更新日時。
        updated,
        /// 改正法令の公布日。
        amendment_promulgate_date,
        /// 改正の施行日。
        amendment_enforcement_date,
        /// 施行日に関する注記。
        amendment_enforcement_comment,
        /// 施行予定日。
        amendment_scheduled_enforcement_date,
        /// 改正法令の法令ID。
        amendment_law_id,
        /// 改正法令の題名。
        amendment_law_title,
        /// 改正法令の題名の読み。
        amendment_law_title_kana,
        /// 改正法令の法令番号。
        amendment_law_num,
        /// 改正の種別。
        amendment_type,
        /// 廃止の状態。
        repeal_status,
        /// 廃止日。
        repeal_date,
        /// 廃止後も効力を有するか。
        remain_in_force,
        /// 新規制定・被改正など。
        mission,
        /// 現在の履歴の状態。
        current_revision_status,
    }
}

/// `/laws`（法令一覧）の1件。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LawEntry {
    /// 基本情報。
    #[serde(default)]
    pub law_info: Option<LawInfo>,
    /// 指定時点の履歴情報。
    #[serde(default)]
    pub revision_info: Option<RevisionInfo>,
    /// 現在の履歴情報。
    #[serde(default)]
    pub current_revision_info: Option<RevisionInfo>,
    /// 型に定義していない項目。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl LawEntry {
    /// 法令ID。
    pub fn law_id(&self) -> Option<&str> {
        self.law_info.as_ref()?.law_id.as_deref()
    }

    /// 題名（指定時点 → 現在の順に探す）。
    pub fn title(&self) -> Option<&str> {
        self.revision_info
            .as_ref()
            .and_then(|r| r.law_title.as_deref())
            .or_else(|| self.current_revision_info.as_ref()?.law_title.as_deref())
    }
}

/// `/laws` のレスポンス。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LawsResponse {
    /// 総件数。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub total_count: Option<u64>,
    /// 今回返った件数。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub count: Option<u64>,
    /// 次ページの offset。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub next_offset: Option<u64>,
    /// 法令。
    #[serde(default)]
    pub laws: Vec<LawEntry>,
    /// 型に定義していない項目。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// キーワード検索でヒットした文。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sentence {
    /// 位置（条・項など）。
    #[serde(default, deserialize_with = "lenient_string")]
    pub position: Option<String>,
    /// ヒット箇所をタグで囲んだ本文。
    #[serde(default)]
    pub text: String,
}

impl Sentence {
    /// ハイライト用のタグを除いた本文。
    pub fn plain_text(&self) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut in_tag = false;
        for c in self.text.chars() {
            match c {
                '<' => in_tag = true,
                '>' if in_tag => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        out
    }
}

/// キーワード検索の1件。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeywordItem {
    /// 基本情報。
    #[serde(default)]
    pub law_info: Option<LawInfo>,
    /// 履歴情報。
    #[serde(default)]
    pub revision_info: Option<RevisionInfo>,
    /// ヒットした文。
    #[serde(default)]
    pub sentences: Vec<Sentence>,
    /// 型に定義していない項目。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `/keyword` のレスポンス。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeywordResponse {
    /// ヒットした法令の総数。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub total_count: Option<u64>,
    /// ヒットした文の数。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub sentence_count: Option<u64>,
    /// 次ページの offset。
    #[serde(default, deserialize_with = "lenient_u64")]
    pub next_offset: Option<u64>,
    /// 結果。
    #[serde(default)]
    pub items: Vec<KeywordItem>,
    /// 型に定義していない項目。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 法令種別（`law_type` パラメータ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LawType {
    /// 憲法。
    Constitution,
    /// 法律。
    Act,
    /// 政令。
    CabinetOrder,
    /// 勅令。
    ImperialOrder,
    /// 府省令。
    MinisterialOrdinance,
    /// 規則。
    Rule,
    /// その他。
    Misc,
}

impl LawType {
    /// API に渡す文字列。
    pub fn as_str(self) -> &'static str {
        match self {
            LawType::Constitution => "Constitution",
            LawType::Act => "Act",
            LawType::CabinetOrder => "CabinetOrder",
            LawType::ImperialOrder => "ImperialOrder",
            LawType::MinisterialOrdinance => "MinisterialOrdinance",
            LawType::Rule => "Rule",
            LawType::Misc => "Misc",
        }
    }
}

/// 法令本文ファイルの形式（`/law_file/{file_type}/...`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileType {
    /// 法令XML。
    Xml,
    /// JSON。
    Json,
    /// HTML。
    Html,
    /// RTF。
    Rtf,
    /// Word。
    Docx,
}

impl FileType {
    /// パスに使う文字列。
    pub fn as_str(self) -> &'static str {
        match self {
            FileType::Xml => "xml",
            FileType::Json => "json",
            FileType::Html => "html",
            FileType::Rtf => "rtf",
            FileType::Docx => "docx",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_response_from_documented_shape() {
        let json = r#"{
          "total_count": 160, "sentence_count": 100, "next_offset": 100,
          "items": [{
            "law_info": {"law_type": "Act", "law_id": "332AC0000000026",
              "law_num": "昭和三十二年法律第二十六号", "law_num_era": "Showa",
              "law_num_year": 32, "law_num_type": "Act", "law_num_num": "026",
              "promulgation_date": "1957-03-31"},
            "revision_info": {"law_revision_id": "x", "law_title": "見本法",
              "remain_in_force": false, "new_field": 1},
            "sentences": [{"position": "mainprovision", "text": "<span>人工知能</span>の研究"}]
          }]
        }"#;
        let r: KeywordResponse = serde_json::from_str(json).unwrap();
        assert_eq!(r.total_count, Some(160));
        let item = &r.items[0];
        let info = item.law_info.as_ref().unwrap();
        assert_eq!(info.law_num_year.as_deref(), Some("32"));
        let rev = item.revision_info.as_ref().unwrap();
        assert_eq!(rev.remain_in_force.as_deref(), Some("false"));
        assert_eq!(rev.extra.get("new_field"), Some(&Value::from(1)));
        assert_eq!(item.sentences[0].plain_text(), "人工知能の研究");
    }

    #[test]
    fn laws_response_is_lenient() {
        let r: LawsResponse = serde_json::from_str(
            r#"{"total_count":"2","laws":[{"law_info":{"law_id":"A"},"current_revision_info":{"law_title":"T"}},{}]}"#,
        )
        .unwrap();
        assert_eq!(r.total_count, Some(2));
        assert_eq!(r.laws[0].law_id(), Some("A"));
        assert_eq!(r.laws[0].title(), Some("T"));
        assert_eq!(r.laws[1].law_id(), None);
    }
}
