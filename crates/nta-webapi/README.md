# nta-webapi

国税庁の2つの Web-API の Rust クライアントです。

| モジュール | API | 機能 |
|---|---|---|
| `houjin` | 法人番号システム Web-API（Ver.4.0） | 法人番号指定（`num`）・取得期間指定（`diff`）・法人名指定（`name`） |
| `invoice` | 適格請求書発行事業者公表システム Web-API（Ver.1.0） | 登録番号指定（`num`）・日付指定（`valid`）・取得期間指定（`diff`） |

- 送る前に、番号の形式とチェックデジット（法人番号）、件数（10件まで）、期間（50日以内・開始日の下限）、所在地コードの形式を確かめます
- 分割された結果（法人番号は 2,000 件、インボイスは 500 件ごと）をまとめて取る `diff_all` / `by_name_all`
- エラー時の `コード,メッセージ` を `Error::Api { status, code, message }` にします
- `client` 機能を外すと、HTTP なしで応答の解析と URL の組み立てだけ使えます

## 準備

アプリケーション ID（13桁）が必要です。[適格請求書発行事業者公表サイトのアプリケーション ID 発行届出](https://www.invoice-kohyo.nta.go.jp/web-api/index.html)から届け出ます。
法人番号システムの ID はインボイスの API でもそのまま使えます。

## 使い方

```rust
use nta_webapi::{houjin, invoice};

let app_id = std::env::var("NTA_APP_ID")?;

// 法人番号から
let h = houjin::Client::new(&app_id);
let r = h.by_numbers(&["7000012050002"], false)?;
println!("{} {}", r.corporations[0].name, r.corporations[0].address());

// 法人名から（部分一致、閉鎖等を除く、分割された結果もすべて）
let mut q = houjin::NameQuery::new("ネロキア");
q.mode = houjin::Mode::Partial;
q.close = false;
for c in h.by_name_all(&q)? {
    println!("{} {}", c.corporate_number, c.name);
}

// 取引日時点でインボイスの登録が有効か
let inv = invoice::Client::new(&app_id);
let r = inv.valid_on(&["T7000012050002"], "2024-04-01")?;
println!("{}", r.announcement.first().is_some_and(|a| a.is_registered()));
```

## 確かめていること

リクエストの URL と応答の項目は、国税庁の解説書（法人番号システム Web-API 第二編・第六編、適格請求書発行事業者公表システム Web-API 第二編とリソース定義書）に合わせています。
テストはローカルの簡易サーバーと、リソース定義書の項目で作った応答の見本で行っています。

> **実際の API にはまだつないで確かめていません**（アプリケーション ID が必要なため）。
> ID をお持ちの方は `NTA_APP_ID` を設定して `examples/` を動かし、結果を Issue で教えてください。

## ライセンス

MIT または Apache-2.0。

## 注意

このライブラリを使ったサービスの内容は、国税庁によって保証されたものではありません。
