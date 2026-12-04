# elaws

デジタル庁の **e-Gov 法令API Version2** のクライアントと、**法令標準XML** のパーサーです（Rust）。

## できること

- 法令一覧の検索（`/laws`）、条文のキーワード検索（`/keyword`）、改正履歴（`/law_revisions`）
- 法令本文の取得（`/law_data`・`/law_file`）。`asof` で**過去の時点の条文**も取得できます
- 法令XMLを「編・章・節 → 条 → 項 → 号 → 号の細分」に構造化
  - 条番号（`"1"`・`"2_2"`）や条名（`"第一条"`）で引く
  - ルビ（`<Rt>`）を除いた本文、表形式の号（`<Column>`）の連結
  - 附則（改正法令の法令番号つき）
  - e-Gov の表示に近いプレーンテキストへの変換
- API 側の項目追加や型の揺れで壊れにくい、寛容なレスポンス型

## 使い方

```toml
[dependencies]
elaws = "0.1"
# XML パーサーだけ使う場合
# elaws = { version = "0.1", default-features = false }
```

```rust,no_run
use elaws::{Client, KeywordQuery, LawsQuery};

let client = Client::new();

// 法令名で検索
let found = client.search_laws(&LawsQuery::new().law_title("行政手続法"))?;
let id = found.laws[0].law_id().unwrap();

// 2020年4月1日時点の条文を取得して第1条を表示
let law = client.law_xml(id, Some("2020-04-01"))?;
print!("{}", law.article("1").unwrap());

// キーワード検索
let hits = client.keyword(&KeywordQuery::new("人工知能").limit(10))?;
for item in &hits.items {
    for s in &item.sentences {
        println!("{}", s.plain_text());
    }
}
# Ok::<(), elaws::Error>(())
```

`cargo run --example fetch_article -- 行政手続法 1` で、法令名と条番号を指定して条文を表示できます。

## 注意点

- 0.1 は同期（ブロッキング）クライアントのみです。
- API の JSON 形式の本文（`/law_data`）は API 側で暫定とされているため、`serde_json::Value` のまま返します。構造化して使う場合は `law_xml` を使ってください。
- 開発環境から API に接続できなかったため、HTTP 部分はローカルのモックサーバーでテストしています。公開前に実際の API で動作を確認してください。

## 出典の表示

e-Gov 法令検索のデータは政府標準利用規約に基づいて提供されています。取得したデータを公開する場合は「出典：e-Gov法令検索（デジタル庁）」のように出典を表示してください。

## ライセンス

MIT OR Apache-2.0
