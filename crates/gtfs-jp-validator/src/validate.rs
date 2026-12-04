//! 検査の本体。

use crate::feed::{Feed, Row, Table};
use crate::notice::{Notice, Report, Severity};
use crate::spec::{self, FilePresence, Kind, Req};
use chrono::NaiveDate;
use std::collections::{BTreeMap, HashMap, HashSet};

/// 検査のオプション。
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// 有効期限の判定に使う日付（`None` なら今日）。
    pub as_of: Option<NaiveDate>,
    /// 英語訳（`en`）がない停留所名を参考情報として報告するか。
    pub report_missing_english: bool,
}

/// フィードを検査してレポートを返します。
pub fn validate(feed: &Feed, options: &Options) -> Report {
    let mut v = Validator {
        feed,
        report: Report::default(),
        options,
    };
    v.report.spec = "GTFS-JP 第4.0版（公共交通運行情報標準データ仕様, 2026年3月）";
    for n in &feed.load_notices {
        v.report.push(n.clone());
    }
    for (name, t) in &feed.tables {
        v.report.files.insert(name.clone(), t.rows.len());
    }

    v.check_files();
    v.check_fields();
    v.check_feed_info();
    v.check_agency();
    v.check_stops();
    v.check_routes();
    v.check_calendar();
    v.check_trips_and_stop_times();
    v.check_fares();
    v.check_shapes();
    v.check_transfers_frequencies_pathways();
    v.check_attributions();
    v.check_translations();
    v.check_jp_extensions();

    v.report.sort();
    v.report
}

struct Validator<'a> {
    feed: &'a Feed,
    report: Report,
    options: &'a Options,
}

fn err(code: &'static str, msg: impl Into<String>) -> Notice {
    Notice::new(code, Severity::Error, msg)
}
fn warn(code: &'static str, msg: impl Into<String>) -> Notice {
    Notice::new(code, Severity::Warning, msg)
}
fn info(code: &'static str, msg: impl Into<String>) -> Notice {
    Notice::new(code, Severity::Info, msg)
}

/// 主キーなどの値の集合。
fn id_set<'t>(table: Option<&'t Table>, field: &str) -> HashSet<&'t str> {
    let mut set = HashSet::new();
    if let Some(t) = table {
        for r in &t.rows {
            if let Some(v) = t.get(r, field) {
                set.insert(v);
            }
        }
    }
    set
}

pub(crate) fn parse_date(s: &str) -> Option<NaiveDate> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y%m%d").ok()
}

/// "H:MM:SS" / "HH:MM:SS" を秒に。
pub(crate) fn parse_time(s: &str) -> Option<u32> {
    let mut it = s.split(':');
    let h = it.next()?;
    let m = it.next()?;
    let sec = it.next()?;
    if it.next().is_some() || h.is_empty() || h.len() > 3 || m.len() != 2 || sec.len() != 2 {
        return None;
    }
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    let sec: u32 = sec.parse().ok()?;
    if m >= 60 || sec >= 60 {
        return None;
    }
    Some(h * 3600 + m * 60 + sec)
}

fn is_lang(s: &str) -> bool {
    let mut parts = s.split('-');
    let first = parts.next().unwrap_or_default();
    if !(2..=3).contains(&first.len()) || !first.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn is_url(s: &str) -> bool {
    (s.starts_with("http://") || s.starts_with("https://")) && s.len() > 8 && !s.contains(' ')
}

fn is_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !s.contains(' ')
}

fn is_route_type(s: &str) -> bool {
    match s.parse::<u32>() {
        Ok(n) => matches!(n, 0..=7 | 11 | 12 | 100..=1702),
        Err(_) => false,
    }
}

/// 読み仮名として使える文字か（かな・長音・空白・英数字・一部記号）。
fn is_reading_char(c: char) -> bool {
    matches!(c,
        '\u{3041}'..='\u{309F}'   // ひらがな
        | '\u{30A0}'..='\u{30FF}' // カタカナ（ー・を含む）
        | '\u{31F0}'..='\u{31FF}' // カタカナ拡張
        | '\u{FF66}'..='\u{FF9F}' // 半角カナ
        | ' ' | '\u{3000}'
        | '0'..='9' | '０'..='９'
        | 'a'..='z' | 'A'..='Z' | 'ａ'..='ｚ' | 'Ａ'..='Ｚ'
        | '（' | '）' | '(' | ')' | '-' | '－' | '〜' | '~' | '.' | '．' | '、' | '/' | '／' | '&' | '＆'
    )
}

fn contains_kanji(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '々'))
}

impl<'a> Validator<'a> {
    fn push(&mut self, n: Notice) {
        self.report.push(n);
    }

    fn t(&self, name: &str) -> Option<&'a Table> {
        self.feed.table(name)
    }

    // ---------------------------------------------------------------
    // ファイル
    // ---------------------------------------------------------------
    fn check_files(&mut self) {
        for s in spec::FILES {
            let present = self.feed.has_file(s.name);
            match s.presence {
                FilePresence::Required if !present => self.push(
                    err(
                        "missing_required_file",
                        format!("必須ファイル {} がありません", s.name),
                    )
                    .file(s.name),
                ),
                FilePresence::Recommended if !present => self.push(
                    info(
                        "recommended_file_missing",
                        format!("推奨ファイル {} がありません", s.name),
                    )
                    .file(s.name),
                ),
                _ => {}
            }
        }

        if !self.feed.has_file("calendar.txt") && !self.feed.has_file("calendar_dates.txt") {
            self.push(err(
                "missing_calendar",
                "calendar.txt と calendar_dates.txt の少なくとも一方が必要です",
            ));
        }
        if !self.feed.has_file("shapes.txt") {
            self.push(
                info(
                    "shapes_missing",
                    "shapes.txt がありません（フリー乗降がある場合は必須、定路線では推奨）",
                )
                .file("shapes.txt"),
            );
        }

        let mut names: Vec<&String> = self.feed.tables.keys().collect();
        names.extend(self.feed.other_files.iter());
        for name in names {
            let known =
                spec::file_spec(name).is_some() || spec::OTHER_KNOWN_FILES.contains(&name.as_str());
            if spec::LEGACY_JP_FILES.contains(&name.as_str()) {
                self.push(
                    info(
                        "legacy_jp_file",
                        format!(
                            "{name} は第4.0版で本則から外れ「参考」扱いになりました。今後の作成は不要ですが、必要なら含めても構いません"
                        ),
                    )
                    .file(name.clone()),
                );
            } else if name.ends_with("_jp.txt") {
                self.push(
                    warn(
                        "jp_suffix_file",
                        format!("{name}: 第4.0版では独自ファイルの名前の末尾に「jp」を付けないこととされています"),
                    )
                    .file(name.clone()),
                );
            } else if !known {
                self.push(
                    info("unknown_file", format!("{name} は仕様にないファイルです"))
                        .file(name.clone()),
                );
            }
        }

        if self
            .t("routes.txt")
            .is_some_and(|t| t.has_column("network_id"))
            && (self.feed.has_file("networks.txt") || self.feed.has_file("route_networks.txt"))
        {
            self.push(err(
                "forbidden_network_files",
                "routes.txt に network_id がある場合、networks.txt・route_networks.txt は使えません",
            ));
        }
    }

    // ---------------------------------------------------------------
    // 必須フィールドと形式
    // ---------------------------------------------------------------
    fn check_fields(&mut self) {
        for s in spec::FILES {
            let Some(t) = self.t(s.name) else { continue };
            if t.rows.is_empty() {
                let sev = if s.presence == FilePresence::Required {
                    Severity::Error
                } else {
                    Severity::Warning
                };
                self.push(Notice::new("empty_table", sev, "データ行がありません").file(s.name));
            }
            for fs in s.fields {
                let has = t.has_column(fs.name);
                if !has && fs.req != Req::No {
                    self.push(
                        err(
                            "missing_required_column",
                            format!("必須の列 {} がありません", fs.name),
                        )
                        .file(s.name)
                        .field(fs.name),
                    );
                    continue;
                }
                if !has {
                    continue;
                }
                for r in &t.rows {
                    match t.get(r, fs.name) {
                        None if fs.req == Req::Value => self.push(
                            err("missing_required_value", format!("{} が空です", fs.name))
                                .file(s.name)
                                .line(r.line)
                                .field(fs.name),
                        ),
                        None => {}
                        Some(value) => self.check_kind(s.name, r, fs.name, fs.kind, value),
                    }
                }
            }
        }
    }

    fn check_kind(&mut self, file: &str, r: &Row, field: &'static str, kind: Kind, v: &str) {
        let bad = |what: &str| {
            err(
                "invalid_format",
                format!("{field} の値 {v:?} は{what}ではありません"),
            )
            .file(file)
            .line(r.line)
            .field(field)
        };
        match kind {
            Kind::Text => {}
            Kind::Url if !is_url(v) => self.push(bad("URL（http:// または https://）")),
            Kind::Email if !is_email(v) => self.push(bad("メールアドレス")),
            Kind::Lang if !is_lang(v) => self.push(bad("言語コード")),
            Kind::Timezone => {
                if !v.contains('/') {
                    self.push(bad("タイムゾーン（例: Asia/Tokyo）"));
                } else if v != "Asia/Tokyo" {
                    self.push(
                        warn(
                            "timezone_not_asia_tokyo",
                            format!("{field} が {v} です。国内のデータは通常 Asia/Tokyo です"),
                        )
                        .file(file)
                        .line(r.line)
                        .field(field),
                    );
                }
            }
            Kind::Date if parse_date(v).is_none() => self.push(bad("日付（YYYYMMDD）")),
            Kind::Time if parse_time(v).is_none() => self.push(bad("時刻（H:MM:SS）")),
            Kind::Lat | Kind::Lon => {
                let range = if kind == Kind::Lat {
                    -90.0..=90.0
                } else {
                    -180.0..=180.0
                };
                match v.parse::<f64>() {
                    Ok(x) if range.contains(&x) => {}
                    _ => self.push(bad(if kind == Kind::Lat {
                        "緯度"
                    } else {
                        "経度"
                    })),
                }
            }
            Kind::NonNegInt if v.parse::<u64>().is_err() => self.push(bad("0以上の整数")),
            Kind::PosInt if !v.parse::<u64>().is_ok_and(|n| n > 0) => self.push(bad("1以上の整数")),
            Kind::NonNegFloat if !v.parse::<f64>().is_ok_and(|x| x >= 0.0) => {
                self.push(bad("0以上の数値"))
            }
            Kind::Float if v.parse::<f64>().is_err() => self.push(bad("数値")),
            Kind::Color if !(v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit())) => {
                self.push(bad("6桁の16進カラー（例: FF0000）"))
            }
            Kind::Currency => {
                if !(v.len() == 3 && v.bytes().all(|b| b.is_ascii_uppercase())) {
                    self.push(bad("通貨コード（例: JPY）"));
                } else if v != "JPY" {
                    self.push(
                        warn(
                            "currency_not_jpy",
                            format!("通貨が {v} です（国内は通常 JPY）"),
                        )
                        .file(file)
                        .line(r.line)
                        .field(field),
                    );
                }
            }
            Kind::Enum(values) if !values.contains(&v) => {
                self.push(bad(&format!("許される値（{}）", values.join(", "))))
            }
            Kind::RouteType if !is_route_type(v) => self.push(bad("route_type")),
            _ => {}
        }
    }

    // ---------------------------------------------------------------
    // 主キーの重複
    // ---------------------------------------------------------------
    fn check_unique(&mut self, file: &str, fields: &[&str]) {
        let Some(t) = self.t(file) else { return };
        if !fields.iter().all(|f| t.has_column(f)) {
            return;
        }
        let mut seen: HashMap<Vec<&str>, usize> = HashMap::new();
        for r in &t.rows {
            let key: Option<Vec<&str>> = fields.iter().map(|f| t.get(r, f)).collect();
            let Some(key) = key else { continue };
            if let Some(first) = seen.get(&key) {
                self.push(
                    err(
                        "duplicate_key",
                        format!(
                            "{} = {} が重複しています（最初は {first} 行目）",
                            fields.join("+"),
                            key.join("+")
                        ),
                    )
                    .file(file)
                    .line(r.line)
                    .field(fields.join("+")),
                );
            } else {
                seen.insert(key, r.line);
            }
        }
    }

    /// 参照先が存在するか。
    fn check_ref(
        &mut self,
        file: &str,
        field: &'static str,
        targets: &HashSet<&str>,
        target_desc: &str,
    ) {
        let Some(t) = self.t(file) else { return };
        for r in &t.rows {
            if let Some(v) = t.get(r, field) {
                if !targets.contains(v) {
                    self.push(
                        err(
                            "foreign_key_violation",
                            format!("{field} = {v} が {target_desc} にありません"),
                        )
                        .file(file)
                        .line(r.line)
                        .field(field),
                    );
                }
            }
        }
    }

    // ---------------------------------------------------------------
    // 各ファイル
    // ---------------------------------------------------------------
    fn check_feed_info(&mut self) {
        let Some(t) = self.t("feed_info.txt") else {
            return;
        };
        if t.rows.len() > 1 {
            self.push(
                err(
                    "multiple_feed_info",
                    "feed_info.txt は1行だけにしてください",
                )
                .file("feed_info.txt"),
            );
        }
        let Some(r) = t.rows.first() else { return };
        let start = t.get(r, "feed_start_date").and_then(parse_date);
        let end = t.get(r, "feed_end_date").and_then(parse_date);
        if let (Some(s), Some(e)) = (start, end) {
            if s > e {
                self.push(
                    err(
                        "start_after_end",
                        "feed_start_date が feed_end_date より後です",
                    )
                    .file("feed_info.txt")
                    .line(r.line),
                );
            }
        }
        let today = self
            .options
            .as_of
            .unwrap_or_else(|| chrono::Local::now().date_naive());
        if let Some(e) = end {
            if e < today {
                self.push(
                    warn(
                        "feed_expired",
                        format!("有効期間が {e} に終わっています（基準日 {today}）"),
                    )
                    .file("feed_info.txt")
                    .line(r.line)
                    .field("feed_end_date"),
                );
            }
        }
        if let Some(s) = start {
            if s > today {
                self.push(
                    info(
                        "feed_not_yet_valid",
                        format!("有効期間は {s} からです（基準日 {today}）"),
                    )
                    .file("feed_info.txt")
                    .line(r.line)
                    .field("feed_start_date"),
                );
            }
        }
        if let Some(lang) = t.get(r, "feed_lang") {
            if lang != "ja" {
                self.push(
                    info(
                        "feed_lang_not_ja",
                        format!("feed_lang が {lang} です（国内のデータは通常 ja）"),
                    )
                    .file("feed_info.txt")
                    .field("feed_lang"),
                );
            }
        }
    }

    fn check_agency(&mut self) {
        self.check_unique("agency.txt", &["agency_id"]);
        let Some(t) = self.t("agency.txt") else {
            return;
        };
        let tzs: HashSet<&str> = t
            .rows
            .iter()
            .filter_map(|r| t.get(r, "agency_timezone"))
            .collect();
        if tzs.len() > 1 {
            self.push(
                err(
                    "inconsistent_agency_timezone",
                    "agency_timezone は全事業者で同じにする必要があります",
                )
                .file("agency.txt"),
            );
        }
    }

    fn check_stops(&mut self) {
        self.check_unique("stops.txt", &["stop_id"]);
        let Some(t) = self.t("stops.txt") else { return };
        let types: HashMap<&str, &str> = t
            .rows
            .iter()
            .filter_map(|r| {
                Some((
                    t.get(r, "stop_id")?,
                    t.get(r, "location_type").unwrap_or("0"),
                ))
            })
            .collect();

        for r in &t.rows {
            let lt = t.get(r, "location_type").unwrap_or("0");
            let id = t.get(r, "stop_id").unwrap_or("?");
            if matches!(lt, "0" | "1" | "2") {
                for field in ["stop_name", "stop_lat", "stop_lon"] {
                    if t.get(r, field).is_none() {
                        self.push(
                            err(
                                "missing_required_value",
                                format!("location_type {lt} の停留所 {id} には {field} が必要です"),
                            )
                            .file("stops.txt")
                            .line(r.line)
                            .field(field),
                        );
                    }
                }
            }
            match (lt, t.get(r, "parent_station")) {
                ("2" | "3" | "4", None) => self.push(
                    err(
                        "missing_parent_station",
                        format!("location_type {lt} には parent_station が必要です"),
                    )
                    .file("stops.txt")
                    .line(r.line)
                    .field("parent_station"),
                ),
                ("1", Some(_)) => self.push(
                    err(
                        "forbidden_parent_station",
                        "駅（location_type 1）に parent_station は設定できません",
                    )
                    .file("stops.txt")
                    .line(r.line)
                    .field("parent_station"),
                ),
                (_, Some(p)) => match types.get(p) {
                    None => self.push(
                        err(
                            "foreign_key_violation",
                            format!("parent_station = {p} が stops.txt にありません"),
                        )
                        .file("stops.txt")
                        .line(r.line)
                        .field("parent_station"),
                    ),
                    Some(&pt) if lt == "0" && pt != "1" => self.push(
                        err(
                            "wrong_parent_location_type",
                            format!("停留所の親 {p} は駅（location_type 1）である必要があります"),
                        )
                        .file("stops.txt")
                        .line(r.line)
                        .field("parent_station"),
                    ),
                    _ => {}
                },
                _ => {}
            }
            // 座標の妥当性（日本国内か・緯度経度の取り違え）
            if let (Some(lat), Some(lon)) = (
                t.get(r, "stop_lat").and_then(|v| v.parse::<f64>().ok()),
                t.get(r, "stop_lon").and_then(|v| v.parse::<f64>().ok()),
            ) {
                let in_japan =
                    |la: f64, lo: f64| (20.0..=46.0).contains(&la) && (122.0..=154.0).contains(&lo);
                if !in_japan(lat, lon) {
                    if in_japan(lon, lat) {
                        self.push(
                            err(
                                "lat_lon_swapped",
                                format!("停留所 {id} の緯度と経度が逆になっているようです"),
                            )
                            .file("stops.txt")
                            .line(r.line),
                        );
                    } else if lat == 0.0 && lon == 0.0 {
                        self.push(
                            err(
                                "zero_coordinates",
                                format!("停留所 {id} の座標が (0, 0) です"),
                            )
                            .file("stops.txt")
                            .line(r.line),
                        );
                    } else {
                        self.push(
                            warn(
                                "coordinates_outside_japan",
                                format!("停留所 {id} の座標 ({lat}, {lon}) が日本の範囲外です"),
                            )
                            .file("stops.txt")
                            .line(r.line),
                        );
                    }
                }
            }
        }
    }

    fn check_routes(&mut self) {
        self.check_unique("routes.txt", &["route_id"]);
        let agencies = id_set(self.t("agency.txt"), "agency_id");
        self.check_ref("routes.txt", "agency_id", &agencies, "agency.txt");
        let Some(t) = self.t("routes.txt") else {
            return;
        };
        for r in &t.rows {
            if t.get(r, "route_short_name").is_none() && t.get(r, "route_long_name").is_none() {
                self.push(
                    err(
                        "missing_route_name",
                        "route_short_name と route_long_name の少なくとも一方が必要です",
                    )
                    .file("routes.txt")
                    .line(r.line),
                );
            }
            if let (Some(c), Some(tc)) = (t.get(r, "route_color"), t.get(r, "route_text_color")) {
                if c.eq_ignore_ascii_case(tc) {
                    self.push(
                        warn(
                            "same_route_color_and_text_color",
                            "route_color と route_text_color が同じで文字が読めません",
                        )
                        .file("routes.txt")
                        .line(r.line),
                    );
                }
            }
        }
    }

    fn check_calendar(&mut self) {
        self.check_unique("calendar.txt", &["service_id"]);
        self.check_unique("calendar_dates.txt", &["service_id", "date"]);
        if let Some(t) = self.t("calendar.txt") {
            let days = [
                "monday",
                "tuesday",
                "wednesday",
                "thursday",
                "friday",
                "saturday",
                "sunday",
            ];
            let added: HashSet<&str> = self
                .t("calendar_dates.txt")
                .map(|cd| {
                    cd.rows
                        .iter()
                        .filter(|r| cd.get(r, "exception_type") == Some("1"))
                        .filter_map(|r| cd.get(r, "service_id"))
                        .collect()
                })
                .unwrap_or_default();
            for r in &t.rows {
                let s = t.get(r, "start_date").and_then(parse_date);
                let e = t.get(r, "end_date").and_then(parse_date);
                if let (Some(s), Some(e)) = (s, e) {
                    if s > e {
                        self.push(
                            err("start_after_end", "start_date が end_date より後です")
                                .file("calendar.txt")
                                .line(r.line),
                        );
                    }
                }
                let none = days.iter().all(|d| t.get(r, d) != Some("1"));
                let sid = t.get(r, "service_id").unwrap_or_default();
                if none && !added.contains(sid) {
                    self.push(
                        warn("service_never_active", format!("service_id {sid} はどの曜日も運行せず、calendar_dates での追加もありません"))
                            .file("calendar.txt")
                            .line(r.line),
                    );
                }
            }
        }
    }

    fn check_trips_and_stop_times(&mut self) {
        self.check_unique("trips.txt", &["trip_id"]);
        self.check_unique("stop_times.txt", &["trip_id", "stop_sequence"]);

        let routes = id_set(self.t("routes.txt"), "route_id");
        self.check_ref("trips.txt", "route_id", &routes, "routes.txt");

        let mut services = id_set(self.t("calendar.txt"), "service_id");
        services.extend(id_set(self.t("calendar_dates.txt"), "service_id"));
        self.check_ref(
            "trips.txt",
            "service_id",
            &services,
            "calendar.txt / calendar_dates.txt",
        );

        if self.feed.has_file("shapes.txt") {
            let shapes = id_set(self.t("shapes.txt"), "shape_id");
            self.check_ref("trips.txt", "shape_id", &shapes, "shapes.txt");
        } else if let Some(t) = self.t("trips.txt") {
            if t.rows.iter().any(|r| t.get(r, "shape_id").is_some()) {
                self.push(
                    err(
                        "missing_shapes_file",
                        "trips.txt に shape_id がありますが shapes.txt がありません",
                    )
                    .file("trips.txt"),
                );
            }
        }

        let trips = id_set(self.t("trips.txt"), "trip_id");
        self.check_ref("stop_times.txt", "trip_id", &trips, "trips.txt");
        let stops = id_set(self.t("stops.txt"), "stop_id");
        self.check_ref("stop_times.txt", "stop_id", &stops, "stops.txt");

        let Some(st) = self.t("stop_times.txt") else {
            return;
        };
        let flex = st.has_column("location_group_id") || st.has_column("location_id");

        // trip ごとに並べる
        let mut by_trip: BTreeMap<&str, Vec<(u64, &Row)>> = BTreeMap::new();
        for r in &st.rows {
            if !flex && st.get(r, "stop_id").is_none() {
                self.push(
                    err("missing_required_value", "stop_id が空です")
                        .file("stop_times.txt")
                        .line(r.line)
                        .field("stop_id"),
                );
            }
            let (Some(trip), Some(seq)) = (
                st.get(r, "trip_id"),
                st.get(r, "stop_sequence")
                    .and_then(|s| s.parse::<u64>().ok()),
            ) else {
                continue;
            };
            by_trip.entry(trip).or_default().push((seq, r));
        }

        for (trip, rows) in by_trip.iter_mut() {
            rows.sort_by_key(|(seq, _)| *seq);
            if rows.len() < 2 {
                self.push(
                    err(
                        "too_few_stop_times",
                        format!(
                            "便 {trip} の停車が {} か所しかありません（2か所以上必要）",
                            rows.len()
                        ),
                    )
                    .file("stop_times.txt")
                    .line(rows[0].1.line),
                );
            }
            // 始発・終着には時刻が必要
            for &(_, r) in [rows.first(), rows.last()].into_iter().flatten() {
                for field in ["arrival_time", "departure_time"] {
                    if st.get(r, field).is_none() {
                        self.push(
                            err(
                                "missing_terminal_time",
                                format!("便 {trip} の始発・終着の {field} が空です"),
                            )
                            .file("stop_times.txt")
                            .line(r.line)
                            .field(field),
                        );
                    }
                }
            }
            // 時刻が戻っていないか
            let mut last: Option<(u32, usize)> = None;
            for &(_, r) in rows.iter() {
                let arr = st.get(r, "arrival_time").and_then(parse_time);
                let dep = st.get(r, "departure_time").and_then(parse_time);
                if let (Some(a), Some(d)) = (arr, dep) {
                    if d < a {
                        self.push(
                            err(
                                "departure_before_arrival",
                                "departure_time が arrival_time より前です",
                            )
                            .file("stop_times.txt")
                            .line(r.line),
                        );
                    }
                }
                for time in [arr, dep].into_iter().flatten() {
                    if let Some((prev, prev_line)) = last {
                        if time < prev {
                            self.push(
                                err(
                                    "decreasing_stop_time",
                                    format!(
                                        "便 {trip} の時刻が {prev_line} 行目より前に戻っています"
                                    ),
                                )
                                .file("stop_times.txt")
                                .line(r.line),
                            );
                        }
                    }
                    last = Some((time, r.line));
                }
            }
        }

        // 使われていないもの
        if let Some(t) = self.t("trips.txt") {
            for r in &t.rows {
                if let Some(id) = t.get(r, "trip_id") {
                    if !by_trip.contains_key(id) {
                        self.push(
                            err(
                                "trip_without_stop_times",
                                format!("便 {id} に stop_times がありません"),
                            )
                            .file("trips.txt")
                            .line(r.line),
                        );
                    }
                }
            }
        }
        let used_routes = id_set(self.t("trips.txt"), "route_id");
        if let Some(t) = self.t("routes.txt") {
            for r in &t.rows {
                if let Some(id) = t.get(r, "route_id") {
                    if !used_routes.contains(id) {
                        self.push(
                            warn("unused_route", format!("路線 {id} を使う便がありません"))
                                .file("routes.txt")
                                .line(r.line),
                        );
                    }
                }
            }
        }
        let used_stops = id_set(Some(st), "stop_id");
        if let Some(t) = self.t("stops.txt") {
            for r in &t.rows {
                let lt = t.get(r, "location_type").unwrap_or("0");
                if let Some(id) = t.get(r, "stop_id") {
                    if lt == "0" && !used_stops.contains(id) {
                        self.push(
                            info(
                                "unused_stop",
                                format!("停留所 {id} はどの便も使っていません"),
                            )
                            .file("stops.txt")
                            .line(r.line),
                        );
                    }
                }
            }
        }
    }

    fn check_fares(&mut self) {
        self.check_unique("fare_attributes.txt", &["fare_id"]);
        let agencies = id_set(self.t("agency.txt"), "agency_id");
        self.check_ref("fare_attributes.txt", "agency_id", &agencies, "agency.txt");
        if agencies.len() > 1 {
            if let Some(t) = self.t("fare_attributes.txt") {
                for r in &t.rows {
                    if t.get(r, "agency_id").is_none() {
                        self.push(
                            err(
                                "missing_required_value",
                                "事業者が複数ある場合は agency_id が必要です",
                            )
                            .file("fare_attributes.txt")
                            .line(r.line)
                            .field("agency_id"),
                        );
                    }
                }
            }
        }
        let fares = id_set(self.t("fare_attributes.txt"), "fare_id");
        self.check_ref("fare_rules.txt", "fare_id", &fares, "fare_attributes.txt");
        let routes = id_set(self.t("routes.txt"), "route_id");
        self.check_ref("fare_rules.txt", "route_id", &routes, "routes.txt");
        let zones = id_set(self.t("stops.txt"), "zone_id");
        for field in ["origin_id", "destination_id", "contains_id"] {
            self.check_ref("fare_rules.txt", field, &zones, "stops.txt の zone_id");
        }
        if !self.feed.has_file("fare_rules.txt") && fares.len() > 1 {
            self.push(
                warn(
                    "missing_fare_rules",
                    "運賃が複数ありますが fare_rules.txt がありません（全線均一運賃以外では必須）",
                )
                .file("fare_rules.txt"),
            );
        }
    }

    fn check_shapes(&mut self) {
        self.check_unique("shapes.txt", &["shape_id", "shape_pt_sequence"]);
        let Some(t) = self.t("shapes.txt") else {
            return;
        };
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for r in &t.rows {
            if let Some(id) = t.get(r, "shape_id") {
                *counts.entry(id).or_default() += 1;
            }
        }
        let mut ids: Vec<_> = counts.into_iter().filter(|(_, c)| *c < 2).collect();
        ids.sort();
        for (id, _) in ids {
            self.push(
                warn(
                    "shape_too_short",
                    format!("shape_id {id} の点が1つしかありません"),
                )
                .file("shapes.txt"),
            );
        }
    }

    fn check_transfers_frequencies_pathways(&mut self) {
        let stops = id_set(self.t("stops.txt"), "stop_id");
        let trips = id_set(self.t("trips.txt"), "trip_id");
        let routes = id_set(self.t("routes.txt"), "route_id");
        for f in ["from_stop_id", "to_stop_id"] {
            self.check_ref("transfers.txt", f, &stops, "stops.txt");
            self.check_ref("pathways.txt", f, &stops, "stops.txt");
        }
        for f in ["from_trip_id", "to_trip_id"] {
            self.check_ref("transfers.txt", f, &trips, "trips.txt");
        }
        for f in ["from_route_id", "to_route_id"] {
            self.check_ref("transfers.txt", f, &routes, "routes.txt");
        }
        self.check_ref("frequencies.txt", "trip_id", &trips, "trips.txt");
        self.check_unique("pathways.txt", &["pathway_id"]);
        self.check_unique("levels.txt", &["level_id"]);

        if let Some(t) = self.t("transfers.txt") {
            for r in &t.rows {
                let ty = t.get(r, "transfer_type").unwrap_or("0");
                let need: &[&str] = match ty {
                    "1" | "2" | "3" => &["from_stop_id", "to_stop_id"],
                    "4" | "5" => &["from_trip_id", "to_trip_id"],
                    _ => &[],
                };
                for f in need
                    .iter()
                    .copied()
                    .chain((ty == "2").then_some("min_transfer_time"))
                {
                    if t.get(r, f).is_none() {
                        self.push(
                            err(
                                "missing_required_value",
                                format!("transfer_type {ty} では {f} が必要です"),
                            )
                            .file("transfers.txt")
                            .line(r.line)
                            .field(f),
                        );
                    }
                }
            }
        }

        if let Some(t) = self.t("frequencies.txt") {
            for r in &t.rows {
                let s = t.get(r, "start_time").and_then(parse_time);
                let e = t.get(r, "end_time").and_then(parse_time);
                if let (Some(s), Some(e)) = (s, e) {
                    if s >= e {
                        self.push(
                            err("start_after_end", "start_time が end_time 以降です")
                                .file("frequencies.txt")
                                .line(r.line),
                        );
                    }
                }
            }
        }
    }

    fn check_attributions(&mut self) {
        let Some(t) = self.t("attributions.txt") else {
            return;
        };
        for r in &t.rows {
            let any = ["is_producer", "is_operator", "is_authority"]
                .iter()
                .any(|f| t.get(r, f) == Some("1"));
            if !any {
                self.push(
                    err(
                        "attribution_without_role",
                        "is_producer・is_operator・is_authority の少なくとも1つを 1 にしてください",
                    )
                    .file("attributions.txt")
                    .line(r.line),
                );
            }
        }
        self.check_unique("attributions.txt", &["attribution_id"]);
    }

    // ---------------------------------------------------------------
    // translations.txt（読み仮名 ja-Hrkt は停留所名に必須）
    // ---------------------------------------------------------------
    fn check_translations(&mut self) {
        let tr = self.t("translations.txt");

        // (table, field, language) → record_id 集合 / field_value 集合
        let mut by_record: HashSet<(&str, &str, &str, &str)> = HashSet::new();
        let mut by_value: HashSet<(&str, &str, &str, &str)> = HashSet::new();

        if let Some(t) = tr {
            for r in &t.rows {
                let (Some(table), Some(field), Some(lang)) = (
                    t.get(r, "table_name"),
                    t.get(r, "field_name"),
                    t.get(r, "language"),
                ) else {
                    continue;
                };
                let record_id = t.get(r, "record_id");
                let sub_id = t.get(r, "record_sub_id");
                let value = t.get(r, "field_value");
                let at = |n: Notice| n.file("translations.txt").line(r.line);

                if !spec::TRANSLATABLE_TABLES.contains(&table)
                    && !self.feed.has_file(&format!("{table}.txt"))
                {
                    self.push(at(warn(
                        "unknown_translation_table",
                        format!("table_name {table} に対応するファイルがありません"),
                    )));
                }
                if let Some(target) = self.t(&format!("{table}.txt")) {
                    if !target.has_column(field) {
                        self.push(at(warn(
                            "unknown_translation_field",
                            format!("{table}.txt に列 {field} がありません"),
                        )));
                    }
                }

                if table == "feed_info" {
                    if record_id.is_some() || sub_id.is_some() || value.is_some() {
                        self.push(at(err(
                            "translation_key_forbidden",
                            "feed_info の翻訳では record_id・record_sub_id・field_value は設定できません",
                        )));
                    }
                } else {
                    match (record_id, value) {
                        (None, None) => self.push(at(err(
                            "translation_key_missing",
                            "record_id か field_value のどちらかが必要です",
                        ))),
                        (Some(_), Some(_)) => self.push(at(err(
                            "translation_key_conflict",
                            "record_id と field_value は同時に設定できません",
                        ))),
                        _ => {}
                    }
                    if table == "stop_times" && record_id.is_some() && sub_id.is_none() {
                        self.push(at(err(
                            "translation_missing_sub_id",
                            "stop_times の翻訳で record_id を使う場合は record_sub_id（stop_sequence）が必要です",
                        )));
                    }
                    if table != "stop_times" && sub_id.is_some() {
                        self.push(at(warn(
                            "translation_unexpected_sub_id",
                            "record_sub_id は stop_times の翻訳でのみ使います",
                        )));
                    }
                }

                if let Some(text) = t.get(r, "translation") {
                    if lang == "ja-Hrkt" {
                        if contains_kanji(text) {
                            self.push(at(warn(
                                "reading_contains_kanji",
                                format!("読み仮名 {text:?} に漢字が含まれています"),
                            )));
                        } else if !text.chars().all(is_reading_char) {
                            self.push(at(info(
                                "reading_unusual_chars",
                                format!("読み仮名 {text:?} にかな以外の文字が含まれています"),
                            )));
                        }
                    }
                }

                if let Some(id) = record_id {
                    by_record.insert((table, field, lang, id));
                }
                if let Some(v) = value {
                    by_value.insert((table, field, lang, v));
                }
            }

            // record_id の参照先
            let pk: &[(&str, &str)] = &[
                ("agency", "agency_id"),
                ("stops", "stop_id"),
                ("routes", "route_id"),
                ("trips", "trip_id"),
                ("stop_times", "trip_id"),
                ("levels", "level_id"),
                ("pathways", "pathway_id"),
                ("attributions", "attribution_id"),
            ];
            let id_sets: HashMap<&str, HashSet<&str>> = pk
                .iter()
                .map(|(table, key)| (*table, id_set(self.t(&format!("{table}.txt")), key)))
                .collect();
            for r in &t.rows {
                let (Some(table), Some(id)) = (t.get(r, "table_name"), t.get(r, "record_id"))
                else {
                    continue;
                };
                if let Some(ids) = id_sets.get(table) {
                    if self.feed.has_file(&format!("{table}.txt")) && !ids.contains(id) {
                        self.push(
                            warn(
                                "translation_record_not_found",
                                format!("record_id {id} が {table}.txt にありません"),
                            )
                            .file("translations.txt")
                            .line(r.line),
                        );
                    }
                }
            }
        }

        // 停留所名の読み仮名（必須）と英語（推奨）
        let Some(stops) = self.t("stops.txt") else {
            return;
        };
        let mut missing_en = 0usize;
        for r in &stops.rows {
            let lt = stops.get(r, "location_type").unwrap_or("0");
            if !matches!(lt, "0" | "1") {
                continue;
            }
            let (Some(id), Some(name)) = (stops.get(r, "stop_id"), stops.get(r, "stop_name"))
            else {
                continue;
            };
            let has = |lang: &str| {
                by_record.contains(&("stops", "stop_name", lang, id))
                    || by_value.contains(&("stops", "stop_name", lang, name))
            };
            if !has("ja-Hrkt") {
                self.push(
                    err("missing_stop_name_reading", format!("停留所 {id}「{name}」の読み仮名（ja-Hrkt）が translations.txt にありません"))
                        .file("stops.txt")
                        .line(r.line)
                        .field("stop_name"),
                );
            }
            if !has("en") {
                missing_en += 1;
            }
        }
        if self.options.report_missing_english && missing_en > 0 {
            self.push(
                info(
                    "missing_english_stop_names",
                    format!("英語訳（en）がない停留所名が {missing_en} 件あります（推奨）"),
                )
                .file("translations.txt"),
            );
        }
    }

    // ---------------------------------------------------------------
    // JP 拡張
    // ---------------------------------------------------------------
    fn check_jp_extensions(&mut self) {
        for (name, t) in &self.feed.tables {
            for h in &t.headers {
                if h.starts_with("jp_")
                    && !spec::KNOWN_JP_FIELDS.contains(&(name.as_str(), h.as_str()))
                    && !spec::LEGACY_JP_FILES.contains(&name.as_str())
                {
                    self.report.push(
                        warn("jp_prefix_field", format!("{h}: 第4.0版では独自フィールドの先頭に「jp」を付けないこととされています"))
                            .file(name.clone())
                            .field(h.clone()),
                    );
                }
            }
        }
        // trips.jp_office_id → office_jp.txt
        if let Some(office) = self.t("office_jp.txt") {
            let key = if office.has_column("office_id") {
                "office_id"
            } else {
                "jp_office_id"
            };
            let offices = id_set(Some(office), key);
            self.check_ref("trips.txt", "jp_office_id", &offices, "office_jp.txt");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_parsing() {
        assert_eq!(parse_time("8:05:00"), Some(8 * 3600 + 300));
        assert_eq!(parse_time("25:30:00"), Some(25 * 3600 + 1800));
        assert_eq!(parse_time("08:60:00"), None);
        assert_eq!(parse_time("8:5:00"), None);
        assert_eq!(parse_time("08:05"), None);
    }

    #[test]
    fn small_helpers() {
        assert!(is_lang("ja") && is_lang("ja-Hrkt") && is_lang("en") && !is_lang("japanese"));
        assert!(is_url("https://example.jp/") && !is_url("example.jp"));
        assert!(is_route_type("3") && is_route_type("700") && !is_route_type("8"));
        assert!(parse_date("20260230").is_none() && parse_date("20260228").is_some());
        assert!(contains_kanji("那覇") && !contains_kanji("なは"));
        assert!("なはばすたーみなる".chars().all(is_reading_char));
    }
}
