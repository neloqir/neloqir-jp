# jp-corporate-number

法人番号（13桁）とインボイス制度の登録番号（`T` + 13桁）を、検証・正規化する Rust ライブラリです。依存クレートはなく、`no_std` でも動きます。

## できること

- 法人番号のチェックデジット検証（国税庁の計算式）
- 基礎番号12桁からチェックデジットを計算して法人番号を作る
- 全角数字・各種ハイフン・空白・小文字の `t` を含む入力の正規化
- インボイス登録番号の形式検証と、法人番号への変換
- `serde` feature で文字列としてシリアライズ・デシリアライズ

## 使い方

```toml
[dependencies]
jp-corporate-number = "0.1"
```

```rust
use jp_corporate_number::{CorporateNumber, InvoiceNumber};

let n = CorporateNumber::parse("８７００‐１１０‐００５９０１")?;
assert_eq!(n.as_str(), "8700110005901");

let inv = InvoiceNumber::parse("T8700110005901")?;
assert!(inv.check_digit_matches());
# Ok::<(), jp_corporate_number::Error>(())
```

## インボイス登録番号の注意点

- 法人の登録番号は「`T` + 法人番号」なので、チェックデジットは必ず一致します。
- 個人事業者などの登録番号は国税庁が別に割り当てる13桁です。法人番号と同じ計算式が当てはまるかは公式に明示されていないため、`InvoiceNumber::parse` は形式だけを検証します。チェックデジットまで見たい場合は `parse_strict` を使ってください。
- このクレートは番号の**形式**を確かめるもので、その事業者が実際に登録されているかは分かりません。登録状況を照会する場合は、国税庁が提供する Web-API を使ってください（公表サイトをプログラムで取得することは利用規約で禁止されています）。

## ライセンス

MIT OR Apache-2.0
