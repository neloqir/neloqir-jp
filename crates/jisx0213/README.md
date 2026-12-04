# jisx0213

JIS X 0213:2004 の文字コード **Shift_JIS-2004**・**EUC-JIS-2004**・**ISO-2022-JP-2004** の符号化・復号を行う Rust ライブラリです（依存なし、`unsafe` なし）。

[encoding_rs](https://crates.io/crates/encoding_rs) が扱うのは JIS X 0208 まで（CP932・EUC-JP・ISO-2022-JP）のため、
第3・第4水準漢字（`𠀋` `俱` `𡈽` など）や、2つの符号位置で1文字になる仮名（`か゚` など）を含むデータを正しく扱えません。
このクレートは、それらを含む JIS X 0213 の全 11,233 字を扱えます。

```rust
use jisx0213::Encoding;

let bytes = Encoding::ShiftJis2004.encode_strict("𠀋か゚").unwrap();
assert_eq!(bytes, [0x87, 0xA0, 0x82, 0xF5]);
assert_eq!(Encoding::ShiftJis2004.decode_strict(&bytes).unwrap(), "𠀋か゚");

// 面区点
assert_eq!(jisx0213::men_ku_ten("𠀋"), Some((1, 14, 2)));

// 置き換えつき（復号できないバイトは U+FFFD、符号化できない文字は ?）
let (text, had_errors) = Encoding::EucJis2004.decode(b"\xA4\xA2\xFF");
```

## CPython と同じ結果になることの確認

対応表は CPython の `shift_jis_2004`・`euc_jis_2004`・`iso2022_jp_2004` から生成し（`scripts/gen_tables.py`）、次の全件で CPython と同じ結果になることを確かめています（`scripts/verify_against_python.py`）。

| 確認 | 件数 | 不一致 |
|---|---|---|
| すべての符号位置（U+0000〜U+10FFFF）× 3 つの文字コードの符号化 | 3,336,192 | 0 |
| すべての 1〜3 バイト列の復号（Shift_JIS-2004・EUC-JIS-2004）と、ISO-2022-JP-2004 の全区点 | 75,536 | 0 |
| ランダムな文（漢字・第2面・`か゚` など・ASCII・改行・半角カナ）の符号化 | 9,000 | 0 |

CPython と同じにしている主な規則:

- Shift_JIS-2004 の 1 バイトの `0x5C`・`0x7E` は `¥`・`‾`。`\` と `~` は全角の位置（`0x815F`・`0x81B0`）で表し、全角の `＼` `～` は表せません
- ISO-2022-JP-2004 では JIS X 0208 にある文字に `ESC $ B`、それ以外の第1面に `ESC $ ( Q`、第2面に `ESC $ ( P` を使います。半角カナは扱いません
- EUC-JIS-2004 の復号では、JIS X 0213 の第2面で使わない区を JIS X 0212 として読みます

CPython と違う点（意図したもの）: ISO-2022-JP-2004 の復号で、CPython が受け付けない `ESC $ ( O`（JIS X 0213:2000 の第1面）・`ESC $ @`（JIS C 6226-1978）・`ESC ( J`（JIS X 0201 ラテン文字）も読みます。

## ライセンス

MIT または Apache-2.0。対応表は CPython（PSF License）の codecs の出力から生成したデータです。
