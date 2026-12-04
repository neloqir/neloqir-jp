# jp-business-day

日本の祝日と営業日を計算する Rust ライブラリです。

## できること

- 祝日法のルールによる祝日計算（2000〜2099年）
  - 振替休日・国民の休日
  - 2019年の即位関連の祝日、2020・2021年の五輪に伴う祝日の移動
  - 2006年以前の旧ルール（海の日 7/20、敬老の日 9/15 など）
- 内閣府の祝日 CSV を読み込んで、公式データで上書き
- 銀行休業日（12/31〜1/3）、会社の年末年始休業、臨時休業日、土曜出勤日
- n営業日後・前、2つの日付の間の営業日数
- 月の第n営業日・最終営業日
- 休日の補正（Following / Preceding / Modified Following など）
- 支払期日（「月末締め翌月末払い」「20日締め翌月10日払い」など）

## 使い方

```toml
[dependencies]
jp-business-day = "0.1"
chrono = "0.4"
```

```rust
use chrono::NaiveDate;
use jp_business_day::{BusinessCalendar, Convention, DueDay};

let cal = BusinessCalendar::japanese_banks();

// 3営業日後
let d = cal.add_business_days(NaiveDate::from_ymd_opt(2026, 4, 28).unwrap(), 3);
assert_eq!(d, NaiveDate::from_ymd_opt(2026, 5, 7).unwrap());

// 4月末締め・翌月末払い（休日なら前営業日）
let due = cal.payment_due(
    NaiveDate::from_ymd_opt(2026, 4, 30).unwrap(),
    1,
    DueDay::EndOfMonth,
    Convention::Preceding,
);
assert_eq!(due, Some(NaiveDate::from_ymd_opt(2026, 5, 29).unwrap()));
```

### 内閣府の CSV で上書きする

```rust,ignore
let text = encoding_rs::SHIFT_JIS.decode(&bytes).0; // syukujitsu.csv
let table = jp_business_day::HolidayTable::from_cabinet_office_csv(&text)?;
let cal = jp_business_day::BusinessCalendar::japan().with_holiday_table(table);
```

CSV に含まれる年の範囲では CSV を正とし、それ以外の年はルール計算を使います。

## 注意点

- 春分の日・秋分の日は近似式で計算しています。正式な日付は前年2月の官報で公示されます。
- 将来、法改正や特例法で祝日が変わった場合は、ルールの更新が必要です。CSV で上書きすれば、ライブラリの更新を待たずに対応できます。

## ライセンス

MIT OR Apache-2.0
