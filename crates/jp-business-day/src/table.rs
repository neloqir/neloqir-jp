//! 内閣府「国民の祝日」CSV などの公式データを読み込むための表。

use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::fmt;

/// 日付 → 名称 の休日表。
///
/// 内閣府が公開している `syukujitsu.csv`（`1955/1/1,元日` 形式）を読み込めます。
/// 配布ファイルは Shift_JIS なので、文字コードの変換は呼び出し側で行ってください
/// （`encoding_rs` などが使えます）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HolidayTable {
    entries: BTreeMap<NaiveDate, String>,
}

/// CSV の読み込みエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvError {
    /// 1始まりの行番号。
    pub line: usize,
    /// 内容。
    pub message: String,
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for CsvError {}

impl HolidayTable {
    /// 空の表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 休日を追加します（同じ日付は上書き）。
    pub fn insert(&mut self, date: NaiveDate, name: impl Into<String>) {
        self.entries.insert(date, name.into());
    }

    /// 内閣府形式の CSV（UTF-8 に変換済みの文字列）を読み込みます。
    ///
    /// - 先頭が数字でない行（見出し行など）と空行は読み飛ばします。
    /// - 日付は `YYYY/M/D` と `YYYY-MM-DD` の両方を受け付けます。
    ///
    /// ```
    /// let csv = "国民の祝日・休日月日,国民の祝日・休日名称\n2026/1/1,元日\n2026/9/22,休日\n";
    /// let t = jp_business_day::HolidayTable::from_cabinet_office_csv(csv).unwrap();
    /// assert_eq!(t.len(), 2);
    /// ```
    pub fn from_cabinet_office_csv(text: &str) -> Result<Self, CsvError> {
        let mut table = Self::new();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || !line.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let mut cols = line.splitn(2, ',');
            let date_str = cols.next().unwrap_or_default().trim();
            let name = cols.next().unwrap_or_default().trim().trim_matches('"');
            let date = parse_date(date_str).ok_or_else(|| CsvError {
                line: i + 1,
                message: format!("invalid date {date_str:?}"),
            })?;
            table.insert(date, name);
        }
        Ok(table)
    }

    /// 指定日の名称。
    pub fn get(&self, date: NaiveDate) -> Option<&str> {
        self.entries.get(&date).map(String::as_str)
    }

    /// 指定日が表に含まれるか。
    pub fn contains(&self, date: NaiveDate) -> bool {
        self.entries.contains_key(&date)
    }

    /// 件数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 空かどうか。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 表に含まれる年の範囲（最初の年, 最後の年）。
    pub fn year_range(&self) -> Option<(i32, i32)> {
        use chrono::Datelike;
        let first = self.entries.keys().next()?.year();
        let last = self.entries.keys().next_back()?.year();
        Some((first, last))
    }

    /// 日付順のイテレータ。
    pub fn iter(&self) -> impl Iterator<Item = (NaiveDate, &str)> {
        self.entries.iter().map(|(d, n)| (*d, n.as_str()))
    }
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    let sep = if s.contains('/') { '/' } else { '-' };
    let mut it = s.split(sep);
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    NaiveDate::from_ymd_opt(y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cabinet_office_format() {
        let csv = "\u{feff}国民の祝日・休日月日,国民の祝日・休日名称\r\n\
                   1955/1/1,元日\r\n2026-09-22,休日\r\n\r\n";
        let t = HolidayTable::from_cabinet_office_csv(csv).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(
            t.get(NaiveDate::from_ymd_opt(1955, 1, 1).unwrap()),
            Some("元日")
        );
        assert_eq!(t.year_range(), Some((1955, 2026)));
    }

    #[test]
    fn reports_bad_lines() {
        let err = HolidayTable::from_cabinet_office_csv("2026/13/1,x").unwrap_err();
        assert_eq!(err.line, 1);
    }
}
