//! 法令名で検索し、指定した条を表示する。
//!
//! ```sh
//! cargo run --example fetch_article -- 行政手続法 1
//! cargo run --example fetch_article -- 行政手続法 1 2020-04-01   # 時点指定
//! ```

use elaws::{Client, LawsQuery};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let title = args.next().unwrap_or_else(|| "行政手続法".into());
    let article = args.next().unwrap_or_else(|| "1".into());
    let asof = args.next();

    let client = Client::new();
    let mut query = LawsQuery::new().law_title(&title).limit(5);
    if let Some(a) = &asof {
        query = query.asof(a);
    }
    let found = client.search_laws(&query)?;
    let Some(entry) = found
        .laws
        .iter()
        .find(|l| l.title() == Some(title.as_str()))
        .or(found.laws.first())
    else {
        eprintln!("「{title}」は見つかりませんでした");
        return Ok(());
    };
    let id = entry.law_id().ok_or("law_id がありません")?;

    let law = client.law_xml(id, asof.as_deref())?;
    println!("{}（{}）", law.title, law.law_num);
    match law.article(&article) {
        Some(a) => print!("{a}"),
        None => eprintln!("第{article}条が見つかりませんでした"),
    }
    println!("\n出典：e-Gov法令検索（デジタル庁）");
    Ok(())
}
