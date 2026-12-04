//! 検査結果（通知）とレポート。

use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

/// 通知の重大度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    /// 参考情報。仕様違反ではない。
    Info,
    /// 推奨事項に沿っていない、または問題の可能性がある。
    Warning,
    /// 仕様違反。経路検索などで正しく使えない可能性が高い。
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Info => "INFO",
            Severity::Warning => "WARNING",
            Severity::Error => "ERROR",
        })
    }
}

/// 1件の検査結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// 機械可読なコード（例: `missing_required_file`）。
    pub code: &'static str,
    /// 重大度。
    pub severity: Severity,
    /// 対象ファイル（例: `stops.txt`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// 対象の行番号（ヘッダー行を1行目とする、1始まり）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// 対象のフィールド名。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// 説明（日本語）。
    pub message: String,
}

impl Notice {
    /// 新しい通知。
    pub fn new(code: &'static str, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            code,
            severity,
            file: None,
            line: None,
            field: None,
            message: message.into(),
        }
    }

    /// 対象ファイルを設定。
    pub fn file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// 対象行を設定。
    pub fn line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// 対象フィールドを設定。
    pub fn field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.severity, self.code)?;
        match (&self.file, self.line, &self.field) {
            (Some(file), Some(line), Some(field)) => write!(f, " ({file}:{line} {field})")?,
            (Some(file), Some(line), None) => write!(f, " ({file}:{line})")?,
            (Some(file), None, Some(field)) => write!(f, " ({file} {field})")?,
            (Some(file), None, None) => write!(f, " ({file})")?,
            _ => {}
        }
        write!(f, ": {}", self.message)
    }
}

/// 1つのコードにつき保存する通知の上限（件数自体はすべて数える）。
pub const MAX_NOTICES_PER_CODE: usize = 100;

/// 検査レポート。
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    /// 検査に使った仕様。
    pub spec: &'static str,
    /// 保存された通知（コードごとに最大 [`MAX_NOTICES_PER_CODE`] 件）。
    pub notices: Vec<Notice>,
    /// コードごとの総件数。
    pub counts: BTreeMap<&'static str, usize>,
    /// 重大度ごとの総件数。
    pub summary: Summary,
    /// 読み込んだファイルと行数。
    pub files: BTreeMap<String, usize>,
}

/// 重大度ごとの件数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// エラー数。
    pub errors: usize,
    /// 警告数。
    pub warnings: usize,
    /// 参考情報の数。
    pub infos: usize,
}

impl Report {
    pub(crate) fn push(&mut self, notice: Notice) {
        let count = self.counts.entry(notice.code).or_insert(0);
        *count += 1;
        match notice.severity {
            Severity::Error => self.summary.errors += 1,
            Severity::Warning => self.summary.warnings += 1,
            Severity::Info => self.summary.infos += 1,
        }
        if *count <= MAX_NOTICES_PER_CODE {
            self.notices.push(notice);
        }
    }

    /// エラーが1件もないか。
    pub fn is_valid(&self) -> bool {
        self.summary.errors == 0
    }

    /// 指定コードの総件数。
    pub fn count(&self, code: &str) -> usize {
        self.counts.get(code).copied().unwrap_or(0)
    }

    /// 指定コードの通知があるか。
    pub fn has(&self, code: &str) -> bool {
        self.count(code) > 0
    }

    /// 重大度の高い順に並べ替える。
    pub(crate) fn sort(&mut self) {
        self.notices.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.file.cmp(&b.file))
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.code.cmp(b.code))
        });
    }

    /// 人が読むためのテキスト形式。
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "仕様: {}", self.spec);
        let _ = writeln!(
            out,
            "結果: エラー {} 件 / 警告 {} 件 / 参考 {} 件",
            self.summary.errors, self.summary.warnings, self.summary.infos
        );
        if !self.files.is_empty() {
            let files: Vec<String> = self
                .files
                .iter()
                .map(|(f, n)| format!("{f}({n})"))
                .collect();
            let _ = writeln!(out, "ファイル: {}", files.join(", "));
        }
        out.push('\n');
        for n in &self.notices {
            let _ = writeln!(out, "{n}");
        }
        let truncated: Vec<_> = self
            .counts
            .iter()
            .filter(|(_, c)| **c > MAX_NOTICES_PER_CODE)
            .collect();
        if !truncated.is_empty() {
            out.push('\n');
            for (code, c) in truncated {
                let _ = writeln!(
                    out,
                    "※ {code} は {c} 件中 {MAX_NOTICES_PER_CODE} 件だけ表示しています"
                );
            }
        }
        out
    }

    /// JSON 形式。
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}
