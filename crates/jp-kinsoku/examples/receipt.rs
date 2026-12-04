//! レシート（幅 32 = 全角 16 文字）に合わせて折り返す例。
//!
//! cargo run -p jp-kinsoku --example receipt

use jp_kinsoku::{wrap_with, Options};

fn main() {
    let text = "ご来店ありがとうございます。返品・交換はレシートをお持ちのうえ、購入日から14日以内（未開封に限ります）にお申し出ください。";
    for hanging in [false, true] {
        println!("--- ぶら下げ{} ---", if hanging { "あり" } else { "なし" });
        for line in wrap_with(text, &Options::new(32).hanging(hanging)) {
            println!("|{line}");
        }
    }
}
