//! 「国民の祝日に関する法律」（祝日法）に基づく祝日の計算。

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use std::fmt;

/// ルール計算に対応している年の範囲。
///
/// 春分日・秋分日の近似式が有効な範囲と、2000年以降の祝日法の改正履歴を
/// 実装している範囲の重なりです。範囲外の年は内閣府の CSV などを
/// [`HolidayTable`](crate::HolidayTable) で読み込んで使ってください。
pub const SUPPORTED_YEARS: std::ops::RangeInclusive<i32> = 2000..=2099;

/// 休日の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HolidayKind {
    /// 祝日法第2条の「国民の祝日」（特例法による祝日を含む）。
    National,
    /// 振替休日（祝日法第3条第2項）。
    Substitute,
    /// 国民の休日（祝日法第3条第3項、祝日に挟まれた日）。
    Citizens,
}

/// 1日分の休日。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Holiday {
    /// 日付。
    pub date: NaiveDate,
    /// 名称（例: `"元日"`、`"振替休日"`）。
    pub name: &'static str,
    /// 種類。
    pub kind: HolidayKind,
}

impl fmt::Display for Holiday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.date, self.name)
    }
}

/// 対応範囲外の年を指定したときのエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedYear(pub i32);

impl fmt::Display for UnsupportedYear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "year {} is outside the supported range {}..={}",
            self.0,
            SUPPORTED_YEARS.start(),
            SUPPORTED_YEARS.end()
        )
    }
}

impl std::error::Error for UnsupportedYear {}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// `month` の第 `n` 月曜日。
fn nth_monday(y: i32, month: u32, n: u8) -> NaiveDate {
    NaiveDate::from_weekday_of_month_opt(y, month, Weekday::Mon, n).expect("valid nth monday")
}

/// 春分日（1980〜2099年の近似式）。
///
/// 正式な日付は前年2月の官報で公示されます。
pub fn vernal_equinox_day(y: i32) -> u32 {
    equinox(y, 20_843_100)
}

/// 秋分日（1980〜2099年の近似式）。
pub fn autumnal_equinox_day(y: i32) -> u32 {
    equinox(y, 23_248_800)
}

/// floor(base + 0.242194 × (y − 1980) − floor((y − 1980) / 4))
/// を、浮動小数点の誤差を避けるため 10^6 倍の整数で計算する。
fn equinox(y: i32, base_micro: i64) -> u32 {
    let t = i64::from(y - 1980);
    let v = base_micro + 242_194 * t - 1_000_000 * t.div_euclid(4);
    v.div_euclid(1_000_000) as u32
}

/// その年の「国民の祝日」（振替休日・国民の休日を除く）。
fn national_holidays(y: i32) -> Vec<(NaiveDate, &'static str)> {
    let mut v: Vec<(NaiveDate, &'static str)> = Vec::with_capacity(20);

    v.push((ymd(y, 1, 1), "元日"));
    v.push((nth_monday(y, 1, 2), "成人の日"));
    v.push((ymd(y, 2, 11), "建国記念の日"));

    match y {
        ..=2018 => v.push((ymd(y, 12, 23), "天皇誕生日")),
        2019 => {} // 退位・即位の年は天皇誕生日なし
        _ => v.push((ymd(y, 2, 23), "天皇誕生日")),
    }

    v.push((ymd(y, 3, vernal_equinox_day(y)), "春分の日"));

    if y >= 2007 {
        v.push((ymd(y, 4, 29), "昭和の日"));
    } else {
        v.push((ymd(y, 4, 29), "みどりの日"));
    }
    v.push((ymd(y, 5, 3), "憲法記念日"));
    if y >= 2007 {
        v.push((ymd(y, 5, 4), "みどりの日"));
    }
    v.push((ymd(y, 5, 5), "こどもの日"));

    // 海の日
    match y {
        2020 => v.push((ymd(y, 7, 23), "海の日")),
        2021 => v.push((ymd(y, 7, 22), "海の日")),
        ..=2002 => v.push((ymd(y, 7, 20), "海の日")),
        _ => v.push((nth_monday(y, 7, 3), "海の日")),
    }

    // 山の日（2016年〜）
    match y {
        2020 => v.push((ymd(y, 8, 10), "山の日")),
        2021 => v.push((ymd(y, 8, 8), "山の日")),
        2016.. => v.push((ymd(y, 8, 11), "山の日")),
        _ => {}
    }

    // 敬老の日
    if y <= 2002 {
        v.push((ymd(y, 9, 15), "敬老の日"));
    } else {
        v.push((nth_monday(y, 9, 3), "敬老の日"));
    }

    v.push((ymd(y, 9, autumnal_equinox_day(y)), "秋分の日"));

    // 体育の日 / スポーツの日
    match y {
        2020 => v.push((ymd(y, 7, 24), "スポーツの日")),
        2021 => v.push((ymd(y, 7, 23), "スポーツの日")),
        ..=2019 => v.push((nth_monday(y, 10, 2), "体育の日")),
        _ => v.push((nth_monday(y, 10, 2), "スポーツの日")),
    }

    v.push((ymd(y, 11, 3), "文化の日"));
    v.push((ymd(y, 11, 23), "勤労感謝の日"));

    // 特例法による祝日
    if y == 2019 {
        v.push((ymd(2019, 5, 1), "天皇の即位の日"));
        v.push((ymd(2019, 10, 22), "即位礼正殿の儀の行われる日"));
    }

    v.sort_by_key(|(d, _)| *d);
    v
}

/// その年の休日（国民の祝日・振替休日・国民の休日）を日付順に返します。
///
/// ```
/// use chrono::NaiveDate;
/// let hs = jp_business_day::holidays_in_year(2026).unwrap();
/// assert!(hs.iter().any(|h| h.date == NaiveDate::from_ymd_opt(2026, 9, 22).unwrap()
///     && h.name == "国民の休日"));
/// ```
pub fn holidays_in_year(y: i32) -> Result<Vec<Holiday>, UnsupportedYear> {
    if !SUPPORTED_YEARS.contains(&y) {
        return Err(UnsupportedYear(y));
    }
    let national = national_holidays(y);
    let is_national = |d: NaiveDate| national.iter().any(|(n, _)| *n == d);

    let mut out: Vec<Holiday> = national
        .iter()
        .map(|&(date, name)| Holiday {
            date,
            name,
            kind: HolidayKind::National,
        })
        .collect();

    // 振替休日
    for &(date, _) in &national {
        if date.weekday() != Weekday::Sun {
            continue;
        }
        let mut d = date + Duration::days(1);
        if y >= 2007 {
            // 「その後においてその日に最も近い国民の祝日でない日」
            while is_national(d) {
                d += Duration::days(1);
            }
        } else if is_national(d) {
            // 2006年までは翌日のみ
            continue;
        }
        if d.year() == y && !out.iter().any(|h| h.date == d) {
            out.push(Holiday {
                date: d,
                name: "振替休日",
                kind: HolidayKind::Substitute,
            });
        }
    }

    // 国民の休日（前日と翌日が国民の祝日である、祝日でない日）
    for &(date, _) in &national {
        let mid = date + Duration::days(1);
        let next = date + Duration::days(2);
        if mid.year() != y || is_national(mid) || !is_national(next) {
            continue;
        }
        if out.iter().any(|h| h.date == mid) {
            continue;
        }
        // 2006年までは日曜日を除く
        if y < 2007 && mid.weekday() == Weekday::Sun {
            continue;
        }
        out.push(Holiday {
            date: mid,
            name: "国民の休日",
            kind: HolidayKind::Citizens,
        });
    }

    out.sort_by_key(|h| h.date);
    Ok(out)
}

/// 指定日が休日ならその情報を返します（対応範囲外の年は常に `None`）。
pub fn holiday(date: NaiveDate) -> Option<Holiday> {
    holidays_in_year(date.year())
        .ok()?
        .into_iter()
        .find(|h| h.date == date)
}

/// 指定日が休日（国民の祝日・振替休日・国民の休日）かどうか。
pub fn is_holiday(date: NaiveDate) -> bool {
    holiday(date).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(y: i32) -> Vec<(u32, u32, &'static str)> {
        holidays_in_year(y)
            .unwrap()
            .into_iter()
            .map(|h| (h.date.month(), h.date.day(), h.name))
            .collect()
    }

    #[test]
    fn year_2024() {
        assert_eq!(
            days(2024),
            vec![
                (1, 1, "元日"),
                (1, 8, "成人の日"),
                (2, 11, "建国記念の日"),
                (2, 12, "振替休日"),
                (2, 23, "天皇誕生日"),
                (3, 20, "春分の日"),
                (4, 29, "昭和の日"),
                (5, 3, "憲法記念日"),
                (5, 4, "みどりの日"),
                (5, 5, "こどもの日"),
                (5, 6, "振替休日"),
                (7, 15, "海の日"),
                (8, 11, "山の日"),
                (8, 12, "振替休日"),
                (9, 16, "敬老の日"),
                (9, 22, "秋分の日"),
                (9, 23, "振替休日"),
                (10, 14, "スポーツの日"),
                (11, 3, "文化の日"),
                (11, 4, "振替休日"),
                (11, 23, "勤労感謝の日"),
            ]
        );
    }

    #[test]
    fn year_2025() {
        assert_eq!(
            days(2025),
            vec![
                (1, 1, "元日"),
                (1, 13, "成人の日"),
                (2, 11, "建国記念の日"),
                (2, 23, "天皇誕生日"),
                (2, 24, "振替休日"),
                (3, 20, "春分の日"),
                (4, 29, "昭和の日"),
                (5, 3, "憲法記念日"),
                (5, 4, "みどりの日"),
                (5, 5, "こどもの日"),
                (5, 6, "振替休日"),
                (7, 21, "海の日"),
                (8, 11, "山の日"),
                (9, 15, "敬老の日"),
                (9, 23, "秋分の日"),
                (10, 13, "スポーツの日"),
                (11, 3, "文化の日"),
                (11, 23, "勤労感謝の日"),
                (11, 24, "振替休日"),
            ]
        );
    }

    #[test]
    fn year_2026_has_citizens_holiday() {
        assert_eq!(
            days(2026),
            vec![
                (1, 1, "元日"),
                (1, 12, "成人の日"),
                (2, 11, "建国記念の日"),
                (2, 23, "天皇誕生日"),
                (3, 20, "春分の日"),
                (4, 29, "昭和の日"),
                (5, 3, "憲法記念日"),
                (5, 4, "みどりの日"),
                (5, 5, "こどもの日"),
                (5, 6, "振替休日"),
                (7, 20, "海の日"),
                (8, 11, "山の日"),
                (9, 21, "敬老の日"),
                (9, 22, "国民の休日"),
                (9, 23, "秋分の日"),
                (10, 12, "スポーツの日"),
                (11, 3, "文化の日"),
                (11, 23, "勤労感謝の日"),
            ]
        );
    }

    #[test]
    fn year_2019_enthronement() {
        let d = days(2019);
        for expected in [
            (4, 29, "昭和の日"),
            (4, 30, "国民の休日"),
            (5, 1, "天皇の即位の日"),
            (5, 2, "国民の休日"),
            (5, 6, "振替休日"),
            (10, 22, "即位礼正殿の儀の行われる日"),
        ] {
            assert!(d.contains(&expected), "missing {expected:?}");
        }
        assert!(!d.iter().any(|(_, _, n)| *n == "天皇誕生日"));
    }

    #[test]
    fn olympic_years() {
        let d2020 = days(2020);
        assert!(d2020.contains(&(7, 23, "海の日")));
        assert!(d2020.contains(&(7, 24, "スポーツの日")));
        assert!(d2020.contains(&(8, 10, "山の日")));
        assert!(d2020.contains(&(2, 24, "振替休日")));
        let d2021 = days(2021);
        assert!(d2021.contains(&(7, 22, "海の日")));
        assert!(d2021.contains(&(7, 23, "スポーツの日")));
        assert!(d2021.contains(&(8, 8, "山の日")));
        assert!(d2021.contains(&(8, 9, "振替休日")));
        assert!(!d2021.iter().any(|(m, _, _)| *m == 10));
    }

    #[test]
    fn old_rules() {
        let d2002 = days(2002);
        assert!(d2002.contains(&(7, 20, "海の日")));
        assert!(d2002.contains(&(9, 15, "敬老の日")));
        assert!(d2002.contains(&(4, 29, "みどりの日")));
        // 2002-05-04 は土曜で「国民の休日」
        assert!(d2002.contains(&(5, 4, "国民の休日")));
        // 2003-05-04 は日曜なので国民の休日にならない（旧法）
        assert!(!days(2003).iter().any(|&(m, d, _)| (m, d) == (5, 4)));
        assert_eq!(
            days(2003).iter().filter(|(_, _, n)| *n == "海の日").count(),
            1
        );
        assert!(days(2003).contains(&(7, 21, "海の日")));
    }

    #[test]
    fn substitute_skips_consecutive_holidays_after_2007() {
        // 2009-05-03（日）→ 5/4, 5/5 は祝日なので 5/6 が振替休日
        assert!(days(2009).contains(&(5, 6, "振替休日")));
        // 2027 春分の日 3/21（日）→ 3/22 振替休日
        assert!(days(2027).contains(&(3, 21, "春分の日")));
        assert!(days(2027).contains(&(3, 22, "振替休日")));
    }

    #[test]
    fn equinox_known_values() {
        for (y, spring, autumn) in [
            (2000, 20, 23),
            (2012, 20, 22),
            (2024, 20, 22),
            (2025, 20, 23),
            (2026, 20, 23),
            (2027, 21, 23),
        ] {
            assert_eq!(vernal_equinox_day(y), spring, "spring {y}");
            assert_eq!(autumnal_equinox_day(y), autumn, "autumn {y}");
        }
    }

    #[test]
    fn unsupported_year() {
        assert_eq!(holidays_in_year(1999), Err(UnsupportedYear(1999)));
        assert_eq!(holidays_in_year(2100), Err(UnsupportedYear(2100)));
        assert!(holiday(ymd(1999, 1, 1)).is_none());
    }

    #[test]
    fn every_supported_year_is_sane() {
        for y in SUPPORTED_YEARS {
            let hs = holidays_in_year(y).unwrap();
            assert!((15..=24).contains(&hs.len()), "{y}: {}", hs.len());
            let mut dates: Vec<_> = hs.iter().map(|h| h.date).collect();
            dates.dedup();
            assert_eq!(dates.len(), hs.len(), "duplicate in {y}");
        }
    }
}
