//! フィードの読み込み（ディレクトリ・zip）。

use crate::notice::{Notice, Severity};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

/// CSV の1行。
#[derive(Debug, Clone)]
pub struct Row {
    /// ファイル内の行番号（ヘッダーが1行目）。
    pub line: usize,
    /// 値（前後の空白は除去済み）。
    pub values: Vec<String>,
}

/// 1つの CSV ファイル。
#[derive(Debug, Clone)]
pub struct Table {
    /// ファイル名（例: `stops.txt`）。
    pub name: String,
    /// ヘッダー。
    pub headers: Vec<String>,
    /// データ行。
    pub rows: Vec<Row>,
    index: HashMap<String, usize>,
}

impl Table {
    pub(crate) fn new(name: String, headers: Vec<String>, rows: Vec<Row>) -> Self {
        let index = headers
            .iter()
            .enumerate()
            .map(|(i, h)| (h.clone(), i))
            .collect();
        Self {
            name,
            headers,
            rows,
            index,
        }
    }

    /// 列があるか。
    pub fn has_column(&self, field: &str) -> bool {
        self.index.contains_key(field)
    }

    /// 値を取得（列がない・空文字の場合は `None`）。
    pub fn get<'a>(&self, row: &'a Row, field: &str) -> Option<&'a str> {
        let i = *self.index.get(field)?;
        row.values
            .get(i)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }
}

/// 読み込んだフィード。
#[derive(Debug, Clone, Default)]
pub struct Feed {
    /// ファイル名 → 表。
    pub tables: BTreeMap<String, Table>,
    /// `.txt` 以外のファイル名（`locations.geojson` など）。
    pub other_files: Vec<String>,
    /// 読み込み時に見つかった問題。
    pub load_notices: Vec<Notice>,
}

impl Feed {
    /// 表を取得。
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.get(name)
    }

    /// ファイルがあるか（`.txt` 以外も含む）。
    pub fn has_file(&self, name: &str) -> bool {
        self.tables.contains_key(name) || self.other_files.iter().any(|f| f == name)
    }

    /// ディレクトリまたは zip ファイルから読み込みます。
    pub fn load(path: &Path) -> io::Result<Self> {
        if path.is_dir() {
            Self::load_dir(path)
        } else {
            Self::load_zip(fs::File::open(path)?)
        }
    }

    /// ディレクトリから読み込みます。
    pub fn load_dir(dir: &Path) -> io::Result<Self> {
        let mut files = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                files.push((name, fs::read(entry.path())?));
            }
        }
        Ok(Self::from_files(files))
    }

    /// zip から読み込みます。
    pub fn load_zip<R: Read + io::Seek>(reader: R) -> io::Result<Self> {
        let mut archive = zip::ZipArchive::new(reader).map_err(io::Error::other)?;
        let mut files = Vec::new();
        let mut nested = Vec::new();
        for i in 0..archive.len() {
            let mut f = archive.by_index(i).map_err(io::Error::other)?;
            if f.is_dir() {
                continue;
            }
            let full = f.name().to_string();
            // macOS の圧縮で入るメタデータは無視
            if full.starts_with("__MACOSX/") || full.ends_with(".DS_Store") {
                continue;
            }
            let name = full.rsplit('/').next().unwrap_or(&full).to_string();
            if full.contains('/') {
                nested.push(full.clone());
            }
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            files.push((name, buf));
        }
        let mut feed = Self::from_files(files);
        if !nested.is_empty() {
            feed.load_notices.push(Notice::new(
                "files_in_subfolder",
                Severity::Warning,
                format!(
                    "zip の中でフォルダに入っているファイルがあります（例: {}）。GTFS のファイルは zip の直下に置く必要があります",
                    nested[0]
                ),
            ));
        }
        Ok(feed)
    }

    /// (ファイル名, 内容) の組から作ります。テストなどで使えます。
    pub fn from_files(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let mut feed = Feed::default();
        for (name, bytes) in files {
            if !name.ends_with(".txt") {
                feed.other_files.push(name);
                continue;
            }
            match parse_csv(&name, &bytes) {
                Ok((table, mut notices)) => {
                    feed.load_notices.append(&mut notices);
                    feed.tables.insert(name, table);
                }
                Err(notice) => feed.load_notices.push(notice),
            }
        }
        feed.other_files.sort();
        feed
    }
}

fn parse_csv(name: &str, bytes: &[u8]) -> Result<(Table, Vec<Notice>), Notice> {
    let mut notices = Vec::new();
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => {
            let hint = if looks_like_shift_jis(bytes) {
                "Shift_JIS で保存されている可能性があります。UTF-8 で保存し直してください"
            } else {
                "UTF-8 で保存し直してください"
            };
            return Err(Notice::new(
                "invalid_utf8",
                Severity::Error,
                format!(
                    "UTF-8 として読めません（{} バイト目付近）。{hint}",
                    e.valid_up_to()
                ),
            )
            .file(name));
        }
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(text.as_bytes());

    let headers: Vec<String> = match reader.headers() {
        Ok(h) => h.iter().map(|s| s.trim().to_string()).collect(),
        Err(e) => {
            return Err(Notice::new("csv_parse_error", Severity::Error, e.to_string()).file(name))
        }
    };
    if headers.iter().all(String::is_empty) {
        return Err(
            Notice::new("empty_file", Severity::Error, "ヘッダー行がありません").file(name),
        );
    }

    let mut seen = HashMap::new();
    for h in &headers {
        if h.is_empty() {
            notices.push(
                Notice::new(
                    "empty_column_name",
                    Severity::Error,
                    "名前のない列があります",
                )
                .file(name),
            );
        } else if seen.insert(h.clone(), ()).is_some() {
            notices.push(
                Notice::new(
                    "duplicate_column",
                    Severity::Error,
                    format!("列名 {h} が重複しています"),
                )
                .file(name)
                .field(h.clone()),
            );
        }
    }

    // csv クレートの line() は環境によってずれるため、バイト位置から行番号を数える。
    // position().byte() はレコード直前の改行を指すことがあるので、その位置までを含めて数える。
    let raw = text.as_bytes();
    let mut counted_upto = 0usize;
    let mut newlines = 0usize;
    let mut line_of = |byte: usize| {
        let end = (byte + 1).min(raw.len());
        if end > counted_upto {
            newlines += raw[counted_upto..end]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
            counted_upto = end;
        }
        newlines + 1
    };

    let mut rows = Vec::new();
    for record in reader.records() {
        match record {
            Ok(rec) => {
                let line = rec
                    .position()
                    .map(|p| line_of(p.byte() as usize))
                    .unwrap_or(0);
                if rec.iter().all(|v| v.trim().is_empty()) {
                    continue;
                }
                if rec.len() != headers.len() {
                    notices.push(
                        Notice::new(
                            "wrong_column_count",
                            Severity::Error,
                            format!(
                                "列数がヘッダー（{}）と違います（{}）",
                                headers.len(),
                                rec.len()
                            ),
                        )
                        .file(name)
                        .line(line),
                    );
                }
                rows.push(Row {
                    line,
                    values: rec.iter().map(|v| v.trim().to_string()).collect(),
                });
            }
            Err(e) => {
                notices.push(
                    Notice::new("csv_parse_error", Severity::Error, e.to_string()).file(name),
                );
            }
        }
    }

    Ok((Table::new(name.to_string(), headers, rows), notices))
}

/// Shift_JIS らしいバイト列か（2バイト文字の先頭バイトと後続バイトの範囲で判定）。
fn looks_like_shift_jis(bytes: &[u8]) -> bool {
    let mut i = 0;
    let mut pairs = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
            continue;
        }
        let lead = (0x81..=0x9F).contains(&b) || (0xE0..=0xFC).contains(&b);
        if lead && i + 1 < bytes.len() {
            let t = bytes[i + 1];
            if (0x40..=0x7E).contains(&t) || (0x80..=0xFC).contains(&t) {
                pairs += 1;
                i += 2;
                continue;
            }
        }
        if (0xA1..=0xDF).contains(&b) {
            // 半角カナ
            i += 1;
            continue;
        }
        return false;
    }
    pairs > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_and_crlf() {
        let feed = Feed::from_files([(
            "agency.txt".to_string(),
            "\u{feff}agency_id,agency_name\r\n1, ネロキ交通 \r\n"
                .as_bytes()
                .to_vec(),
        )]);
        let t = feed.table("agency.txt").unwrap();
        assert_eq!(t.headers, vec!["agency_id", "agency_name"]);
        assert_eq!(t.get(&t.rows[0], "agency_name"), Some("ネロキ交通"));
        assert_eq!(t.rows[0].line, 2);
        assert!(feed.load_notices.is_empty());
    }

    #[test]
    fn shift_jis_detected() {
        // "停留所" を Shift_JIS で
        let mut bytes = b"stop_id,stop_name\n1,".to_vec();
        bytes.extend_from_slice(&[0x92, 0xE2, 0x97, 0xAF, 0x8F, 0x8A]);
        let feed = Feed::from_files([("stops.txt".to_string(), bytes)]);
        assert_eq!(feed.load_notices[0].code, "invalid_utf8");
        assert!(feed.load_notices[0].message.contains("Shift_JIS"));
    }
}
