# 全角カナ・ひらがなを全銀用の半角カナに変換する `kana` モジュールを追加

## 背景

README に「JIS8 の対象外である全角カナ・ひらがな・漢字は、この実装ではまだ書き出しできません」とあります。
実際の業務システムでは、受取人名や依頼人名を全角カナやひらがなで持っていることが多く、書き出す前に半角カナへ変換する処理を利用者がそれぞれ書く必要がありました。

## 変更内容

`zengin_fmt::kana` を追加しました。既存の API は変更していません。

- `to_zengin_kana(&str) -> Result<String, KanaError>`
  - ひらがな・全角カタカナ → 半角カタカナ（濁点・半濁点は `ﾞ` `ﾟ` に分解。結合文字の濁点にも対応）
  - 小書き文字（`ァ` `ッ` `ャ` など、半角の `ｧ` `ｯ` `ｬ` も）→ 大きい文字
  - 全角英数字・記号 → 半角、英小文字 → 英大文字
  - 長音記号・各種ダッシュ → `-`、全角スペース → 半角スペース
  - `、` → `,`、`。` `・` → `.`、`「」` → `｢｣`、`￥` → `\`（JIS8 の 0x5C）
  - 変換できない文字（漢字など）は、文字と位置を持つ `KanaError` を返す
- `is_zengin_char` / `is_zengin_text`：全銀で一般に使える文字かの判定
- `to_zengin_kana_truncated`：項目の桁数に合わせて切り詰め

README に使い方の節を追加しました（doctest で検証されます）。

## テスト

- `kana` モジュールの単体テスト（8件）
- 変換結果を `account_transfer` の `payer_name` に入れ、`to_bytes` → `parse_account_transfer` で往復できることのテスト
- `cargo test` / `cargo clippy --all-targets` / `cargo fmt --check` はすべて通過しています

## 確認していただきたい点

`is_zengin_char` で許可している記号（`( ) - . / , \ ｢ ｣` とスペース）は、一般的な全銀協の文字規定に合わせたつもりですが、`jba_protocol_pc.pdf` と照合できていません。過不足があれば修正します。金融機関によってはさらに制限がある点は、ドキュメントに書いています。

---

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01RtFbznxrSc3stMHfZdEsEF
