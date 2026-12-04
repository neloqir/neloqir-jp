//! 実際の API で法人番号とインボイス登録番号を調べる。
//!
//! NTA_APP_ID=xxxxxxxxxxxxx cargo run -p nta-webapi --example lookup -- 7000012050002

use nta_webapi::{houjin, invoice};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app_id = std::env::var("NTA_APP_ID")
        .map_err(|_| "環境変数 NTA_APP_ID にアプリケーション ID を設定してください")?;
    let number = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "7000012050002".into());

    let r = houjin::Client::new(&app_id).by_numbers(&[&number], false)?;
    for c in &r.corporations {
        println!(
            "法人番号 {} {}（{}）{}",
            c.corporate_number,
            c.name,
            c.kind_name(),
            c.address()
        );
    }
    let t = format!("T{number}");
    let r = invoice::Client::new(&app_id).by_numbers(&[&t], false)?;
    match r.announcement.first() {
        Some(a) => println!(
            "登録番号 {} 登録日 {} 有効: {}",
            a.registrated_number,
            a.registration_date,
            a.is_registered()
        ),
        None => println!("登録番号 {t} は見つかりませんでした"),
    }
    Ok(())
}
