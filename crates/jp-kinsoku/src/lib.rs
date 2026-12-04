//! # jp-kinsoku
//!
//! 日本語の文章を、表示幅（全角 = 2、半角 = 1）に合わせて折り返します。
//! 折り返すときに JIS X 4051 にならった禁則処理をします。
//!
//! - **行頭禁則**: 閉じ括弧・句読点・小書きの仮名・長音記号などを行の先頭に置かない
//! - **行末禁則**: 開き括弧などを行の末尾に置かない
//! - **分離禁止**: 「——」「……」のような2つ続きの記号、英単語・数字の並びを途中で分けない
//! - **ぶら下げ**（任意）: 行末からはみ出す句読点を、その行に残す
//!
//! 禁則に当たるときは、前の文字を次の行に送ります（追い出し）。
//!
//! ```
//! use jp_kinsoku::wrap;
//!
//! // 幅 10（全角 5 文字）
//! assert_eq!(wrap("吾輩は猫である。名前はまだ無い。", 10), ["吾輩は猫で", "ある。名前", "はまだ無", "い。"]);
//! ```
//!
//! レシートや帳票（等幅）、端末への表示、PDF・画像への文字の配置などに使えます。

use unicode_width::UnicodeWidthChar;

/// 行頭に置かない文字（JIS X 4051 の終わり括弧類・句読点類・中点類・区切り約物・分離禁止文字の一部・
/// 繰返し記号・長音記号・小書きの仮名、および対応する半角・ASCII の記号）。
pub const NO_START: &str = concat!(
    "）〕］｝〉》」』】〙〗〟’”｠»",
    "、。，．・：；？！‼⁇⁈⁉",
    "ゝゞヽヾ々〻ー゠–〜～",
    "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ",
    "｡｣､･ｰｧｨｩｪｫｬｭｮｯ",
    ")]}>,.:;!?%°′″℃",
);

/// 行末に置かない文字（始め括弧類と、数字の前に付く記号）。
pub const NO_END: &str = concat!("（〔［｛〈《「『【〘〖〝‘“｟«", "｢", "([{<", "¥$£€#＃￥＄");

/// 2つ続くと分けない記号（ダッシュ・リーダー）。
pub const INSEPARABLE: &str = "—―…‥";

/// 句読点（ぶら下げの対象）。
pub const HANGING: &str = "、。，．､｡,.";

/// 折り返しの設定。
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// 1行の表示幅（全角 = 2、半角 = 1）。
    pub width: usize,
    /// ぶら下げ組み: 行末からはみ出す句読点を、その行に残す（はみ出しは句読点1つ分まで）。
    pub hanging: bool,
    /// 英単語・数字の並びを途中で分けない（1行に収まらない長さのときは分けます）。
    pub keep_words: bool,
    /// 東アジアの文字幅が「あいまい」な文字（○・①・ギリシャ文字など）を全角として数える。
    pub ambiguous_wide: bool,
}

impl Options {
    /// 幅を指定した既定の設定（ぶら下げなし、単語を分けない、あいまいな文字は全角）。
    pub fn new(width: usize) -> Self {
        Self {
            width,
            hanging: false,
            keep_words: true,
            ambiguous_wide: true,
        }
    }

    /// ぶら下げ組みにします。
    pub fn hanging(mut self, yes: bool) -> Self {
        self.hanging = yes;
        self
    }

    /// 英単語・数字の並びを分けないか。
    pub fn keep_words(mut self, yes: bool) -> Self {
        self.keep_words = yes;
        self
    }

    /// あいまいな文字を全角として数えるか。
    pub fn ambiguous_wide(mut self, yes: bool) -> Self {
        self.ambiguous_wide = yes;
        self
    }
}

/// 文字の表示幅（制御文字は 0）。
pub fn char_width(c: char, ambiguous_wide: bool) -> usize {
    if ambiguous_wide {
        c.width_cjk().unwrap_or(0)
    } else {
        c.width().unwrap_or(0)
    }
}

/// 文字列の表示幅（あいまいな文字は全角）。
pub fn display_width(s: &str) -> usize {
    s.chars().map(|c| char_width(c, true)).sum()
}

/// 折り返しの単位（結合文字や異体字セレクタを含む1文字、または分けない英単語）。
#[derive(Debug, Clone)]
struct Unit<'a> {
    text: &'a str,
    width: usize,
    first: char,
    last: char,
    space: bool,
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '\'' | '_' | '-' | '\u{2019}')
        || ('０'..='９').contains(&c)
        || c.is_alphabetic() && (c as u32) < 0x2E80 && !is_cjk_symbol(c)
}

fn is_cjk_symbol(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x303F | 0xFF00..=0xFFEF)
}

/// 結合して1文字として扱う文字（結合文字・異体字セレクタ・半濁点など）。
fn is_extend(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x20D0..=0x20FF | 0x3099..=0x309A | 0xFE00..=0xFE0F
        | 0xE0100..=0xE01EF | 0x200D | 0xFF9E..=0xFF9F | 0x1F3FB..=0x1F3FF)
}

fn units<'a>(s: &'a str, o: &Options) -> Vec<Unit<'a>> {
    let mut out: Vec<Unit<'a>> = Vec::new();
    let idx: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    while i < idx.len() {
        let (start, c) = idx[i];
        let mut j = i + 1;
        if o.keep_words && is_word_char(c) {
            while j < idx.len() && (is_word_char(idx[j].1) || is_extend(idx[j].1)) {
                j += 1;
            }
        }
        // 後ろに続く結合文字・ZWJ でつながる絵文字
        while j < idx.len() && (is_extend(idx[j].1) || (idx[j - 1].1 == '\u{200D}')) {
            j += 1;
        }
        let end = idx.get(j).map(|x| x.0).unwrap_or(s.len());
        let text = &s[start..end];
        let width = if text.contains('\u{200D}') {
            // ZWJ でつないだ絵文字は1文字分
            char_width(c, o.ambiguous_wide).max(2)
        } else {
            text.chars()
                .map(|ch| char_width(ch, o.ambiguous_wide))
                .sum()
        };
        let last = text.chars().rev().find(|ch| !is_extend(*ch)).unwrap_or(c);
        out.push(Unit {
            text,
            width,
            first: c,
            last,
            space: c == ' ' || c == '\t',
        });
        i = j;
    }
    out
}

/// 単位 `i - 1` と `i` の間で折り返してよいか。
fn can_break(u: &[Unit], i: usize) -> bool {
    let (a, b) = (&u[i - 1], &u[i]);
    if b.space {
        return false; // 空白は前の行の末尾に付けて、折り返しで捨てる
    }
    if a.space {
        return true;
    }
    if NO_START.contains(b.first) || NO_END.contains(a.last) {
        return false;
    }
    if INSEPARABLE.contains(a.last) && INSEPARABLE.contains(b.first) {
        return false;
    }
    true
}

/// 文章を折り返します（設定は [`Options::new`] の既定）。
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    wrap_with(text, &Options::new(width))
}

/// 設定を指定して文章を折り返します。改行（`\n`・`\r\n`）はそのまま段落の区切りになります。
pub fn wrap_with(text: &str, o: &Options) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let para = para.strip_suffix('\r').unwrap_or(para);
        wrap_paragraph(para, o, &mut lines);
    }
    lines
}

fn wrap_paragraph(para: &str, o: &Options, lines: &mut Vec<String>) {
    let width = o.width.max(2);
    let u = units(para, o);
    if u.is_empty() {
        lines.push(String::new());
        return;
    }
    let mut start = 0;
    while start < u.len() {
        // 行頭の空白は捨てる（段落の最初は残す）
        if start > 0 {
            while start < u.len() && u[start].space {
                start += 1;
            }
            if start >= u.len() {
                break;
            }
        }
        // 幅に収まる最後の位置
        let mut w = 0;
        let mut fit = start;
        while fit < u.len() {
            let uw = if u[fit].space { 0 } else { u[fit].width };
            if w + uw > width && !(u[fit].space) {
                break;
            }
            w += u[fit].width;
            fit += 1;
        }
        if fit >= u.len() {
            lines.push(join(&u[start..]));
            break;
        }
        // ぶら下げ: はみ出す句読点を1つだけこの行に残す
        if o.hanging && HANGING.contains(u[fit].first) && fit > start {
            let end = fit + 1;
            if end >= u.len() || can_break(&u, end) {
                lines.push(join(&u[start..end]));
                start = end;
                continue;
            }
        }
        if fit == start {
            // 最初の単位だけで幅を超える
            if o.keep_words && u[start].text.chars().count() > 1 {
                // 長い単語: 文字ごとに分けて入れ直す
                let o2 = Options {
                    keep_words: false,
                    ..o.clone()
                };
                let mut sub = Vec::new();
                wrap_paragraph(&join(&u[start..]), &o2, &mut sub);
                lines.extend(sub);
                return;
            }
            lines.push(join(&u[start..start + 1]));
            start += 1;
            continue;
        }
        // 追い出し: 折り返してよい位置まで戻る
        let mut brk = fit;
        while brk > start + 1 && !can_break(&u, brk) {
            brk -= 1;
        }
        if !can_break(&u, brk) {
            // 禁則を守ると置ける文字がない（禁則文字の連続など）。幅で分ける
            brk = fit;
        }
        lines.push(join(&u[start..brk]));
        start = brk;
    }
}

fn join(u: &[Unit]) -> String {
    let mut s: String = u.iter().map(|x| x.text).collect();
    while s.ends_with(' ') || s.ends_with('\t') {
        s.pop();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        assert_eq!(display_width("あいう"), 6);
        assert_eq!(display_width("abc"), 3);
        assert_eq!(display_width("ｱｲｳ"), 3);
        assert_eq!(display_width("①"), 2);
        assert_eq!(char_width('①', false), 1);
    }
}
