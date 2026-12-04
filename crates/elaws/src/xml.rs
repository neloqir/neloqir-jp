//! 法令標準XML（e-Gov 法令検索が提供する法令XML）のパーサー。
//!
//! `<Law>` 要素を探して、題名・法令番号・本則の条・附則を構造化します。
//! 法令API v1 のレスポンス（`<DataRoot>` で包まれたもの）や、
//! v2 の法令本文ファイル（XML）のどちらも読めます。

use roxmltree::{Document, Node};
use serde::Serialize;
use std::fmt;

/// XML の解析エラー。
#[derive(Debug)]
pub enum XmlError {
    /// XML として不正。
    Xml(roxmltree::Error),
    /// `<Law>` 要素が見つからない。
    NoLawElement,
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XmlError::Xml(e) => write!(f, "invalid XML: {e}"),
            XmlError::NoLawElement => f.write_str("no <Law> element found"),
        }
    }
}

impl std::error::Error for XmlError {}

/// 法令。
#[derive(Debug, Clone, Default, Serialize)]
pub struct Law {
    /// 元号（`Meiji`・`Taisho`・`Showa`・`Heisei`・`Reiwa`）。
    pub era: Option<String>,
    /// 年。
    pub year: Option<String>,
    /// 番号。
    pub num: Option<String>,
    /// 法令の種類（`Constitution`・`Act`・`CabinetOrder` など）。
    pub law_type: Option<String>,
    /// 法令番号（例: 平成五年法律第八十八号）。
    pub law_num: String,
    /// 題名。
    pub title: String,
    /// 題名の読み。
    pub title_kana: Option<String>,
    /// 略称。
    pub abbrev: Option<String>,
    /// 本則の条（章・節の中にあるものも、出現順に平らにしたもの）。
    pub articles: Vec<Article>,
    /// 条を持たない本則の項（条のない短い法令など）。
    pub main_paragraphs: Vec<Paragraph>,
    /// 附則。
    pub suppl_provisions: Vec<SupplProvision>,
}

/// 条。
#[derive(Debug, Clone, Default, Serialize)]
pub struct Article {
    /// `Num` 属性（例: `1`、第二条の二なら `2_2`）。
    pub num: String,
    /// 条名（例: `第一条`）。
    pub title: String,
    /// 見出し（例: `（目的）`）。
    pub caption: Option<String>,
    /// この条が属する編・章・節などの見出し（外側から順）。
    pub path: Vec<String>,
    /// 項。
    pub paragraphs: Vec<Paragraph>,
    /// 削除された条か（`Delete="true"`）。
    pub deleted: bool,
}

/// 項。
#[derive(Debug, Clone, Default, Serialize)]
pub struct Paragraph {
    /// `Num` 属性。
    pub num: String,
    /// 項番号の表記（第1項は通常空、第2項以降は `２` など）。
    pub label: String,
    /// 本文。
    pub text: String,
    /// 号。
    pub items: Vec<Item>,
}

/// 号・号の細分（イ、ロ…）。
#[derive(Debug, Clone, Default, Serialize)]
pub struct Item {
    /// 号名（例: `一`、`イ`）。
    pub title: String,
    /// 本文。
    pub text: String,
    /// 細分。
    pub children: Vec<Item>,
}

/// 附則。
#[derive(Debug, Clone, Default, Serialize)]
pub struct SupplProvision {
    /// ラベル（例: `附　則`）。
    pub label: String,
    /// 改正法令の法令番号（`AmendLawNum` 属性。制定時の附則では空）。
    pub amend_law_num: Option<String>,
    /// 抄録か（`Extract="true"`）。
    pub extract: bool,
    /// 条。
    pub articles: Vec<Article>,
    /// 条を持たない項。
    pub paragraphs: Vec<Paragraph>,
}

const PATH_ELEMENTS: &[(&str, &str)] = &[
    ("Part", "PartTitle"),
    ("Chapter", "ChapterTitle"),
    ("Section", "SectionTitle"),
    ("Subsection", "SubsectionTitle"),
    ("Division", "DivisionTitle"),
];

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| c.has_tag_name(name))
}

fn children<'a, 'i: 'a>(
    node: Node<'a, 'i>,
    name: &'a str,
) -> impl Iterator<Item = Node<'a, 'i>> + 'a {
    node.children().filter(move |c| c.has_tag_name(name))
}

/// 要素の中の文字列（ルビ `<Rt>` は除く。`<Column>` は全角スペースで区切る）。
pub fn text_of(node: Node<'_, '_>) -> String {
    let mut out = String::new();
    collect_text(node, &mut out);
    out.trim().to_string()
}

fn collect_text(node: Node<'_, '_>, out: &mut String) {
    for c in node.children() {
        if c.is_text() {
            if let Some(t) = c.text() {
                // 整形用の改行・インデントは捨てる
                if !t.trim().is_empty() {
                    out.push_str(t.trim_matches(|ch: char| ch == '\n' || ch == '\r' || ch == '\t'));
                }
            }
        } else if c.is_element() {
            match c.tag_name().name() {
                "Rt" => {}
                "Column" => {
                    if !out.is_empty() && !out.ends_with('\u{3000}') {
                        out.push('\u{3000}');
                    }
                    collect_text(c, out);
                }
                _ => collect_text(c, out),
            }
        }
    }
}

/// 文字列から法令XMLを解析します。
pub fn parse_law(xml: &str) -> Result<Law, XmlError> {
    let doc = Document::parse(xml).map_err(XmlError::Xml)?;
    let law = doc
        .descendants()
        .find(|n| n.has_tag_name("Law"))
        .ok_or(XmlError::NoLawElement)?;

    let mut out = Law {
        era: law.attribute("Era").map(str::to_string),
        year: law.attribute("Year").map(str::to_string),
        num: law.attribute("Num").map(str::to_string),
        law_type: law.attribute("LawType").map(str::to_string),
        law_num: child(law, "LawNum").map(text_of).unwrap_or_default(),
        ..Default::default()
    };

    let Some(body) = child(law, "LawBody") else {
        return Ok(out);
    };
    if let Some(title) = child(body, "LawTitle") {
        out.title = text_of(title);
        out.title_kana = title.attribute("Kana").map(str::to_string);
        out.abbrev = title
            .attribute("Abbrev")
            .map(str::to_string)
            .filter(|s| !s.is_empty());
    }
    if let Some(main) = child(body, "MainProvision") {
        walk_provision(main, &mut Vec::new(), &mut out.articles);
        out.main_paragraphs = children(main, "Paragraph").map(parse_paragraph).collect();
    }
    for sp in children(body, "SupplProvision") {
        let mut articles = Vec::new();
        walk_provision(sp, &mut Vec::new(), &mut articles);
        out.suppl_provisions.push(SupplProvision {
            label: child(sp, "SupplProvisionLabel")
                .map(text_of)
                .unwrap_or_default(),
            amend_law_num: sp
                .attribute("AmendLawNum")
                .map(str::to_string)
                .filter(|s| !s.is_empty()),
            extract: sp.attribute("Extract") == Some("true"),
            articles,
            paragraphs: children(sp, "Paragraph").map(parse_paragraph).collect(),
        });
    }
    Ok(out)
}

/// 編・章・節…をたどって条を集める。
fn walk_provision(node: Node<'_, '_>, path: &mut Vec<String>, out: &mut Vec<Article>) {
    for c in node.children().filter(Node::is_element) {
        let name = c.tag_name().name();
        if name == "Article" {
            out.push(parse_article(c, path));
        } else if let Some((_, title_tag)) = PATH_ELEMENTS.iter().find(|(el, _)| *el == name) {
            let title = child(c, title_tag).map(text_of).unwrap_or_default();
            path.push(title);
            walk_provision(c, path, out);
            path.pop();
        }
    }
}

fn parse_article(node: Node<'_, '_>, path: &[String]) -> Article {
    Article {
        num: node.attribute("Num").unwrap_or_default().to_string(),
        title: child(node, "ArticleTitle").map(text_of).unwrap_or_default(),
        caption: child(node, "ArticleCaption")
            .map(text_of)
            .filter(|s| !s.is_empty()),
        path: path.to_vec(),
        paragraphs: children(node, "Paragraph").map(parse_paragraph).collect(),
        deleted: node.attribute("Delete") == Some("true"),
    }
}

fn parse_paragraph(node: Node<'_, '_>) -> Paragraph {
    Paragraph {
        num: node.attribute("Num").unwrap_or_default().to_string(),
        label: child(node, "ParagraphNum").map(text_of).unwrap_or_default(),
        text: child(node, "ParagraphSentence")
            .map(text_of)
            .unwrap_or_default(),
        items: children(node, "Item")
            .map(|n| parse_item(n, "Item", 0))
            .collect(),
    }
}

/// `Item` → `Subitem1` → `Subitem2` … `Subitem10` の再帰。
fn parse_item(node: Node<'_, '_>, tag: &str, depth: usize) -> Item {
    let title = child(node, &format!("{tag}Title"))
        .map(text_of)
        .unwrap_or_default();
    let text = child(node, &format!("{tag}Sentence"))
        .map(text_of)
        .unwrap_or_default();
    let next = format!("Subitem{}", depth + 1);
    let kids = if depth < 10 {
        node.children()
            .filter(|c| c.has_tag_name(next.as_str()))
            .map(|c| parse_item(c, &next, depth + 1))
            .collect()
    } else {
        Vec::new()
    };
    Item {
        title,
        text,
        children: kids,
    }
}

impl Law {
    /// `Num` 属性（`"1"`、`"2_2"`）か条名（`"第一条"`）で本則の条を探します。
    pub fn article(&self, key: &str) -> Option<&Article> {
        self.articles
            .iter()
            .find(|a| a.num == key || a.title == key)
    }

    /// 全文のプレーンテキスト。
    pub fn to_plain_text(&self) -> String {
        let mut s = String::new();
        s.push_str(&self.title);
        if !self.law_num.is_empty() {
            s.push_str(&format!("（{}）", self.law_num));
        }
        s.push('\n');
        let mut last_path: Vec<String> = Vec::new();
        for a in &self.articles {
            for (i, p) in a.path.iter().enumerate() {
                if last_path.get(i) != Some(p) {
                    s.push('\n');
                    s.push_str(&"　".repeat(i + 1));
                    s.push_str(p);
                    s.push('\n');
                }
            }
            last_path = a.path.clone();
            s.push_str(&a.to_string());
        }
        for p in &self.main_paragraphs {
            s.push_str(&p.to_string());
        }
        for sp in &self.suppl_provisions {
            s.push('\n');
            s.push_str(&sp.label);
            if let Some(n) = &sp.amend_law_num {
                s.push_str(&format!("（{n}）"));
            }
            s.push('\n');
            for a in &sp.articles {
                s.push_str(&a.to_string());
            }
            for p in &sp.paragraphs {
                s.push_str(&p.to_string());
            }
        }
        s
    }
}

impl Article {
    /// 条全体の本文（項・号を含む）。
    pub fn text(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Article {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(c) = &self.caption {
            writeln!(f, "{c}")?;
        }
        for (i, p) in self.paragraphs.iter().enumerate() {
            if i == 0 {
                write!(f, "{}　{}", self.title, p.text)?;
                writeln!(f)?;
                for item in &p.items {
                    write_item(f, item, 1)?;
                }
            } else {
                write!(f, "{p}")?;
            }
        }
        if self.paragraphs.is_empty() {
            writeln!(f, "{}", self.title)?;
        }
        Ok(())
    }
}

impl fmt::Display for Paragraph {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.label.is_empty() {
            writeln!(f, "{}", self.text)?;
        } else {
            writeln!(f, "{}　{}", self.label, self.text)?;
        }
        for item in &self.items {
            write_item(f, item, 1)?;
        }
        Ok(())
    }
}

fn write_item(f: &mut fmt::Formatter<'_>, item: &Item, depth: usize) -> fmt::Result {
    writeln!(f, "{}{}　{}", "　".repeat(depth), item.title, item.text)?;
    for c in &item.children {
        write_item(f, c, depth + 1)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../tests/sample_law.xml");

    #[test]
    fn parses_header() {
        let law = parse_law(SAMPLE).unwrap();
        assert_eq!(law.title, "見本の手続に関する法律");
        assert_eq!(
            law.title_kana.as_deref(),
            Some("みほんのてつづきにかんするほうりつ")
        );
        assert_eq!(law.abbrev.as_deref(), Some("見本法"));
        assert_eq!(law.law_num, "令和七年法律第九十九号");
        assert_eq!(law.era.as_deref(), Some("Reiwa"));
        assert_eq!(law.law_type.as_deref(), Some("Act"));
    }

    #[test]
    fn parses_articles_with_path() {
        let law = parse_law(SAMPLE).unwrap();
        assert_eq!(law.articles.len(), 4);
        let a1 = law.article("1").unwrap();
        assert_eq!(a1.title, "第一条");
        assert_eq!(a1.caption.as_deref(), Some("（目的）"));
        assert_eq!(a1.path, vec!["第一章　総則"]);
        assert_eq!(law.article("第一条").unwrap().num, "1");

        let a2 = law.article("2").unwrap();
        assert_eq!(a2.paragraphs[0].items.len(), 2);
        // Column は全角スペースで区切る
        assert_eq!(
            a2.paragraphs[0].items[0].text,
            "申請者　手続を求める者をいう。"
        );
        // 号の細分
        assert_eq!(a2.paragraphs[0].items[1].children[0].title, "イ");
        assert_eq!(
            a2.paragraphs[0].items[1].children[0].children[0].title,
            "（１）"
        );

        let a2_2 = law.article("2_2").unwrap();
        assert_eq!(a2_2.title, "第二条の二");
        assert_eq!(a2_2.path, vec!["第二章　手続", "第一節　申請"]);
        assert_eq!(a2_2.paragraphs.len(), 2);
        assert_eq!(a2_2.paragraphs[1].label, "２");

        assert!(law.article("3").unwrap().deleted);
    }

    #[test]
    fn ruby_is_stripped() {
        let law = parse_law(SAMPLE).unwrap();
        let t = &law.article("2_2").unwrap().paragraphs[0].text;
        assert!(t.contains("遅滞なく"), "{t}");
        assert!(!t.contains("ちたい"), "{t}");
    }

    #[test]
    fn suppl_provisions() {
        let law = parse_law(SAMPLE).unwrap();
        assert_eq!(law.suppl_provisions.len(), 2);
        assert_eq!(law.suppl_provisions[0].label, "附　則");
        assert!(law.suppl_provisions[0].amend_law_num.is_none());
        assert_eq!(law.suppl_provisions[0].paragraphs.len(), 1);
        assert_eq!(
            law.suppl_provisions[1].amend_law_num.as_deref(),
            Some("令和八年法律第一号")
        );
        assert!(law.suppl_provisions[1].extract);
        assert_eq!(law.suppl_provisions[1].articles[0].title, "第一条");
    }

    #[test]
    fn plain_text() {
        let law = parse_law(SAMPLE).unwrap();
        let text = law.to_plain_text();
        assert!(text.starts_with("見本の手続に関する法律（令和七年法律第九十九号）"));
        assert!(text.contains("第一条　この法律は、"));
        assert!(text.contains("　第一章　総則"));
        assert!(
            text.contains("　　一　申請者　手続を求める者をいう。")
                || text.contains("　一　申請者")
        );
        assert!(text.contains("附　則（令和八年法律第一号）"));
    }

    #[test]
    fn handles_wrapped_response_and_errors() {
        let wrapped = format!(
            "<DataRoot><Result><Code>0</Code></Result><ApplData><LawFullText>{}</LawFullText></ApplData></DataRoot>",
            SAMPLE.trim_start_matches(|c| c != '>').trim_start_matches('>')
        );
        assert_eq!(parse_law(&wrapped).unwrap().title, "見本の手続に関する法律");
        assert!(matches!(parse_law("<a/>"), Err(XmlError::NoLawElement)));
        assert!(matches!(parse_law("<a"), Err(XmlError::Xml(_))));
    }
}
