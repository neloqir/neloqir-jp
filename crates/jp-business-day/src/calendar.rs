//! 営業日カレンダーと営業日の計算。

use crate::holiday;
use crate::table::HolidayTable;
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use std::collections::BTreeSet;

/// 休業日に当たった日付をどちらへずらすか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Convention {
    /// ずらさない。
    Unadjusted,
    /// 翌営業日へ。
    Following,
    /// 前営業日へ。
    Preceding,
    /// 翌営業日へ。ただし月をまたぐ場合は前営業日へ。
    ModifiedFollowing,
    /// 前営業日へ。ただし月をまたぐ場合は翌営業日へ。
    ModifiedPreceding,
}

/// 支払期日の「日」の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DueDay {
    /// 月末。
    EndOfMonth,
    /// 指定日（その月に存在しない日は月末に丸める）。
    Day(u32),
}

/// 営業日カレンダー。
///
/// ```
/// use chrono::NaiveDate;
/// use jp_business_day::BusinessCalendar;
///
/// let cal = BusinessCalendar::japan();
/// let d = NaiveDate::from_ymd_opt(2026, 4, 28).unwrap();
/// // 4/30, 5/1 と数え、5/2〜5/6 の連休を飛ばして3営業日後は 5/7
/// assert_eq!(cal.add_business_days(d, 3), NaiveDate::from_ymd_opt(2026, 5, 7).unwrap());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessCalendar {
    weekend: [bool; 7],
    national_holidays: bool,
    table: Option<HolidayTable>,
    recurring_closures: BTreeSet<(u32, u32)>,
    extra_holidays: BTreeSet<NaiveDate>,
    extra_business_days: BTreeSet<NaiveDate>,
}

impl Default for BusinessCalendar {
    fn default() -> Self {
        Self::japan()
    }
}

impl BusinessCalendar {
    /// 土日と国民の祝日・振替休日・国民の休日を休みとするカレンダー。
    pub fn japan() -> Self {
        let mut weekend = [false; 7];
        weekend[Weekday::Sat.num_days_from_monday() as usize] = true;
        weekend[Weekday::Sun.num_days_from_monday() as usize] = true;
        Self {
            weekend,
            national_holidays: true,
            table: None,
            recurring_closures: BTreeSet::new(),
            extra_holidays: BTreeSet::new(),
            extra_business_days: BTreeSet::new(),
        }
    }

    /// 銀行の休日（土日・祝日法の休日・12月31日〜1月3日）のカレンダー。
    ///
    /// 銀行法施行令第5条の休日に合わせたもので、振込の着金日などの計算向けです。
    pub fn japanese_banks() -> Self {
        Self::japan()
            .with_recurring_closure(12, 31)
            .with_recurring_closure(1, 1)
            .with_recurring_closure(1, 2)
            .with_recurring_closure(1, 3)
    }

    /// 曜日だけで休みを決めるカレンダー（祝日なし）。
    pub fn weekends_only() -> Self {
        Self {
            national_holidays: false,
            ..Self::japan()
        }
    }

    /// 休みとする曜日を設定します。
    ///
    /// # Panics
    /// 7曜日すべてを休みにすると営業日が存在しなくなるためパニックします。
    pub fn with_weekend(mut self, days: &[Weekday]) -> Self {
        let mut weekend = [false; 7];
        for d in days {
            weekend[d.num_days_from_monday() as usize] = true;
        }
        assert!(
            weekend.iter().any(|w| !w),
            "at least one weekday must be a business day"
        );
        self.weekend = weekend;
        self
    }

    /// 国民の祝日を休みとするか。
    pub fn with_national_holidays(mut self, enabled: bool) -> Self {
        self.national_holidays = enabled;
        self
    }

    /// 公式の休日表（内閣府 CSV など）を使います。
    ///
    /// 表に含まれる年の範囲内では表を正とし、範囲外の年はルール計算を使います。
    pub fn with_holiday_table(mut self, table: HolidayTable) -> Self {
        self.table = Some(table);
        self
    }

    /// 毎年の休業日（例: 年末年始、創立記念日）を追加します。
    ///
    /// # Panics
    /// 月日として存在しない組み合わせ（2月30日など）を指定するとパニックします。
    pub fn with_recurring_closure(mut self, month: u32, day: u32) -> Self {
        assert!(
            NaiveDate::from_ymd_opt(2000, month, day).is_some(),
            "invalid month/day {month}/{day}"
        );
        self.recurring_closures.insert((month, day));
        self
    }

    /// 年末年始などの連続した休業期間を毎年の休業日として追加します。
    ///
    /// `from` から `to` まで（両端を含む）。年をまたぐ指定（12/29〜1/3 など）も可。
    pub fn with_recurring_closure_range(mut self, from: (u32, u32), to: (u32, u32)) -> Self {
        // 閏年を基準に月日を列挙する
        let start = NaiveDate::from_ymd_opt(2000, from.0, from.1).expect("valid from");
        let mut end = NaiveDate::from_ymd_opt(2000, to.0, to.1).expect("valid to");
        if end < start {
            end = NaiveDate::from_ymd_opt(2001, to.0, to.1)
                .or_else(|| NaiveDate::from_ymd_opt(2001, to.0, to.1 - 1))
                .expect("valid to");
        }
        let mut d = start;
        while d <= end {
            self.recurring_closures.insert((d.month(), d.day()));
            d += Duration::days(1);
        }
        self
    }

    /// 臨時の休業日を追加します。
    pub fn with_holiday(mut self, date: NaiveDate) -> Self {
        self.extra_holidays.insert(date);
        self.extra_business_days.remove(&date);
        self
    }

    /// 休業日に当たる日を営業日にします（土曜出勤日など）。他の設定より優先されます。
    pub fn with_business_day(mut self, date: NaiveDate) -> Self {
        self.extra_business_days.insert(date);
        self.extra_holidays.remove(&date);
        self
    }

    fn is_national_holiday(&self, date: NaiveDate) -> bool {
        if !self.national_holidays {
            return false;
        }
        if let Some(table) = &self.table {
            if let Some((first, last)) = table.year_range() {
                if (first..=last).contains(&date.year()) {
                    return table.contains(date);
                }
            }
        }
        holiday::is_holiday(date)
    }

    /// 営業日かどうか。
    pub fn is_business_day(&self, date: NaiveDate) -> bool {
        if self.extra_business_days.contains(&date) {
            return true;
        }
        if self.weekend[date.weekday().num_days_from_monday() as usize] {
            return false;
        }
        if self.extra_holidays.contains(&date)
            || self
                .recurring_closures
                .contains(&(date.month(), date.day()))
        {
            return false;
        }
        !self.is_national_holiday(date)
    }

    /// 休業日かどうか（`!is_business_day`）。
    pub fn is_closed(&self, date: NaiveDate) -> bool {
        !self.is_business_day(date)
    }

    /// `date` より後の最初の営業日。
    pub fn next_business_day(&self, date: NaiveDate) -> NaiveDate {
        let mut d = date + Duration::days(1);
        while !self.is_business_day(d) {
            d += Duration::days(1);
        }
        d
    }

    /// `date` より前の最後の営業日。
    pub fn previous_business_day(&self, date: NaiveDate) -> NaiveDate {
        let mut d = date - Duration::days(1);
        while !self.is_business_day(d) {
            d -= Duration::days(1);
        }
        d
    }

    /// 休業日なら `convention` に従って営業日へずらします。
    pub fn adjust(&self, date: NaiveDate, convention: Convention) -> NaiveDate {
        if self.is_business_day(date) {
            return date;
        }
        match convention {
            Convention::Unadjusted => date,
            Convention::Following => self.next_business_day(date),
            Convention::Preceding => self.previous_business_day(date),
            Convention::ModifiedFollowing => {
                let d = self.next_business_day(date);
                if d.month() == date.month() {
                    d
                } else {
                    self.previous_business_day(date)
                }
            }
            Convention::ModifiedPreceding => {
                let d = self.previous_business_day(date);
                if d.month() == date.month() {
                    d
                } else {
                    self.next_business_day(date)
                }
            }
        }
    }

    /// `n` 営業日後（負なら前）の日付。
    ///
    /// `date` 自身は数えません。`n == 0` のときは `date` をそのまま返します。
    pub fn add_business_days(&self, date: NaiveDate, n: i64) -> NaiveDate {
        let mut d = date;
        if n >= 0 {
            for _ in 0..n {
                d = self.next_business_day(d);
            }
        } else {
            for _ in 0..n.unsigned_abs() {
                d = self.previous_business_day(d);
            }
        }
        d
    }

    /// `start` 以上 `end` 未満にある営業日の数。
    ///
    /// `end < start` のときは `end` 以上 `start` 未満の数を負で返します。
    /// 「`start` の n 営業日後が `end`」のとき、`start` と `end` が営業日なら n と一致します。
    pub fn business_days_between(&self, start: NaiveDate, end: NaiveDate) -> i64 {
        if end < start {
            return -self.business_days_between(end, start);
        }
        // start の翌日〜end を数える（= start 以上 end 未満と同数になるよう start を含まない）
        let mut count = 0i64;
        let mut d = start + Duration::days(1);
        while d <= end {
            if self.is_business_day(d) {
                count += 1;
            }
            d += Duration::days(1);
        }
        count
    }

    /// `from` から `to` まで（両端を含む）の営業日を順に返します。
    pub fn business_days(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> impl Iterator<Item = NaiveDate> + '_ {
        from.iter_days()
            .take_while(move |d| *d <= to)
            .filter(move |d| self.is_business_day(*d))
    }

    /// その月の第 `n` 営業日（1始まり）。存在しなければ `None`。
    pub fn nth_business_day_of_month(&self, year: i32, month: u32, n: u32) -> Option<NaiveDate> {
        if n == 0 {
            return None;
        }
        let first = NaiveDate::from_ymd_opt(year, month, 1)?;
        let last = last_day_of_month(year, month)?;
        self.business_days(first, last).nth((n - 1) as usize)
    }

    /// その月の最初の営業日。
    pub fn first_business_day_of_month(&self, year: i32, month: u32) -> Option<NaiveDate> {
        self.nth_business_day_of_month(year, month, 1)
    }

    /// その月の最終営業日。
    pub fn last_business_day_of_month(&self, year: i32, month: u32) -> Option<NaiveDate> {
        let first = NaiveDate::from_ymd_opt(year, month, 1)?;
        let mut d = last_day_of_month(year, month)?;
        while d >= first {
            if self.is_business_day(d) {
                return Some(d);
            }
            d -= Duration::days(1);
        }
        None
    }

    /// 支払期日を計算します（「月末締め翌月末払い」など）。
    ///
    /// `closing_date` の月から `months_after` か月後の `due_day` を求め、
    /// 休業日なら `convention` でずらします。
    ///
    /// ```
    /// use chrono::NaiveDate;
    /// use jp_business_day::{BusinessCalendar, Convention, DueDay};
    ///
    /// let cal = BusinessCalendar::japanese_banks();
    /// // 2026年4月末締め・翌月末払い → 5/31(日) は休みなので前営業日の 5/29(金)
    /// let due = cal.payment_due(
    ///     NaiveDate::from_ymd_opt(2026, 4, 30).unwrap(), 1, DueDay::EndOfMonth, Convention::Preceding);
    /// assert_eq!(due, Some(NaiveDate::from_ymd_opt(2026, 5, 29).unwrap()));
    /// ```
    pub fn payment_due(
        &self,
        closing_date: NaiveDate,
        months_after: u32,
        due_day: DueDay,
        convention: Convention,
    ) -> Option<NaiveDate> {
        let total = closing_date.year() * 12 + closing_date.month0() as i32 + months_after as i32;
        let (year, month) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
        let last = last_day_of_month(year, month)?;
        let date = match due_day {
            DueDay::EndOfMonth => last,
            DueDay::Day(day) => NaiveDate::from_ymd_opt(year, month, day.clamp(1, last.day()))?,
        };
        Some(self.adjust(date, convention))
    }
}

/// その月の末日。
pub fn last_day_of_month(year: i32, month: u32) -> Option<NaiveDate> {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    Some(NaiveDate::from_ymd_opt(ny, nm, 1)? - Duration::days(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn golden_week_2026() {
        let cal = BusinessCalendar::japan();
        assert!(cal.is_business_day(d(2026, 4, 28)));
        assert!(!cal.is_business_day(d(2026, 4, 29)));
        assert!(cal.is_business_day(d(2026, 4, 30)));
        assert!(cal.is_business_day(d(2026, 5, 1)));
        for day in 2..=6 {
            assert!(!cal.is_business_day(d(2026, 5, day)), "5/{day}");
        }
        assert_eq!(cal.next_business_day(d(2026, 5, 1)), d(2026, 5, 7));
        assert_eq!(cal.add_business_days(d(2026, 4, 28), 3), d(2026, 5, 7));
        assert_eq!(cal.add_business_days(d(2026, 5, 7), -3), d(2026, 4, 28));
        assert_eq!(cal.add_business_days(d(2026, 5, 3), 0), d(2026, 5, 3));
    }

    #[test]
    fn silver_week_2026() {
        let cal = BusinessCalendar::japan();
        // 9/19(土)〜9/23(水) の5連休
        assert_eq!(cal.next_business_day(d(2026, 9, 18)), d(2026, 9, 24));
    }

    #[test]
    fn between_is_inverse_of_add() {
        let cal = BusinessCalendar::japan();
        let start = d(2026, 1, 5);
        for n in [0, 1, 5, 20, 100, 250] {
            let end = cal.add_business_days(start, n);
            assert_eq!(cal.business_days_between(start, end), n, "n={n}");
            assert_eq!(cal.business_days_between(end, start), -n);
        }
    }

    #[test]
    fn business_days_in_2026() {
        let cal = BusinessCalendar::japan();
        let count = cal.business_days(d(2026, 1, 1), d(2026, 12, 31)).count();
        // 365日 − 土日104日 − 平日の休日17日 = 244日
        let weekday_holidays = holiday::holidays_in_year(2026)
            .unwrap()
            .iter()
            .filter(|h| h.date.weekday().num_days_from_monday() < 5)
            .count();
        assert_eq!(weekday_holidays, 17);
        assert_eq!(count, 365 - 104 - weekday_holidays);
    }

    #[test]
    fn banks_year_end() {
        let cal = BusinessCalendar::japanese_banks();
        assert!(!cal.is_business_day(d(2026, 12, 31))); // 木
        assert!(cal.is_business_day(d(2027, 1, 4))); // 月曜は営業
        assert_eq!(cal.next_business_day(d(2026, 12, 30)), d(2027, 1, 4));
        assert!(BusinessCalendar::japan().is_business_day(d(2026, 12, 31)));
    }

    #[test]
    fn conventions() {
        let cal = BusinessCalendar::japan();
        // 2026-05-31 は日曜
        assert_eq!(
            cal.adjust(d(2026, 5, 31), Convention::Following),
            d(2026, 6, 1)
        );
        assert_eq!(
            cal.adjust(d(2026, 5, 31), Convention::ModifiedFollowing),
            d(2026, 5, 29)
        );
        assert_eq!(
            cal.adjust(d(2026, 5, 31), Convention::Preceding),
            d(2026, 5, 29)
        );
        assert_eq!(
            cal.adjust(d(2026, 5, 31), Convention::Unadjusted),
            d(2026, 5, 31)
        );
        // 2026-11-01 は日曜 → ModifiedPreceding は月をまたがないよう翌営業日
        assert_eq!(
            cal.adjust(d(2026, 11, 1), Convention::ModifiedPreceding),
            d(2026, 11, 2)
        );
        assert_eq!(
            cal.adjust(d(2026, 11, 2), Convention::Preceding),
            d(2026, 11, 2)
        );
    }

    #[test]
    fn month_helpers() {
        let cal = BusinessCalendar::japan();
        assert_eq!(
            cal.first_business_day_of_month(2026, 1),
            Some(d(2026, 1, 2))
        );
        assert_eq!(
            BusinessCalendar::japanese_banks().first_business_day_of_month(2026, 1),
            Some(d(2026, 1, 5))
        );
        assert_eq!(
            cal.last_business_day_of_month(2026, 5),
            Some(d(2026, 5, 29))
        );
        assert_eq!(
            cal.nth_business_day_of_month(2026, 5, 3),
            Some(d(2026, 5, 8))
        );
        assert_eq!(cal.nth_business_day_of_month(2026, 5, 0), None);
        assert_eq!(cal.nth_business_day_of_month(2026, 5, 30), None);
        assert_eq!(last_day_of_month(2028, 2), Some(d(2028, 2, 29)));
    }

    #[test]
    fn payment_terms() {
        let cal = BusinessCalendar::japanese_banks();
        // 月末締め翌月末払い
        assert_eq!(
            cal.payment_due(d(2026, 4, 30), 1, DueDay::EndOfMonth, Convention::Preceding),
            Some(d(2026, 5, 29))
        );
        // 20日締め翌月10日払い、休日なら翌営業日
        assert_eq!(
            cal.payment_due(d(2026, 4, 20), 1, DueDay::Day(10), Convention::Following),
            Some(d(2026, 5, 11))
        );
        // 年をまたぐ: 11月末締め翌々月末払い → 2027-01-31(日) → 1/29(金)
        assert_eq!(
            cal.payment_due(
                d(2026, 11, 30),
                2,
                DueDay::EndOfMonth,
                Convention::Preceding
            ),
            Some(d(2027, 1, 29))
        );
        // 存在しない日は月末に丸める
        assert_eq!(
            cal.payment_due(d(2026, 1, 31), 1, DueDay::Day(31), Convention::Unadjusted),
            Some(d(2026, 2, 28))
        );
    }

    #[test]
    fn custom_calendar() {
        let cal = BusinessCalendar::japan()
            .with_recurring_closure_range((12, 29), (1, 3))
            .with_holiday(d(2026, 6, 1))
            .with_business_day(d(2026, 6, 6)); // 土曜出勤
        assert!(!cal.is_business_day(d(2026, 12, 29)));
        assert!(!cal.is_business_day(d(2027, 1, 3)));
        assert!(!cal.is_business_day(d(2026, 6, 1)));
        assert!(cal.is_business_day(d(2026, 6, 6)));

        let sun_only = BusinessCalendar::japan().with_weekend(&[Weekday::Sun]);
        assert!(sun_only.is_business_day(d(2026, 6, 6)));
        assert!(!BusinessCalendar::weekends_only().is_closed(d(2026, 5, 4)));
    }

    #[test]
    #[should_panic]
    fn all_weekend_panics() {
        let all = [
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
            Weekday::Sat,
            Weekday::Sun,
        ];
        let _ = BusinessCalendar::japan().with_weekend(&all);
    }

    #[test]
    fn table_overrides_rules_within_its_range() {
        // 表には 2026 年の元日だけ。2026 年は表が正なので 5/4 は営業日扱い。
        let mut t = HolidayTable::new();
        t.insert(d(2026, 1, 1), "元日");
        let cal = BusinessCalendar::japan().with_holiday_table(t);
        assert!(!cal.is_business_day(d(2026, 1, 1)));
        assert!(cal.is_business_day(d(2026, 5, 4)));
        // 2027 年は表の範囲外なのでルール計算
        assert!(!cal.is_business_day(d(2027, 3, 22)));
    }
}
