//! # jisx0213
//!
//! JIS X 0213:2004 の文字コード **Shift_JIS-2004**・**EUC-JIS-2004**・**ISO-2022-JP-2004** の
//! 符号化・復号を行います。依存クレートはありません。
//!
//! [`encoding_rs`](https://crates.io/crates/encoding_rs) が扱う Shift_JIS（CP932）・EUC-JP・ISO-2022-JP は
//! JIS X 0208 までのため、第3・第4水準漢字（`𠀋` `𡈽` `俱` など）や、
//! 1つの文字が2つの符号位置になる仮名（`か゚` など）を含む文書は正しく扱えません。
//!
//! 対応表は CPython の `shift_jis_2004`・`euc_jis_2004`・`iso2022_jp_2004` から生成し、
//! すべての符号位置とすべてのバイト列について CPython と同じ結果になることを確かめています。
//!
//! ```
//! use jisx0213::Encoding;
//!
//! let bytes = Encoding::ShiftJis2004.encode_strict("𠀋か゚").unwrap();
//! assert_eq!(bytes, [0x87, 0xA0, 0x82, 0xF5]);
//! assert_eq!(Encoding::ShiftJis2004.decode_strict(&bytes).unwrap(), "𠀋か゚");
//!
//! assert_eq!(jisx0213::men_ku_ten("𠀋"), Some((1, 14, 2)));
//! ```

#![forbid(unsafe_code)]

use std::fmt;

mod tables;
use tables::{CELLS, ENCODE, JIS0208, PAIRS};

/// 文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    /// Shift_JIS-2004。1 バイトの 0x5C は `¥`、0x7E は `‾`（JIS X 0201 ラテン文字）。
    ShiftJis2004,
    /// EUC-JIS-2004。1 バイトは ASCII。
    EucJis2004,
    /// ISO-2022-JP-2004（7 ビット、エスケープシーケンスで切り替え）。半角カナは扱いません。
    Iso2022Jp2004,
}

/// 復号できないバイト列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    /// 問題のあるバイト列の位置。
    pub position: usize,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid byte sequence at {}", self.position)
    }
}

impl std::error::Error for DecodeError {}

/// 符号化できない文字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError {
    /// 文字。
    pub character: char,
    /// 文字列の中の位置（バイト）。
    pub position: usize,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot encode {:?} (U+{:04X}) at {}",
            self.character, self.character as u32, self.position
        )
    }
}

impl std::error::Error for EncodeError {}

const fn cell_index(plane: u8, row: u8, col: u8) -> usize {
    (plane as usize - 1) * 8836 + (row as usize - 1) * 94 + (col as usize - 1)
}

fn cell_of_index(i: usize) -> (u8, u8, u8) {
    (
        (i / 8836 + 1) as u8,
        ((i % 8836) / 94 + 1) as u8,
        (i % 94 + 1) as u8,
    )
}

/// JIS X 0213 の第2面で使われている区（それ以外の区は EUC-JIS-2004 の復号でだけ JIS X 0212 として読む）。
fn is_x0213_plane2_row(row: u8) -> bool {
    matches!(row, 1 | 3 | 4 | 5 | 8 | 12..=15 | 78..=94)
}

fn in_jis0208(idx: usize) -> bool {
    JIS0208[idx / 8] & (1 << (idx % 8)) != 0
}

/// 面区点の文字（1つまたは2つの符号位置）を `out` に書き足す。未定義なら false。
fn push_cell(out: &mut String, plane: u8, row: u8, col: u8) -> bool {
    if !(1..=94).contains(&row) || !(1..=94).contains(&col) {
        return false;
    }
    let v = CELLS[cell_index(plane, row, col)];
    if v == 0 {
        return false;
    }
    if v & 0x8000_0000 != 0 {
        let (a, b, _) = PAIRS[(v & 0xFFFF) as usize];
        out.push(char::from_u32(a).expect("valid"));
        out.push(char::from_u32(b).expect("valid"));
    } else {
        out.push(char::from_u32(v).expect("valid"));
    }
    true
}

/// 文字（`s` の先頭）を面区点の添字にする。(添字, 使った文字数)
fn lookup(c: char, next: Option<char>) -> Option<(usize, usize)> {
    if let Some(n) = next {
        if let Some(p) = PAIRS.iter().find(|p| p.0 == c as u32 && p.1 == n as u32) {
            return Some((p.2 as usize, 2));
        }
    }
    ENCODE
        .binary_search_by_key(&(c as u32), |e| e.0)
        .ok()
        .map(|i| (ENCODE[i].1 as usize, 1))
}

/// 文字（1文字、または `か゚` のような2つの符号位置の並び）の JIS X 0213 の面区点。
pub fn men_ku_ten(s: &str) -> Option<(u8, u8, u8)> {
    let mut it = s.chars();
    let c = it.next()?;
    let next = it.next();
    let (i, used) = lookup(c, next)?;
    if s.chars().count() != used {
        return None;
    }
    Some(cell_of_index(i))
}

/// 面区点の文字。
pub fn from_men_ku_ten(plane: u8, row: u8, col: u8) -> Option<String> {
    if !(1..=2).contains(&plane) {
        return None;
    }
    let mut s = String::new();
    push_cell(&mut s, plane, row, col).then_some(s)
}

// ---- Shift_JIS-2004 ----

/// 第2面の区 → (第1バイト, 奇数区側なら 0・偶数区側なら 1)
fn sjis_plane2_lead(row: u8) -> Option<(u8, u8)> {
    Some(match row {
        1 => (0xF0, 0),
        8 => (0xF0, 1),
        3 => (0xF1, 0),
        4 => (0xF1, 1),
        5 => (0xF2, 0),
        12 => (0xF2, 1),
        13 => (0xF3, 0),
        14 => (0xF3, 1),
        15 => (0xF4, 0),
        78..=94 => (0xF4 + (row - 77) / 2, if row % 2 == 0 { 1 } else { 0 }),
        _ => return None,
    })
}

fn sjis_encode_cell(plane: u8, row: u8, col: u8) -> Option<[u8; 2]> {
    let (lead, half) = if plane == 1 {
        let lead = if row <= 62 {
            0x81 + (row - 1) / 2
        } else {
            0xE0 + (row - 63) / 2
        };
        (lead, (row - 1) % 2)
    } else {
        sjis_plane2_lead(row)?
    };
    let trail = if half == 0 {
        col + 0x3F + if col >= 64 { 1 } else { 0 }
    } else {
        col + 0x9E
    };
    Some([lead, trail])
}

fn sjis_decode_pair(lead: u8, trail: u8) -> Option<(u8, u8, u8)> {
    let (half, col) = match trail {
        0x40..=0x7E => (0, trail - 0x3F),
        0x80..=0x9E => (0, trail - 0x40),
        0x9F..=0xFC => (1, trail - 0x9E),
        _ => return None,
    };
    match lead {
        0x81..=0x9F => Some((1, (lead - 0x81) * 2 + 1 + half, col)),
        0xE0..=0xEF => Some((1, (lead - 0xE0) * 2 + 63 + half, col)),
        0xF0..=0xFC => {
            let row = match (lead, half) {
                (0xF0, 0) => 1,
                (0xF0, 1) => 8,
                (0xF1, 0) => 3,
                (0xF1, 1) => 4,
                (0xF2, 0) => 5,
                (0xF2, 1) => 12,
                (0xF3, 0) => 13,
                (0xF3, 1) => 14,
                (0xF4, 0) => 15,
                _ => (lead - 0xF4) * 2 + 77 + half,
            };
            Some((2, row, col))
        }
        _ => None,
    }
}

// ---- 共通の処理 ----

impl Encoding {
    /// 名前（`Shift_JIS-2004` など）から選びます。大文字・小文字と `-`・`_` の違いは無視します。
    pub fn for_label(label: &str) -> Option<Self> {
        let l: String = label
            .chars()
            .filter(|c| *c != '-' && *c != '_')
            .collect::<String>()
            .to_ascii_lowercase();
        match l.as_str() {
            "shiftjis2004" | "sjis2004" | "shiftjisx0213" => Some(Self::ShiftJis2004),
            "eucjis2004" | "eucjisx0213" => Some(Self::EucJis2004),
            "iso2022jp2004" => Some(Self::Iso2022Jp2004),
            _ => None,
        }
    }

    /// 名前。
    pub fn name(self) -> &'static str {
        match self {
            Self::ShiftJis2004 => "Shift_JIS-2004",
            Self::EucJis2004 => "EUC-JIS-2004",
            Self::Iso2022Jp2004 => "ISO-2022-JP-2004",
        }
    }

    /// 復号します。復号できないバイト列は U+FFFD にし、そのとき 2 つ目の値が true になります。
    pub fn decode(self, bytes: &[u8]) -> (String, bool) {
        let mut out = String::with_capacity(bytes.len());
        let had_errors = self.decode_into(bytes, &mut out, true).is_err();
        (out, had_errors)
    }

    /// 復号します。復号できないバイト列があればエラーにします。
    pub fn decode_strict(self, bytes: &[u8]) -> Result<String, DecodeError> {
        let mut out = String::with_capacity(bytes.len());
        self.decode_into(bytes, &mut out, false)?;
        Ok(out)
    }

    /// 符号化します。符号化できない文字は `?` にし、そのとき 2 つ目の値が true になります。
    pub fn encode(self, s: &str) -> (Vec<u8>, bool) {
        let mut out = Vec::with_capacity(s.len());
        let had_errors = self.encode_into(s, &mut out, Some(b'?')).is_err();
        (out, had_errors)
    }

    /// 符号化します。符号化できない文字があればエラーにします。
    pub fn encode_strict(self, s: &str) -> Result<Vec<u8>, EncodeError> {
        let mut out = Vec::with_capacity(s.len());
        self.encode_into(s, &mut out, None)?;
        Ok(out)
    }

    /// 文字列がこの文字コードですべて表せるか。
    pub fn can_encode(self, s: &str) -> bool {
        self.encode_into(s, &mut Vec::new(), None).is_ok()
    }

    fn decode_into(self, b: &[u8], out: &mut String, lossy: bool) -> Result<(), DecodeError> {
        let mut first_err: Option<DecodeError> = None;
        let mut fail = |out: &mut String, pos: usize| -> Result<(), DecodeError> {
            if lossy {
                out.push('\u{FFFD}');
                first_err.get_or_insert(DecodeError { position: pos });
                Ok(())
            } else {
                Err(DecodeError { position: pos })
            }
        };
        let mut i = 0;
        match self {
            Self::ShiftJis2004 => {
                while i < b.len() {
                    let c = b[i];
                    match c {
                        0x5C => out.push('¥'),
                        0x7E => out.push('‾'),
                        0x00..=0x7F => out.push(c as char),
                        0xA1..=0xDF => {
                            out.push(char::from_u32(0xFF61 + (c - 0xA1) as u32).expect("valid"))
                        }
                        0x81..=0x9F | 0xE0..=0xFC => {
                            let ok = b
                                .get(i + 1)
                                .and_then(|&t| sjis_decode_pair(c, t))
                                .is_some_and(|(p, r, col)| {
                                    // 1 バイトの 0x5C・0x7E が ¥・‾ のため、\ と ~ は全角の位置で表す（CPython と同じ）
                                    match (p, r, col) {
                                        (1, 1, 32) => {
                                            out.push('\\');
                                            true
                                        }
                                        (1, 2, 18) => {
                                            out.push('~');
                                            true
                                        }
                                        _ => push_cell(out, p, r, col),
                                    }
                                });
                            if ok {
                                i += 2;
                                continue;
                            }
                            fail(out, i)?;
                        }
                        _ => fail(out, i)?,
                    }
                    i += 1;
                }
            }
            Self::EucJis2004 => {
                while i < b.len() {
                    let c = b[i];
                    match c {
                        0x00..=0x7F => out.push(c as char),
                        0x8E => match b.get(i + 1) {
                            Some(&k @ 0xA1..=0xDF) => {
                                out.push(
                                    char::from_u32(0xFF61 + (k - 0xA1) as u32).expect("valid"),
                                );
                                i += 2;
                                continue;
                            }
                            _ => fail(out, i)?,
                        },
                        0x8F => {
                            let ok = matches!((b.get(i + 1), b.get(i + 2)), (Some(&r @ 0xA1..=0xFE), Some(&col @ 0xA1..=0xFE))
                                if push_cell(out, 2, r - 0xA0, col - 0xA0));
                            if ok {
                                i += 3;
                                continue;
                            }
                            fail(out, i)?;
                        }
                        0xA1..=0xFE => {
                            let ok = matches!(b.get(i + 1), Some(&col @ 0xA1..=0xFE) if push_cell(out, 1, c - 0xA0, col - 0xA0));
                            if ok {
                                i += 2;
                                continue;
                            }
                            fail(out, i)?;
                        }
                        _ => fail(out, i)?,
                    }
                    i += 1;
                }
            }
            Self::Iso2022Jp2004 => {
                #[derive(Clone, Copy, PartialEq)]
                enum G0 {
                    Ascii,
                    Roman,
                    Jis0208,
                    Plane1,
                    Plane2,
                }
                let mut g0 = G0::Ascii;
                while i < b.len() {
                    let c = b[i];
                    if c == 0x1B {
                        let rest = &b[i + 1..];
                        let set = [
                            (&b"(B"[..], G0::Ascii),
                            (b"(J", G0::Roman),
                            (b"$@", G0::Jis0208),
                            (b"$B", G0::Jis0208),
                            (b"$(O", G0::Plane1),
                            (b"$(Q", G0::Plane1),
                            (b"$(P", G0::Plane2),
                        ]
                        .into_iter()
                        .find(|(seq, _)| rest.starts_with(seq));
                        match set {
                            Some((seq, g)) => {
                                g0 = g;
                                i += 1 + seq.len();
                            }
                            None => {
                                fail(out, i)?;
                                i += 1;
                            }
                        }
                        continue;
                    }
                    if c >= 0x80 {
                        fail(out, i)?;
                        i += 1;
                        continue;
                    }
                    match g0 {
                        G0::Ascii => out.push(c as char),
                        G0::Roman => out.push(match c {
                            0x5C => '¥',
                            0x7E => '‾',
                            _ => c as char,
                        }),
                        G0::Jis0208 | G0::Plane1 | G0::Plane2 if c == b'\n' || c == b'\r' => {
                            out.push(c as char)
                        }
                        G0::Jis0208 | G0::Plane1 | G0::Plane2 => {
                            let plane = if g0 == G0::Plane2 { 2 } else { 1 };
                            let ok = matches!(b.get(i + 1), Some(&col @ 0x21..=0x7E)
                            if (0x21..=0x7E).contains(&c)
                                && (g0 != G0::Plane2 || is_x0213_plane2_row(c - 0x20))
                                && (g0 != G0::Jis0208 || in_jis0208(cell_index(1, c - 0x20, col - 0x20)))
                                && if plane == 1 && c == 0x22 && col == 0x32 {
                                    out.push('~'); // 1-2-18（CPython と同じ）
                                    true
                                } else {
                                    push_cell(out, plane, c - 0x20, col - 0x20)
                                });
                            if ok {
                                i += 2;
                                continue;
                            }
                            fail(out, i)?;
                        }
                    }
                    i += 1;
                }
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn encode_into(
        self,
        s: &str,
        out: &mut Vec<u8>,
        replacement: Option<u8>,
    ) -> Result<(), EncodeError> {
        let chars: Vec<(usize, char)> = s.char_indices().collect();
        let mut first_err: Option<EncodeError> = None;
        // ISO-2022-JP-2004 の現在の文字集合（0: ASCII, 1: JIS X 0208, 2: 第1面, 3: 第2面）
        let mut g0 = 0u8;
        let mut i = 0;
        while i < chars.len() {
            let (pos, c) = chars[i];
            let next = chars.get(i + 1).map(|x| x.1);
            let mut used = 1;
            let ok = match self {
                Self::ShiftJis2004 => match c as u32 {
                    0x5C => {
                        out.extend_from_slice(&[0x81, 0x5F]);
                        true
                    }
                    0x7E => {
                        out.extend_from_slice(&[0x81, 0xB0]);
                        true
                    }
                    0x00..=0x7F => {
                        out.push(c as u8);
                        true
                    }
                    0xA5 => {
                        out.push(0x5C);
                        true
                    }
                    0x203E => {
                        out.push(0x7E);
                        true
                    }
                    0xFF61..=0xFF9F => {
                        out.push((c as u32 - 0xFF61 + 0xA1) as u8);
                        true
                    }
                    // 全角の ＼ ～ の位置は \ ~ に使うため表せない（CPython と同じ）
                    0xFF3C | 0xFF5E => false,
                    _ => match lookup(c, next).and_then(|(idx, u)| {
                        let (p, r, col) = cell_of_index(idx);
                        sjis_encode_cell(p, r, col).map(|b| (b, u))
                    }) {
                        Some((b, u)) => {
                            out.extend_from_slice(&b);
                            used = u;
                            true
                        }
                        None => false,
                    },
                },
                Self::EucJis2004 => match c as u32 {
                    0x00..=0x7F => {
                        out.push(c as u8);
                        true
                    }
                    0xFF61..=0xFF9F => {
                        out.extend_from_slice(&[0x8E, (c as u32 - 0xFF61 + 0xA1) as u8]);
                        true
                    }
                    _ => match lookup(c, next) {
                        Some((idx, u)) => {
                            let (p, r, col) = cell_of_index(idx);
                            if p == 2 {
                                out.push(0x8F);
                            }
                            out.extend_from_slice(&[r + 0xA0, col + 0xA0]);
                            used = u;
                            true
                        }
                        None => false,
                    },
                },
                Self::Iso2022Jp2004 => {
                    let mut switch = |out: &mut Vec<u8>, to: u8| {
                        if g0 != to {
                            out.extend_from_slice(match to {
                                0 => b"\x1b(B",
                                1 => b"\x1b$B",
                                2 => b"\x1b$(Q",
                                _ => b"\x1b$(P",
                            });
                            g0 = to;
                        }
                    };
                    if (c as u32) < 0x80 {
                        switch(out, 0);
                        out.push(c as u8);
                        true
                    } else if c == '\u{FF5E}' {
                        false // 1-2-18 は ~ として扱う（CPython と同じ）
                    } else {
                        match lookup(c, next).filter(|(idx, _)| {
                            let (p, r, _) = cell_of_index(*idx);
                            p == 1 || is_x0213_plane2_row(r)
                        }) {
                            Some((idx, u)) => {
                                let (p, r, col) = cell_of_index(idx);
                                let set = if p == 2 {
                                    3
                                } else if in_jis0208(idx) {
                                    1
                                } else {
                                    2
                                };
                                switch(out, set);
                                out.extend_from_slice(&[r + 0x20, col + 0x20]);
                                used = u;
                                true
                            }
                            None => false,
                        }
                    }
                }
            };
            if !ok {
                let err = EncodeError {
                    character: c,
                    position: pos,
                };
                match replacement {
                    Some(r) => {
                        if self == Self::Iso2022Jp2004 && g0 != 0 {
                            out.extend_from_slice(b"\x1b(B");
                            g0 = 0;
                        }
                        out.push(r);
                        first_err.get_or_insert(err);
                    }
                    None => return Err(err),
                }
            }
            i += used;
        }
        if self == Self::Iso2022Jp2004 && g0 != 0 {
            out.extend_from_slice(b"\x1b(B");
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sjis_cell_mapping_is_bijective() {
        for plane in 1..=2u8 {
            for row in 1..=94u8 {
                for col in 1..=94u8 {
                    if let Some([l, t]) = sjis_encode_cell(plane, row, col) {
                        assert_eq!(sjis_decode_pair(l, t), Some((plane, row, col)));
                    }
                }
            }
        }
    }
}
