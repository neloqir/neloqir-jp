//! # gtfs-jp-validator
//!
//! GTFS-JP（公共交通運行情報標準データ仕様 第4.0版、2026年3月 国土交通省）に
//! 沿っているかを検査するライブラリと CLI です。
//!
//! 一般的な GTFS の検査に加えて、第4.0版で国内向けに定められた点を検査します。
//!
//! - 必須ファイル（`feed_info.txt`・`fare_attributes.txt`・`translations.txt` など）
//! - 停留所名の読み仮名（`translations.txt` の `ja-Hrkt`）が必須であること
//! - 旧 JP 拡張（`agency_jp.txt` など）が「参考」扱いになったこと、
//!   独自ファイル・フィールドに `jp` を付けないこと
//! - Shift_JIS で保存されたファイルの検出
//! - 緯度経度の取り違え、日本の範囲外の座標
//!
//! ```
//! use gtfs_jp_validator::{validate, Feed, Options};
//!
//! let feed = Feed::from_files([
//!     ("agency.txt".to_string(), b"agency_id,agency_name\n1,X\n".to_vec()),
//! ]);
//! let report = validate(&feed, &Options::default());
//! assert!(!report.is_valid());
//! assert!(report.has("missing_required_file"));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod feed;
mod notice;
pub mod spec;
mod validate;

pub use feed::{Feed, Row, Table};
pub use notice::{Notice, Report, Severity, Summary, MAX_NOTICES_PER_CODE};
pub use validate::{validate, Options};

use std::path::Path;

/// ディレクトリまたは zip を読み込んで検査します。
pub fn validate_path(path: &Path, options: &Options) -> std::io::Result<Report> {
    let feed = Feed::load(path)?;
    Ok(validate(&feed, options))
}
