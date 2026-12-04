//! # elaws
//!
//! デジタル庁の **e-Gov 法令API Version2** のクライアントと、
//! **法令標準XML** のパーサーです。
//!
//! - 法令一覧の検索（`/laws`）、条文のキーワード検索（`/keyword`）、
//!   改正履歴（`/law_revisions`）、本文の取得（`/law_data`・`/law_file`）
//! - 時点（`asof`）を指定して、過去の条文を取得
//! - 法令XMLを「章・節 → 条 → 項 → 号 → 号の細分」に構造化し、
//!   条番号で引いたりプレーンテキストにしたりできます
//!
//! XML パーサーだけを使う場合は `default-features = false` にすると、
//! HTTP クライアントの依存を外せます。
//!
//! ```
//! let xml = r#"<Law Era="Reiwa" LawType="Act"><LawNum>令和元年法律第一号</LawNum>
//!   <LawBody><LawTitle>見本法</LawTitle><MainProvision>
//!   <Article Num="1"><ArticleTitle>第一条</ArticleTitle>
//!   <Paragraph Num="1"><ParagraphSentence><Sentence>本文。</Sentence></ParagraphSentence></Paragraph>
//!   </Article></MainProvision></LawBody></Law>"#;
//! let law = elaws::parse_law(xml).unwrap();
//! assert_eq!(law.article("1").unwrap().paragraphs[0].text, "本文。");
//! ```
//!
//! ## 出典の表示
//!
//! e-Gov 法令検索のデータは政府標準利用規約に基づいて提供されています。
//! 取得したデータを公開する場合は、出典（e-Gov法令検索）を表示してください。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(feature = "client")]
mod client;
mod types;
mod xml;

#[cfg(feature = "client")]
pub use client::{Client, Error, KeywordQuery, LawsQuery, Params, DEFAULT_BASE_URL};
pub use types::{
    FileType, KeywordItem, KeywordResponse, LawEntry, LawInfo, LawType, LawsResponse, RevisionInfo,
    Sentence,
};
pub use xml::{parse_law, text_of, Article, Item, Law, Paragraph, SupplProvision, XmlError};
