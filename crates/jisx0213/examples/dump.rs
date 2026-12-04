//! scripts/verify_against_python.py から使う：全符号位置の符号化結果・全バイト列の復号結果を書き出す。
use jisx0213::Encoding;
use std::io::{BufWriter, Write};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let mut w = BufWriter::new(std::io::stdout().lock());
    let encs = [
        Encoding::ShiftJis2004,
        Encoding::EucJis2004,
        Encoding::Iso2022Jp2004,
    ];
    match mode.as_str() {
        "encode" => {
            for cp in 0..0x110000u32 {
                let Some(c) = char::from_u32(cp) else {
                    continue;
                };
                let s = c.to_string();
                let cols: Vec<String> = encs
                    .iter()
                    .map(|e| e.encode_strict(&s).map(|b| hex(&b)).unwrap_or("-".into()))
                    .collect();
                writeln!(w, "{cp:x}\t{}", cols.join("\t")).unwrap();
            }
        }
        "decode" => {
            // 標準入力の各行: <符号名> <16進のバイト列>
            let stdin = std::io::stdin();
            let mut line = String::new();
            while {
                line.clear();
                std::io::BufRead::read_line(&mut stdin.lock(), &mut line).unwrap() > 0
            } {
                let mut it = line.split_whitespace();
                let (Some(name), Some(h)) = (it.next(), it.next()) else {
                    continue;
                };
                let e = Encoding::for_label(name).unwrap();
                let bytes: Vec<u8> = (0..h.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                    .collect();
                match e.decode_strict(&bytes) {
                    Ok(s) => writeln!(
                        w,
                        "{}",
                        s.chars()
                            .map(|c| format!("{:x}", c as u32))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                    .unwrap(),
                    Err(_) => writeln!(w, "-").unwrap(),
                }
            }
        }
        "encode-lines" => {
            // 標準入力の各行: <符号名> <UTF-8 の16進>
            let stdin = std::io::stdin();
            let mut line = String::new();
            while {
                line.clear();
                std::io::BufRead::read_line(&mut stdin.lock(), &mut line).unwrap() > 0
            } {
                let mut it = line.split_whitespace();
                let (Some(name), Some(h)) = (it.next(), it.next()) else {
                    continue;
                };
                let e = Encoding::for_label(name).unwrap();
                let bytes: Vec<u8> = (0..h.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                    .collect();
                let s = String::from_utf8(bytes).unwrap();
                writeln!(
                    w,
                    "{}",
                    e.encode_strict(&s).map(|b| hex(&b)).unwrap_or("-".into())
                )
                .unwrap();
            }
        }
        _ => eprintln!("encode | decode | encode-lines"),
    }
}
