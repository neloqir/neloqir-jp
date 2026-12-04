use chrono::NaiveDate;
use gtfs_jp_validator::{validate_path, Options};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
使い方: gtfs-jp-validate [オプション] <GTFS の zip またはディレクトリ>

オプション:
  --json             結果を JSON で出力する
  --as-of YYYYMMDD   有効期限の判定に使う日付（既定: 今日）
  --english          英語訳がない停留所名も報告する
  -h, --help         このヘルプを表示する

終了コード: 0 = エラーなし, 1 = エラーあり, 2 = 実行できなかった";

fn main() -> ExitCode {
    let mut json = false;
    let mut path: Option<PathBuf> = None;
    let mut options = Options::default();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--english" => options.report_missing_english = true,
            "--as-of" => {
                let Some(v) = args.next() else {
                    eprintln!("--as-of には日付が必要です");
                    return ExitCode::from(2);
                };
                match NaiveDate::parse_from_str(&v, "%Y%m%d") {
                    Ok(d) => options.as_of = Some(d),
                    Err(_) => {
                        eprintln!("日付の形式が正しくありません: {v}（例: 20261203）");
                        return ExitCode::from(2);
                    }
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            s if s.starts_with('-') => {
                eprintln!("不明なオプション: {s}\n\n{USAGE}");
                return ExitCode::from(2);
            }
            _ => path = Some(PathBuf::from(arg)),
        }
    }

    let Some(path) = path else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    match validate_path(&path, &options) {
        Ok(report) => {
            if json {
                println!("{}", report.to_json());
            } else {
                print!("{}", report.to_text());
            }
            if report.is_valid() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("{}: 読み込めませんでした: {e}", path.display());
            ExitCode::from(2)
        }
    }
}
