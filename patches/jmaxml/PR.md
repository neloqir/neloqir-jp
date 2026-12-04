# jmaxml-rs: README に使い方を追加し、概要を表示する example を追加

## 背景

`jmaxml-rs/README.md` は1行の説明だけで、crates.io や docs.rs から来た人が Rust でどう使えばよいか分かりにくい状態でした。

## 変更内容

- `jmaxml-rs/README.md`
  - インストール方法
  - `Report::from_str` での読み込みと、`Body` の名前空間から気象・地震・火山を判別すること
  - 気象警報を区域ごとにたどるコード例、JSON へのシリアライズ
  - example の実行方法と出力例
- `jmaxml-rs/examples/summary.rs`
  - 電文の情報名称・編集官署・標題・発表時刻・見出しを表示
  - 気象の電文では、区域ごとの警報・注意報の種類と状態を表示
  - R06 の新しい警報電文（`15_16_03_241226_VPWW55.xml` など）で動作を確認しました

ライブラリのコードは変更していません。

## 実行例

```
$ cargo run --example summary -- ../assets/sample_xmls/15_16_03_241226_VPWW55.xml
情報名称: 気象警報・注意報（Ｒ０６）（大雨）
編集官署: 稚内地方気象台
標題:     宗谷地方大雨警報・注意報
発表時刻: 2020-06-22 14:00:00 UTC
情報形態: 発表
見出し:   宗谷地方にレベル４大雨危険警報を発表しています。…

[気象警報・注意報（市町村等）]
  稚内市: レベル４大雨危険警報(発表)
  猿払村: レベル３大雨警報(継続)
  ...
```

`cargo build --examples` / `cargo clippy --examples` / `cargo fmt --check` は通過しています。

---

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01RtFbznxrSc3stMHfZdEsEF
