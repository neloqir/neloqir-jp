//! # jp-business-day
//!
//! 日本の祝日と営業日を計算するライブラリです。
//!
//! - 祝日は「国民の祝日に関する法律」のルールから計算します（2000〜2099年）。
//!   振替休日・国民の休日、2019年の即位関連、2020・2021年の五輪特例に対応しています。
//! - 内閣府の祝日 CSV を読み込んで、公式データで上書きすることもできます。
//! - 銀行休業日（12/31〜1/3）、土曜出勤日、会社独自の休業日を設定できます。
//! - n営業日後、営業日数、月の第n営業日・最終営業日、支払期日を計算できます。
//!
//! ```
//! use chrono::NaiveDate;
//! use jp_business_day::{holiday, BusinessCalendar};
//!
//! let d = NaiveDate::from_ymd_opt(2026, 9, 22).unwrap();
//! assert_eq!(holiday(d).unwrap().name, "国民の休日");
//!
//! let cal = BusinessCalendar::japanese_banks();
//! let next = cal.next_business_day(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap());
//! assert_eq!(next, NaiveDate::from_ymd_opt(2027, 1, 4).unwrap());
//! ```
//!
//! ## 春分の日・秋分の日について
//!
//! 春分日・秋分日は天文計算の近似式で求めています。正式な日付は前年2月の官報で
//! 公示されるため、確定済みの年を厳密に扱いたい場合は内閣府の CSV を
//! [`HolidayTable`] で読み込み、[`BusinessCalendar::with_holiday_table`] で
//! 使ってください。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod calendar;
mod holiday;
mod table;

pub use calendar::{last_day_of_month, BusinessCalendar, Convention, DueDay};
pub use holiday::{
    autumnal_equinox_day, holiday, holidays_in_year, is_holiday, vernal_equinox_day, Holiday,
    HolidayKind, UnsupportedYear, SUPPORTED_YEARS,
};
pub use table::{CsvError, HolidayTable};
