# gtfs-jp-validator

GTFS-JP（**公共交通運行情報標準データ仕様 第4.0版**、2026年3月 国土交通省）に沿っているかを検査する、Rust 製のライブラリと CLI です。

一般的な GTFS バリデータでは見ない、国内向けの決まりを中心に検査します。

## 主な検査

| 分類 | 内容 |
|---|---|
| ファイル | 第4.0版の必須ファイル（`feed_info`・`agency`・`stops`・`routes`・`trips`・`stop_times`・`fare_attributes`・`translations`）、`calendar` / `calendar_dates` の少なくとも一方 |
| 読み仮名 | 停留所名（`stops.stop_name`）の `ja-Hrkt` 訳が `translations.txt` にあるか（必須）。読み仮名に漢字が混ざっていないか |
| translations | `record_id` と `field_value` の排他、`stop_times` の `record_sub_id`、`feed_info` での禁止項目、参照先の存在 |
| JP 拡張 | `agency_jp.txt` などが「参考」扱いになったことの案内、独自ファイル・フィールドに `jp` を付けていないか |
| 必須項目・形式 | 第4.0版で必須の列と値（`location_type`・`agency_lang` など）、日付・時刻・URL・言語コード・色・通貨 |
| 参照整合性 | `routes→agency`、`trips→routes/calendar/shapes`、`stop_times→trips/stops`、`fare_rules→zone_id` など |
| 時刻表 | 便ごとの停車が2か所以上か、始発・終着の時刻、時刻の逆行、到着より前の発車 |
| 国内データにありがちな誤り | Shift_JIS で保存されたファイル、緯度経度の取り違え、日本の範囲外の座標、`Asia/Tokyo` 以外のタイムゾーン、zip 内のフォルダ |

## CLI

```sh
cargo install gtfs-jp-validator

gtfs-jp-validate feed.zip
gtfs-jp-validate --json --as-of 20261203 ./feed_dir
```

```
仕様: GTFS-JP 第4.0版（公共交通運行情報標準データ仕様, 2026年3月）
結果: エラー 1 件 / 警告 0 件 / 参考 0 件

[ERROR] missing_stop_name_reading (stops.txt:4 stop_name): 停留所 S2「港前」の読み仮名（ja-Hrkt）が translations.txt にありません
```

終了コードは、エラーなしで `0`、エラーありで `1`、読み込めなかった場合に `2` です。CI での検査に使えます。

## ライブラリ

```rust
use gtfs_jp_validator::{validate_path, Options};

let report = validate_path("feed.zip".as_ref(), &Options::default())?;
for n in &report.notices {
    println!("{n}");
}
# Ok::<(), std::io::Error>(())
```

## 制限事項（0.1）

- Fares V2・Flex・Pathways の詳細な検査は未対応です（ファイルの存在は認識します）。
- `translations.txt` の読み仮名は、停留所名だけを必須として検査しています（事業者名・路線名などの推奨項目は未検査）。
- 全データをメモリに読み込みます。数百万行規模の `stop_times.txt` では、メモリ使用量が大きくなります。
- 実在の事業者が公開しているデータでの検証は、まだ十分に行っていません。誤検知を見つけたら Issue で教えてください。

## 参考

- 国土交通省「公共交通運行情報標準データ仕様（GTFS-JP）第4.0版」（2026年3月19日）

## ライセンス

MIT OR Apache-2.0
