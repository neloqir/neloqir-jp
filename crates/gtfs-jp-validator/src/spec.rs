//! GTFS-JP 第4.0版（2026年3月、国土交通省）のファイル・フィールド定義。
//!
//! 仕様書「公共交通運行情報標準データ仕様（GTFS-JP）第4.0版」の
//! ファイルリストと各ファイルのフィールド区分をもとにしています。

/// ファイルの区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePresence {
    /// 必須。
    Required,
    /// 条件付必須（条件は個別の検査で判定）。
    Conditional,
    /// 推奨。
    Recommended,
    /// 任意。
    Optional,
}

/// フィールドの必須区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Req {
    /// 列があり、値も空でないこと。
    Value,
    /// 列があること（値は空でもよい。例: fare_attributes.transfers）。
    Column,
    /// 必須ではない（条件付きのものは個別に検査）。
    No,
}

/// 値の形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// ID・文字列（形式検査なし）。
    Text,
    /// URL。
    Url,
    /// メールアドレス。
    Email,
    /// 言語コード。
    Lang,
    /// タイムゾーン。
    Timezone,
    /// 日付 YYYYMMDD。
    Date,
    /// 時刻 H:MM:SS（24時以降も可）。
    Time,
    /// 緯度。
    Lat,
    /// 経度。
    Lon,
    /// 0以上の整数。
    NonNegInt,
    /// 1以上の整数。
    PosInt,
    /// 0以上の数値。
    NonNegFloat,
    /// 数値。
    Float,
    /// 6桁の16進カラー。
    Color,
    /// 通貨コード。
    Currency,
    /// 列挙値。
    Enum(&'static [&'static str]),
    /// route_type（基本値と拡張値）。
    RouteType,
}

/// フィールド定義。
#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    /// フィールド名。
    pub name: &'static str,
    /// 必須区分。
    pub req: Req,
    /// 形式。
    pub kind: Kind,
}

/// ファイル定義。
#[derive(Debug, Clone, Copy)]
pub struct FileSpec {
    /// ファイル名。
    pub name: &'static str,
    /// 区分。
    pub presence: FilePresence,
    /// フィールド。
    pub fields: &'static [FieldSpec],
}

const fn f(name: &'static str, req: Req, kind: Kind) -> FieldSpec {
    FieldSpec { name, req, kind }
}

use Kind::*;
use Req::{Column, No, Value};

const BOOL01: Kind = Enum(&["0", "1"]);
const BOOL012: Kind = Enum(&["0", "1", "2"]);
const PICKUP: Kind = Enum(&["0", "1", "2", "3"]);

/// GTFS-JP 第4.0版で定義されている主なファイル。
pub const FILES: &[FileSpec] = &[
    FileSpec {
        name: "feed_info.txt",
        presence: FilePresence::Required,
        fields: &[
            f("feed_publisher_name", Value, Text),
            f("feed_publisher_url", Value, Url),
            f("feed_lang", Value, Lang),
            f("default_lang", No, Lang),
            f("feed_start_date", Value, Date),
            f("feed_end_date", Value, Date),
            f("feed_version", Value, Text),
            f("feed_contact_email", No, Email),
            f("feed_contact_url", No, Url),
        ],
    },
    FileSpec {
        name: "agency.txt",
        presence: FilePresence::Required,
        fields: &[
            f("agency_id", Value, Text),
            f("agency_name", Value, Text),
            f("agency_url", Value, Url),
            f("agency_timezone", Value, Timezone),
            f("agency_lang", Value, Lang),
            f("agency_phone", No, Text),
            f("agency_fare_url", No, Url),
            f("agency_email", No, Email),
        ],
    },
    FileSpec {
        name: "stops.txt",
        presence: FilePresence::Required,
        fields: &[
            f("stop_id", Value, Text),
            f("stop_name", No, Text),
            f("stop_lat", No, Lat),
            f("stop_lon", No, Lon),
            f("location_type", Value, Enum(&["0", "1", "2", "3", "4"])),
            f("parent_station", No, Text),
            f("zone_id", No, Text),
            f("stop_url", No, Url),
            f("stop_timezone", No, Timezone),
            f("wheelchair_boarding", No, BOOL012),
            f("platform_code", No, Text),
        ],
    },
    FileSpec {
        name: "routes.txt",
        presence: FilePresence::Required,
        fields: &[
            f("route_id", Value, Text),
            f("agency_id", Value, Text),
            f("route_short_name", No, Text),
            f("route_long_name", No, Text),
            f("route_type", Value, RouteType),
            f("route_url", No, Url),
            f("route_color", No, Color),
            f("route_text_color", No, Color),
            f("route_sort_order", No, NonNegInt),
            f("continuous_pickup", No, PICKUP),
            f("continuous_drop_off", No, PICKUP),
        ],
    },
    FileSpec {
        name: "trips.txt",
        presence: FilePresence::Required,
        fields: &[
            f("route_id", Value, Text),
            f("service_id", Value, Text),
            f("trip_id", Value, Text),
            f("trip_headsign", No, Text),
            f("direction_id", No, BOOL01),
            f("shape_id", No, Text),
            f("wheelchair_accessible", No, BOOL012),
            f("bikes_allowed", No, BOOL012),
        ],
    },
    FileSpec {
        name: "stop_times.txt",
        presence: FilePresence::Required,
        fields: &[
            f("trip_id", Value, Text),
            f("arrival_time", No, Time),
            f("departure_time", No, Time),
            f("stop_id", No, Text),
            f("stop_sequence", Value, NonNegInt),
            f("stop_headsign", No, Text),
            f("pickup_type", No, PICKUP),
            f("drop_off_type", No, PICKUP),
            f("continuous_pickup", No, PICKUP),
            f("continuous_drop_off", No, PICKUP),
            f("shape_dist_traveled", No, NonNegFloat),
            f("timepoint", No, BOOL01),
        ],
    },
    FileSpec {
        name: "calendar.txt",
        presence: FilePresence::Conditional,
        fields: &[
            f("service_id", Value, Text),
            f("monday", Value, BOOL01),
            f("tuesday", Value, BOOL01),
            f("wednesday", Value, BOOL01),
            f("thursday", Value, BOOL01),
            f("friday", Value, BOOL01),
            f("saturday", Value, BOOL01),
            f("sunday", Value, BOOL01),
            f("start_date", Value, Date),
            f("end_date", Value, Date),
        ],
    },
    FileSpec {
        name: "calendar_dates.txt",
        presence: FilePresence::Conditional,
        fields: &[
            f("service_id", Value, Text),
            f("date", Value, Date),
            f("exception_type", Value, Enum(&["1", "2"])),
        ],
    },
    FileSpec {
        name: "fare_attributes.txt",
        presence: FilePresence::Required,
        fields: &[
            f("fare_id", Value, Text),
            f("price", Value, NonNegInt),
            f("currency_type", Value, Currency),
            f("payment_method", Value, BOOL01),
            f("transfers", Column, Enum(&["0", "1", "2"])),
            f("agency_id", No, Text),
            f("transfer_duration", No, NonNegInt),
            f("ic_price", No, NonNegInt),
        ],
    },
    FileSpec {
        name: "fare_rules.txt",
        presence: FilePresence::Conditional,
        fields: &[
            f("fare_id", Value, Text),
            f("route_id", No, Text),
            f("origin_id", No, Text),
            f("destination_id", No, Text),
            f("contains_id", No, Text),
        ],
    },
    FileSpec {
        name: "translations.txt",
        presence: FilePresence::Required,
        fields: &[
            f("table_name", Value, Text),
            f("field_name", Value, Text),
            f("language", Value, Lang),
            f("translation", Value, Text),
            f("record_id", No, Text),
            f("record_sub_id", No, Text),
            f("field_value", No, Text),
        ],
    },
    FileSpec {
        name: "shapes.txt",
        presence: FilePresence::Conditional,
        fields: &[
            f("shape_id", Value, Text),
            f("shape_pt_lat", Value, Lat),
            f("shape_pt_lon", Value, Lon),
            f("shape_pt_sequence", Value, NonNegInt),
            f("shape_dist_traveled", No, NonNegFloat),
        ],
    },
    FileSpec {
        name: "attributions.txt",
        presence: FilePresence::Recommended,
        fields: &[
            f("attribution_id", No, Text),
            f("agency_id", No, Text),
            f("route_id", No, Text),
            f("trip_id", No, Text),
            f("organization_name", Value, Text),
            f("is_producer", No, BOOL01),
            f("is_operator", No, BOOL01),
            f("is_authority", No, BOOL01),
            f("attribution_url", No, Url),
            f("attribution_email", No, Email),
            f("attribution_phone", No, Text),
        ],
    },
    FileSpec {
        name: "transfers.txt",
        presence: FilePresence::Recommended,
        fields: &[
            f("from_stop_id", No, Text),
            f("to_stop_id", No, Text),
            f("from_route_id", No, Text),
            f("to_route_id", No, Text),
            f("from_trip_id", No, Text),
            f("to_trip_id", No, Text),
            f(
                "transfer_type",
                Value,
                Enum(&["0", "1", "2", "3", "4", "5"]),
            ),
            f("min_transfer_time", No, NonNegInt),
        ],
    },
    FileSpec {
        name: "frequencies.txt",
        presence: FilePresence::Optional,
        fields: &[
            f("trip_id", Value, Text),
            f("start_time", Value, Time),
            f("end_time", Value, Time),
            f("headway_secs", Value, PosInt),
            f("exact_times", No, BOOL01),
        ],
    },
    FileSpec {
        name: "levels.txt",
        presence: FilePresence::Conditional,
        fields: &[
            f("level_id", Value, Text),
            f("level_index", Value, Float),
            f("level_name", No, Text),
        ],
    },
    FileSpec {
        name: "pathways.txt",
        presence: FilePresence::Optional,
        fields: &[
            f("pathway_id", Value, Text),
            f("from_stop_id", Value, Text),
            f("to_stop_id", Value, Text),
            f(
                "pathway_mode",
                Value,
                Enum(&["1", "2", "3", "4", "5", "6", "7"]),
            ),
            f("is_bidirectional", Value, BOOL01),
        ],
    },
];

/// 仕様に名前が出てくるが、この検査器が個別のフィールド定義を持たないファイル。
pub const OTHER_KNOWN_FILES: &[&str] = &[
    "location_groups.txt",
    "location_group_stops.txt",
    "locations.geojson",
    "booking_rules.txt",
    "timeframes.txt",
    "rider_categories.txt",
    "fare_media.txt",
    "fare_products.txt",
    "fare_leg_rules.txt",
    "fare_leg_join_rules.txt",
    "fare_transfer_rules.txt",
    "areas.txt",
    "stop_areas.txt",
    "networks.txt",
    "route_networks.txt",
];

/// 第4.0版で本則から外れ「参考」扱いになった旧 JP 拡張ファイル。
pub const LEGACY_JP_FILES: &[&str] = &[
    "agency_jp.txt",
    "office_jp.txt",
    "pattern_jp.txt",
    "routes_jp.txt",
];

/// 第4.0版の本則・参考で定義されている `jp_` で始まるフィールド。
pub const KNOWN_JP_FIELDS: &[(&str, &str)] = &[
    ("routes.txt", "jp_parent_route_id"),
    ("trips.txt", "jp_trip_desc"),
    ("trips.txt", "jp_trip_desc_symbol"),
    ("trips.txt", "jp_pattern_id"),
    ("trips.txt", "jp_office_id"),
];

/// translations.txt の table_name に使える標準のテーブル名。
pub const TRANSLATABLE_TABLES: &[&str] = &[
    "agency",
    "stops",
    "routes",
    "trips",
    "stop_times",
    "pathways",
    "levels",
    "feed_info",
    "attributions",
];

/// ファイル定義を名前で探す。
pub fn file_spec(name: &str) -> Option<&'static FileSpec> {
    FILES.iter().find(|s| s.name == name)
}
