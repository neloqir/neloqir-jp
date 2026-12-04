//! # jp-corporate-number
//!
//! 法人番号（13桁）と、インボイス制度の登録番号（`T` + 13桁）を
//! 検証・正規化するための、依存のない小さなライブラリです。
//!
//! Validate and normalize Japanese corporate numbers (法人番号) and
//! qualified-invoice registration numbers (適格請求書発行事業者登録番号).
//!
//! - チェックデジットは国税庁「チェックデジットの計算」に従います。
//! - 全角数字・ハイフン・空白・小文字の `t` などを含む入力も受け付けます。
//! - `no_std` で動きます（`std` feature は既定で有効）。
//!
//! ```
//! use jp_corporate_number::{CorporateNumber, InvoiceNumber};
//!
//! // 国税庁の計算例: 基礎番号 700110005901 → チェックデジット 8
//! let n: CorporateNumber = "8700110005901".parse().unwrap();
//! assert_eq!(n.check_digit(), 8);
//!
//! // 全角・ハイフン混じりでも正規化される
//! let n = CorporateNumber::parse("８７００‐１１０‐００５９０１").unwrap();
//! assert_eq!(n.as_str(), "8700110005901");
//!
//! // 基礎番号12桁から法人番号を作る
//! let n = CorporateNumber::from_base("700110005901").unwrap();
//! assert_eq!(n.to_string(), "8700110005901");
//!
//! // インボイス登録番号
//! let inv = InvoiceNumber::parse("T8700110005901").unwrap();
//! assert!(inv.check_digit_matches());
//! assert_eq!(inv.to_string(), "T8700110005901");
//! ```
//!
//! ## インボイス登録番号のチェックデジットについて
//!
//! 法人の登録番号は「`T` + 法人番号」なので、チェックデジットが必ず一致します。
//! 個人事業者などの登録番号は国税庁が別に割り当てる13桁で、同じ計算式が
//! 当てはまるかは公式に明示されていません。そのため [`InvoiceNumber::parse`]
//! は形式だけを検証し、チェックデジットの検証は
//! [`InvoiceNumber::check_digit_matches`] / [`InvoiceNumber::parse_strict`]
//! として分けています。

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use core::fmt;
use core::str::FromStr;

/// 法人番号の桁数。
pub const CORPORATE_NUMBER_LEN: usize = 13;
/// 基礎番号（チェックデジットを除く部分）の桁数。
pub const BASE_LEN: usize = 12;

/// 解析・検証のエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// 入力が空（区切り文字だけの場合も含む）。
    Empty,
    /// 数字の桁数が違う。
    InvalidLength {
        /// 期待した桁数。
        expected: usize,
        /// 実際の桁数。
        found: usize,
    },
    /// 数字・区切り文字以外の文字が含まれている。
    InvalidChar {
        /// 問題の文字。
        ch: char,
        /// 入力中の文字位置（0始まり、char単位）。
        position: usize,
    },
    /// インボイス登録番号の先頭に `T` がない。
    MissingPrefix,
    /// 法人番号に `T` が付いている、または `T` が先頭以外にある。
    UnexpectedPrefix,
    /// チェックデジットが一致しない。
    CheckDigitMismatch {
        /// 計算上正しいチェックデジット。
        expected: u8,
        /// 入力されたチェックデジット。
        found: u8,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Empty => f.write_str("input is empty"),
            Error::InvalidLength { expected, found } => {
                write!(f, "expected {expected} digits, found {found}")
            }
            Error::InvalidChar { ch, position } => {
                write!(f, "invalid character {ch:?} at position {position}")
            }
            Error::MissingPrefix => f.write_str("invoice registration number must start with 'T'"),
            Error::UnexpectedPrefix => f.write_str("unexpected 'T' prefix"),
            Error::CheckDigitMismatch { expected, found } => {
                write!(
                    f,
                    "check digit mismatch: expected {expected}, found {found}"
                )
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

/// 基礎番号12桁（各要素 0..=9）からチェックデジットを計算します。
///
/// 計算式（国税庁）: `9 - (Σ Pn × Qn mod 9)`。
/// `Pn` は最下位から n 桁目の数字、`Qn` は n が奇数なら 1、偶数なら 2。
///
/// ```
/// assert_eq!(jp_corporate_number::check_digit_of(&[7,0,0,1,1,0,0,0,5,9,0,1]), 8);
/// ```
///
/// # Panics
/// 要素に 10 以上の値があると debug ビルドでパニックします。
pub fn check_digit_of(base: &[u8; BASE_LEN]) -> u8 {
    let mut sum: u32 = 0;
    for (i, &d) in base.iter().rev().enumerate() {
        debug_assert!(d <= 9, "digit out of range");
        let n = i + 1; // 最下位から n 桁目
        let q = if n % 2 == 1 { 1 } else { 2 };
        sum += u32::from(d) * q;
    }
    (9 - (sum % 9)) as u8
}

/// 文字列の基礎番号12桁からチェックデジットを計算します（正規化あり）。
///
/// ```
/// assert_eq!(jp_corporate_number::compute_check_digit("7001-1000-5901"), Ok(8));
/// ```
pub fn compute_check_digit(base: &str) -> Result<u8, Error> {
    let (digits, len, prefix) = normalize::<BASE_LEN>(base)?;
    if prefix {
        return Err(Error::UnexpectedPrefix);
    }
    if len != BASE_LEN {
        return Err(Error::InvalidLength {
            expected: BASE_LEN,
            found: len,
        });
    }
    Ok(check_digit_of(&digits))
}

/// 入力を正規化して数字列（値 0..=9）に変換する。
///
/// 戻り値: (数字配列, 実際の桁数, 先頭に T があったか)。
/// 桁数が N を超えた場合も数え続け、`InvalidLength` を返せるようにする。
fn normalize<const N: usize>(input: &str) -> Result<([u8; N], usize, bool), Error> {
    let mut out = [0u8; N];
    let mut len = 0usize;
    let mut prefix = false;
    let mut seen_any = false;

    for (position, ch) in input.chars().enumerate() {
        if is_separator(ch) {
            continue;
        }
        if matches!(ch, 'T' | 't' | 'Ｔ' | 'ｔ') {
            if seen_any || prefix {
                return Err(Error::UnexpectedPrefix);
            }
            prefix = true;
            continue;
        }
        let d = match ch {
            '0'..='9' => ch as u32 - '0' as u32,
            '０'..='９' => ch as u32 - '０' as u32,
            _ => return Err(Error::InvalidChar { ch, position }),
        };
        seen_any = true;
        if len < N {
            out[len] = d as u8;
        }
        len += 1;
    }

    if len == 0 {
        return Err(Error::Empty);
    }
    Ok((out, len, prefix))
}

/// 区切りとして無視する文字（空白・各種ハイフン）。
fn is_separator(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\u{3000}' // 全角スペース
            | '\t'
            | '-'
            | '\u{2010}' // ‐ HYPHEN
            | '\u{2011}' // ‑ NON-BREAKING HYPHEN
            | '\u{2012}' // ‒ FIGURE DASH
            | '\u{2013}' // – EN DASH
            | '\u{2014}' // — EM DASH
            | '\u{2212}' // − MINUS SIGN
            | '\u{FF0D}' // － 全角ハイフンマイナス
            | '\u{30FC}' // ー 長音（ハイフン代わりの誤入力）
    )
}

fn to_ascii(digits: &[u8; CORPORATE_NUMBER_LEN]) -> [u8; CORPORATE_NUMBER_LEN] {
    let mut ascii = [0u8; CORPORATE_NUMBER_LEN];
    for (a, d) in ascii.iter_mut().zip(digits) {
        *a = b'0' + d;
    }
    ascii
}

fn split_base(digits: &[u8; CORPORATE_NUMBER_LEN]) -> [u8; BASE_LEN] {
    let mut base = [0u8; BASE_LEN];
    base.copy_from_slice(&digits[1..]);
    base
}

/// 検証済みの法人番号（13桁）。
///
/// 先頭1桁がチェックデジット、残り12桁が基礎番号です。
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CorporateNumber {
    ascii: [u8; CORPORATE_NUMBER_LEN],
}

impl CorporateNumber {
    /// 文字列を正規化し、桁数とチェックデジットを検証して法人番号を作ります。
    pub fn parse(input: &str) -> Result<Self, Error> {
        let (digits, len, prefix) = normalize::<CORPORATE_NUMBER_LEN>(input)?;
        if prefix {
            return Err(Error::UnexpectedPrefix);
        }
        if len != CORPORATE_NUMBER_LEN {
            return Err(Error::InvalidLength {
                expected: CORPORATE_NUMBER_LEN,
                found: len,
            });
        }
        let expected = check_digit_of(&split_base(&digits));
        if digits[0] != expected {
            return Err(Error::CheckDigitMismatch {
                expected,
                found: digits[0],
            });
        }
        Ok(Self {
            ascii: to_ascii(&digits),
        })
    }

    /// 基礎番号12桁から、チェックデジットを付けた法人番号を作ります。
    pub fn from_base(base: &str) -> Result<Self, Error> {
        let (base_digits, len, prefix) = normalize::<BASE_LEN>(base)?;
        if prefix {
            return Err(Error::UnexpectedPrefix);
        }
        if len != BASE_LEN {
            return Err(Error::InvalidLength {
                expected: BASE_LEN,
                found: len,
            });
        }
        let mut digits = [0u8; CORPORATE_NUMBER_LEN];
        digits[0] = check_digit_of(&base_digits);
        digits[1..].copy_from_slice(&base_digits);
        Ok(Self {
            ascii: to_ascii(&digits),
        })
    }

    /// 文字列が有効な法人番号かどうか。
    pub fn is_valid(input: &str) -> bool {
        Self::parse(input).is_ok()
    }

    /// 13桁の数字（ASCII）。
    pub fn as_str(&self) -> &str {
        // ascii は常に b'0'..=b'9' なので UTF-8 として正しい
        core::str::from_utf8(&self.ascii).unwrap_or_default()
    }

    /// チェックデジット（先頭1桁）。
    pub fn check_digit(&self) -> u8 {
        self.ascii[0] - b'0'
    }

    /// 基礎番号（末尾12桁）。
    pub fn base(&self) -> &str {
        &self.as_str()[1..]
    }

    /// 対応するインボイス登録番号（`T` + 法人番号）。
    ///
    /// 法人がインボイス発行事業者に登録している場合の番号の形です。
    /// 登録しているかどうかはこの値からは分かりません。
    pub fn to_invoice_number(&self) -> InvoiceNumber {
        InvoiceNumber { ascii: self.ascii }
    }

    /// 4桁区切りの表示（例: `8 7001 1000 5901`）。
    #[cfg(feature = "std")]
    pub fn to_spaced(&self) -> String {
        let s = self.as_str();
        format!("{} {} {} {}", &s[0..1], &s[1..5], &s[5..9], &s[9..13])
    }
}

impl fmt::Display for CorporateNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for CorporateNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CorporateNumber({})", self.as_str())
    }
}

impl FromStr for CorporateNumber {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// インボイス制度の登録番号（`T` + 13桁）。
///
/// [`InvoiceNumber::parse`] は形式（`T` と13桁の数字）だけを検証します。
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InvoiceNumber {
    ascii: [u8; CORPORATE_NUMBER_LEN],
}

impl InvoiceNumber {
    /// `T` + 13桁の形式を検証して登録番号を作ります（チェックデジットは見ない）。
    pub fn parse(input: &str) -> Result<Self, Error> {
        let (digits, len, prefix) = normalize::<CORPORATE_NUMBER_LEN>(input)?;
        if !prefix {
            return Err(Error::MissingPrefix);
        }
        if len != CORPORATE_NUMBER_LEN {
            return Err(Error::InvalidLength {
                expected: CORPORATE_NUMBER_LEN,
                found: len,
            });
        }
        Ok(Self {
            ascii: to_ascii(&digits),
        })
    }

    /// `T` が省略された13桁も受け付けます（帳票の読み取りなど向け）。
    pub fn parse_lenient(input: &str) -> Result<Self, Error> {
        let (digits, len, _prefix) = normalize::<CORPORATE_NUMBER_LEN>(input)?;
        if len != CORPORATE_NUMBER_LEN {
            return Err(Error::InvalidLength {
                expected: CORPORATE_NUMBER_LEN,
                found: len,
            });
        }
        Ok(Self {
            ascii: to_ascii(&digits),
        })
    }

    /// 形式に加えて、法人番号と同じ計算式でチェックデジットも検証します。
    ///
    /// 法人の登録番号であれば必ず通ります。個人事業者の番号に使う場合は
    /// クレートの説明にある注意点を確認してください。
    pub fn parse_strict(input: &str) -> Result<Self, Error> {
        let n = Self::parse(input)?;
        n.validate_check_digit()?;
        Ok(n)
    }

    /// 数字部分13桁。
    pub fn digits(&self) -> &str {
        core::str::from_utf8(&self.ascii).unwrap_or_default()
    }

    /// 法人番号と同じ計算式でチェックデジットが一致するか。
    pub fn check_digit_matches(&self) -> bool {
        self.validate_check_digit().is_ok()
    }

    /// チェックデジットを検証し、不一致なら期待値付きのエラーを返します。
    pub fn validate_check_digit(&self) -> Result<(), Error> {
        let mut digits = [0u8; CORPORATE_NUMBER_LEN];
        for (d, a) in digits.iter_mut().zip(&self.ascii) {
            *d = a - b'0';
        }
        let expected = check_digit_of(&split_base(&digits));
        if digits[0] == expected {
            Ok(())
        } else {
            Err(Error::CheckDigitMismatch {
                expected,
                found: digits[0],
            })
        }
    }

    /// 数字部分を法人番号として解釈します。チェックデジットが合わなければ `None`。
    ///
    /// `Some` が返っても、その番号が法人のものだとは限りません。
    pub fn to_corporate_number(&self) -> Option<CorporateNumber> {
        CorporateNumber::parse(self.digits()).ok()
    }
}

impl fmt::Display for InvoiceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "T{}", self.digits())
    }
}

impl fmt::Debug for InvoiceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InvoiceNumber(T{})", self.digits())
    }
}

impl FromStr for InvoiceNumber {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[cfg(feature = "serde")]
mod serde_impl {
    use super::{CorporateNumber, InvoiceNumber};
    use core::fmt;
    use serde::de::{self, Visitor};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    impl Serialize for CorporateNumber {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_str(self.as_str())
        }
    }

    impl Serialize for InvoiceNumber {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.collect_str(self)
        }
    }

    struct CorpVisitor;
    impl Visitor<'_> for CorpVisitor {
        type Value = CorporateNumber;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a 13-digit Japanese corporate number")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            CorporateNumber::parse(v).map_err(E::custom)
        }
    }

    struct InvVisitor;
    impl Visitor<'_> for InvVisitor {
        type Value = InvoiceNumber;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an invoice registration number like T1234567890123")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            InvoiceNumber::parse(v).map_err(E::custom)
        }
    }

    impl<'de> Deserialize<'de> for CorporateNumber {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_str(CorpVisitor)
        }
    }

    impl<'de> Deserialize<'de> for InvoiceNumber {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_str(InvVisitor)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nta_example() {
        // 国税庁「チェックデジットの計算」の例: 700110005901 → 8
        assert_eq!(check_digit_of(&[7, 0, 0, 1, 1, 0, 0, 0, 5, 9, 0, 1]), 8);
        assert_eq!(compute_check_digit("700110005901"), Ok(8));
    }

    #[test]
    fn check_digit_range_is_1_to_9() {
        // 9 - (x mod 9) は常に 1..=9（0 にはならない）
        for seed in 0u64..2000 {
            let mut base = [0u8; BASE_LEN];
            let mut x = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            for d in base.iter_mut() {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                *d = ((x >> 33) % 10) as u8;
            }
            let c = check_digit_of(&base);
            assert!((1..=9).contains(&c));
        }
    }

    #[test]
    fn parse_valid_and_normalized() {
        let n = CorporateNumber::parse("8700110005901").unwrap();
        assert_eq!(n.as_str(), "8700110005901");
        assert_eq!(n.base(), "700110005901");
        assert_eq!(n.check_digit(), 8);
        assert_eq!(
            CorporateNumber::parse("８７００１１０００５９０１").unwrap(),
            n
        );
        assert_eq!(CorporateNumber::parse(" 8-7001-1000-5901 ").unwrap(), n);
        assert_eq!(CorporateNumber::parse("8　7001　1000　5901").unwrap(), n);
        assert_eq!(n.to_spaced(), "8 7001 1000 5901");
    }

    #[test]
    fn parse_errors() {
        assert_eq!(CorporateNumber::parse(""), Err(Error::Empty));
        assert_eq!(CorporateNumber::parse(" - "), Err(Error::Empty));
        assert_eq!(
            CorporateNumber::parse("870011000590"),
            Err(Error::InvalidLength {
                expected: 13,
                found: 12
            })
        );
        assert_eq!(
            CorporateNumber::parse("87001100059012"),
            Err(Error::InvalidLength {
                expected: 13,
                found: 14
            })
        );
        assert_eq!(
            CorporateNumber::parse("1700110005901"),
            Err(Error::CheckDigitMismatch {
                expected: 8,
                found: 1
            })
        );
        assert_eq!(
            CorporateNumber::parse("87001100059a1"),
            Err(Error::InvalidChar {
                ch: 'a',
                position: 11
            })
        );
        assert_eq!(
            CorporateNumber::parse("T8700110005901"),
            Err(Error::UnexpectedPrefix)
        );
    }

    #[test]
    fn from_base_roundtrip() {
        let n = CorporateNumber::from_base("7001 1000 5901").unwrap();
        assert_eq!(n.to_string(), "8700110005901");
        assert_eq!(CorporateNumber::parse(n.as_str()).unwrap(), n);
    }

    #[test]
    fn invoice_number() {
        let inv = InvoiceNumber::parse("T8700110005901").unwrap();
        assert_eq!(inv.to_string(), "T8700110005901");
        assert_eq!(inv.digits(), "8700110005901");
        assert!(inv.check_digit_matches());
        assert_eq!(inv.to_corporate_number().unwrap().as_str(), "8700110005901");

        // 小文字・全角 T・区切り
        assert_eq!(InvoiceNumber::parse("t8700-1100-05901").unwrap(), inv);
        assert_eq!(
            InvoiceNumber::parse("Ｔ８７００１１０００５９０１").unwrap(),
            inv
        );

        // T なし
        assert_eq!(
            InvoiceNumber::parse("8700110005901"),
            Err(Error::MissingPrefix)
        );
        assert_eq!(InvoiceNumber::parse_lenient("8700110005901").unwrap(), inv);

        // T が途中
        assert_eq!(
            InvoiceNumber::parse("87T00110005901"),
            Err(Error::UnexpectedPrefix)
        );
        assert_eq!(
            InvoiceNumber::parse("TT8700110005901"),
            Err(Error::UnexpectedPrefix)
        );

        // 形式は正しいがチェックデジット不一致
        let odd = InvoiceNumber::parse("T1700110005901").unwrap();
        assert!(!odd.check_digit_matches());
        assert!(odd.to_corporate_number().is_none());
        assert_eq!(
            InvoiceNumber::parse_strict("T1700110005901"),
            Err(Error::CheckDigitMismatch {
                expected: 8,
                found: 1
            })
        );
    }

    #[test]
    fn corporate_to_invoice() {
        let n = CorporateNumber::parse("8700110005901").unwrap();
        assert_eq!(n.to_invoice_number().to_string(), "T8700110005901");
    }
}
