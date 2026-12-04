use jisx0213::{from_men_ku_ten, men_ku_ten, Encoding};

const SJIS: Encoding = Encoding::ShiftJis2004;
const EUC: Encoding = Encoding::EucJis2004;
const ISO: Encoding = Encoding::Iso2022Jp2004;

#[test]
fn third_and_fourth_level_kanji() {
    // 第3水準（第1面）と第4水準（第2面の 𠂉）
    let s = "𠀋俱𡈽𠂉";
    for e in [SJIS, EUC, ISO] {
        let b = e.encode_strict(s).unwrap();
        assert_eq!(e.decode_strict(&b).unwrap(), s, "{}", e.name());
    }
    assert_eq!(
        EUC.encode_strict("𠂉").unwrap(),
        [0x8F, 0xA1, 0xA1],
        "第2面は 0x8F で始まる"
    );
    assert_eq!(men_ku_ten("𠂉"), Some((2, 1, 1)));
    assert_eq!(men_ku_ten("𡈽"), Some((1, 15, 34)));
    assert_eq!(men_ku_ten("𠀋"), Some((1, 14, 2)));
    assert_eq!(from_men_ku_ten(1, 14, 2).as_deref(), Some("𠀋"));
}

#[test]
fn combining_sequences_are_one_character() {
    // 「か゚」は2つの符号位置で、JIS X 0213 では1文字
    assert_eq!(SJIS.encode_strict("か゚").unwrap(), [0x82, 0xF5]);
    assert_eq!(EUC.encode_strict("か゚").unwrap(), [0xA4, 0xF7]);
    assert_eq!(men_ku_ten("か゚"), Some((1, 4, 87)));
    // 半濁点が付かない「か」は別の文字
    assert_eq!(SJIS.encode_strict("か").unwrap(), [0x82, 0xA9]);
}

#[test]
fn single_byte_rules() {
    assert_eq!(SJIS.decode_strict(b"\x5c\x7e").unwrap(), "¥‾");
    assert_eq!(EUC.decode_strict(b"\x5c\x7e").unwrap(), "\\~");
    assert_eq!(SJIS.encode_strict("\\~").unwrap(), [0x81, 0x5F, 0x81, 0xB0]);
    assert_eq!(SJIS.encode_strict("ｱｲ").unwrap(), [0xB1, 0xB2]);
    assert_eq!(EUC.encode_strict("ｱ").unwrap(), [0x8E, 0xB1]);
    assert!(
        ISO.encode_strict("ｱ").is_err(),
        "ISO-2022-JP-2004 は半角カナを扱わない"
    );
}

#[test]
fn iso2022_escapes() {
    let b = ISO.encode_strict("A漢字𠀋B").unwrap();
    assert_eq!(b, b"A\x1b$B4A;z\x1b$(Q.\"\x1b(BB");
    assert_eq!(ISO.decode_strict(&b).unwrap(), "A漢字𠀋B");
    // CPython が受け付けない古い指示も読む
    assert_eq!(ISO.decode_strict(b"\x1b$@4A\x1b(B").unwrap(), "漢");
    assert_eq!(ISO.decode_strict(b"\x1b$(O4A\x1b(B").unwrap(), "漢");
    assert_eq!(ISO.decode_strict(b"\x1b(J\\~\x1b(B").unwrap(), "¥‾");
}

#[test]
fn errors_and_replacement() {
    assert_eq!(SJIS.decode_strict(b"ab\x81").unwrap_err().position, 2);
    let (s, bad) = SJIS.decode(b"a\xFFb");
    assert_eq!((s.as_str(), bad), ("a\u{FFFD}b", true));
    let e = SJIS.encode_strict("ab😀").unwrap_err();
    assert_eq!((e.character, e.position), ('😀', 2));
    let (b, bad) = ISO.encode("漢😀字");
    assert!(bad);
    assert_eq!(ISO.decode_strict(&b).unwrap(), "漢?字");
    assert!(SJIS.can_encode("𠀋か゚"));
    assert!(!SJIS.can_encode("～"), "全角チルダの位置は ~ に使う");
}

#[test]
fn labels() {
    assert_eq!(Encoding::for_label("Shift_JIS-2004"), Some(SJIS));
    assert_eq!(Encoding::for_label("euc-jis-2004"), Some(EUC));
    assert_eq!(Encoding::for_label("ISO-2022-JP-2004"), Some(ISO));
    assert_eq!(Encoding::for_label("shift_jis"), None);
}
