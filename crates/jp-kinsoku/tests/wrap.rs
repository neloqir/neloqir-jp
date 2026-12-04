use jp_kinsoku::{display_width, wrap, wrap_with, Options};

fn widths_ok(lines: &[String], max: usize) -> bool {
    lines.iter().all(|l| display_width(l) <= max)
}

#[test]
fn basic() {
    assert_eq!(
        wrap("あいうえおかきくけこ", 6),
        ["あいう", "えおか", "きくけ", "こ"]
    );
    assert_eq!(wrap("", 10), [""]);
    assert_eq!(
        wrap("一行目\n二行目\r\n\n四", 20),
        ["一行目", "二行目", "", "四"]
    );
}

#[test]
fn line_start_prohibited_moves_previous_char() {
    // 「。」が行頭に来るので、前の「い」と一緒に次の行へ送る
    assert_eq!(
        wrap("吾輩は猫である。名前はまだ無い。", 10),
        ["吾輩は猫で", "ある。名前", "はまだ無", "い。"]
    );
    let l = wrap("あいうえ、かきくけ", 8);
    assert_eq!(l, ["あいう", "え、かき", "くけ"]);
    // 小書きの仮名・長音記号も行頭に置かない
    assert_eq!(wrap("あいうっと", 6), ["あい", "うっと"]);
    assert_eq!(wrap("あいうーと", 6), ["あい", "うーと"]);
}

#[test]
fn closing_after_punct_chain() {
    // 「。」と「」」が続けて行頭に来る場合は、まとめて送る
    let l = wrap("「あいう。」かきく", 8);
    assert_eq!(l, ["「あい", "う。」か", "きく"]);
    assert!(widths_ok(&l, 8));
}

#[test]
fn line_end_prohibited() {
    // 「（」を行末に置かない
    let l = wrap("あいう（えお）かき", 8);
    assert_eq!(l, ["あいう", "（えお）", "かき"]);
}

#[test]
fn hanging_punctuation() {
    let o = Options::new(8).hanging(true);
    // ぶら下げ: 「、」が行末からはみ出してもその行に残す
    assert_eq!(
        wrap_with("あいうえ、かきくけ", &o),
        ["あいうえ、", "かきくけ"]
    );
    // ぶら下げは句読点だけ（閉じ括弧は追い出し）
    assert_eq!(wrap_with("あいうえ」かき", &o), ["あいう", "え」かき"]);
}

#[test]
fn inseparable_dashes_and_leaders() {
    // 2つ続きのリーダー・ダッシュは分けない（行頭には置ける）
    assert_eq!(wrap("あいう……え", 8), ["あいう", "……え"]);
    assert_eq!(wrap("あいう——え", 8), ["あいう", "——え"]);
    assert_eq!(wrap("あい……うえ", 8), ["あい……", "うえ"]);
}

#[test]
fn words_and_numbers() {
    // 英単語・数字は分けない、空白で折り返して行頭の空白は捨てる
    let l = wrap("Rustで書いた abc-def ライブラリ 12345 円", 12);
    assert!(widths_ok(&l, 12), "{l:?}");
    assert!(
        l.iter().all(|x| !x.starts_with(' ') && !x.ends_with(' ')),
        "{l:?}"
    );
    assert!(l.iter().any(|x| x.contains("abc-def")));
    assert!(l.iter().any(|x| x.contains("12345")));
    assert_eq!(wrap("hello world foo", 11), ["hello world", "foo"]);
    // 1行に収まらない単語は分ける
    let l = wrap("abcdefghijklmnop", 5);
    assert_eq!(l, ["abcde", "fghij", "klmno", "p"]);
    // 単語を分けない設定を外す
    assert_eq!(
        wrap_with("hello world", &Options::new(4).keep_words(false)),
        ["hell", "o wo", "rld"]
    );
}

#[test]
fn half_width_katakana_and_combining() {
    // 半角カナの小書き・長音、濁点の結合（ｶﾞ は2文字で幅2）
    let l = wrap("ｱｲｳｴｵｯｶﾞｷ", 6);
    assert!(widths_ok(&l, 6), "{l:?}");
    assert!(!l[1].starts_with('ｯ'), "{l:?}");
    // 結合文字（か + 半濁点）を分けない
    let l = wrap("かかか\u{309A}か", 4);
    assert_eq!(l, ["かか", "か\u{309A}か"]);
}

#[test]
fn never_exceeds_width_on_mixed_text() {
    let text = "国税庁の法人番号（13桁）は「法人番号公表サイト」で検索できます。Web-API もあります……便利です！（2024年4月時点）";
    for w in 4..=40 {
        for hanging in [false, true] {
            let o = Options::new(w).hanging(hanging);
            let l = wrap_with(text, &o);
            let limit = if hanging { w + 2 } else { w };
            assert!(widths_ok(&l, limit), "w={w} hanging={hanging} {l:?}");
            assert_eq!(
                l.concat().replace(' ', ""),
                text.replace(' ', ""),
                "文字が失われない w={w}"
            );
            for line in &l[1..] {
                let c = line.chars().next().unwrap();
                if w >= 8 {
                    assert!(!"。、」）！".contains(c), "行頭禁則 w={w} {l:?}");
                }
            }
        }
    }
}
