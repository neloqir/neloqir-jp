#!/usr/bin/env python3
"""jisx0213 の結果を CPython の codecs と全件で比べる。

使い方: python3 scripts/verify_against_python.py <examples/dump のパス>
"""
import subprocess, sys

dump = sys.argv[1]
NAMES = ["shift_jis_2004", "euc_jis_2004", "iso2022_jp_2004"]


def py_enc(s, name):
    try:
        return s.encode(name).hex()
    except UnicodeEncodeError:
        return "-"


# 1. 符号化: すべての符号位置（1文字ずつ）
out = subprocess.run([dump, "encode"], capture_output=True, text=True, check=True).stdout.splitlines()
bad = 0
n = 0
for line in out:
    cp, *cols = line.split("\t")
    ch = chr(int(cp, 16))
    for name, got in zip(NAMES, cols):
        want = py_enc(ch, name)
        n += 1
        if got != want:
            bad += 1
            if bad <= 20:
                print(f"符号化の不一致 U+{cp.upper()} {name}: rust={got} python={want}")
print(f"符号化: {n} 件中 {bad} 件不一致")

# 2. 2つの符号位置の並び（か゚ など）と、文の中での切り替え
pairs_text = ["か゚き゚く゚け゚こ゚", "ㇷ゚セ゚ツ゚ト゚", "æ̀ɔ̀ɔ́ʌ̀ʌ́ə̀ə́ɚ̀ɚ́˩˥˥˩", "漢字𠀋俱ｱabc\\~¥‾か゚\n次の行"]
for t in pairs_text:
    for name in NAMES:
        e = {"shift_jis_2004": "ShiftJis2004", "euc_jis_2004": "EucJis2004", "iso2022_jp_2004": "Iso2022Jp2004"}[name]
        want = py_enc(t, name)
        # Rust 側は decode モードの逆で確かめる（下の 3 で復号を全件確認しているため、ここでは Python の出力の復号を見る）
        if want != "-":
            r = subprocess.run([dump, "decode"], input=f"{name.replace('_', '')} {want}\n", capture_output=True, text=True).stdout.strip()
            back = "".join(chr(int(x, 16)) for x in r.split(",")) if r != "-" else None
            if back != bytes.fromhex(want).decode(name):
                bad += 1
                print(f"復号の不一致 {name} {t!r}: {back!r}")

# 3. 復号: すべての 1〜3 バイト列
cases = []
for b in range(256):
    cases += [("shiftjis2004", bytes([b])), ("eucjis2004", bytes([b]))]
for l in list(range(0x81, 0xA0)) + list(range(0xE0, 0xFD)):
    for t in range(256):
        cases.append(("shiftjis2004", bytes([l, t])))
for l in range(0xA1, 0xFF):
    for t in range(256):
        cases.append(("eucjis2004", bytes([l, t])))
for t in range(256):
    cases.append(("eucjis2004", bytes([0x8E, t])))
for r in range(0xA1, 0xFF):
    for c in range(0xA1, 0xFF):
        cases.append(("eucjis2004", bytes([0x8F, r, c])))
# ESC $ ( O（JIS X 0213:2000 の第1面）・ESC $ @（JIS C 6226-1978）・ESC ( J（JIS X 0201 ラテン文字）は CPython が受け付けないが、
# このクレートは読む（意図した違い）。ここでは比べない
for esc in [b"\x1b$B", b"\x1b$(Q", b"\x1b$(P"]:
    for r in range(0x21, 0x7F):
        for c in range(0x21, 0x7F):
            cases.append(("iso2022jp2004", esc + bytes([r, c]) + b"\x1b(B"))
pyname = {"shiftjis2004": "shift_jis_2004", "eucjis2004": "euc_jis_2004", "iso2022jp2004": "iso2022_jp_2004"}
inp = "".join(f"{n} {b.hex()}\n" for n, b in cases)
res = subprocess.run([dump, "decode"], input=inp, capture_output=True, text=True, check=True).stdout.splitlines()
dbad = 0
for (n, b), got in zip(cases, res):
    try:
        want = ",".join(f"{ord(c):x}" for c in b.decode(pyname[n]))
    except UnicodeDecodeError:
        want = "-"
    if got != want:
        dbad += 1
        if dbad <= 20:
            print(f"復号の不一致 {n} {b.hex()}: rust={got} python={want}")
print(f"復号: {len(cases)} 件中 {dbad} 件不一致")

# 4. 文字列の符号化（ランダムな文: 漢字・第2面・2つの符号位置の仮名・ASCII・改行・半角カナを混ぜる）
import random
random.seed(20261204)
pool = [chr(c) for c in range(0x20, 0x7F)] + ["\n"] * 5 + ["ｱ", "ﾟ"]
pool_j = []
for cp in range(0x80, 0x30000):
    if 0xD800 <= cp <= 0xDFFF:
        continue
    try:
        chr(cp).encode("iso2022_jp_2004")
        pool_j.append(chr(cp))
    except UnicodeEncodeError:
        pass
pairs = ["か゚", "き゚", "く゚", "け゚", "こ゚", "カ゚", "ㇷ゚", "セ゚", "ツ゚", "ト゚", "æ̀", "ɔ̀", "ʌ́", "ə̀", "ɚ́", "˩˥", "˥˩"]
texts = []
for _ in range(3000):
    k = random.randint(1, 30)
    texts.append("".join(random.choice(pool_j) if random.random() < 0.6 else random.choice(pool) if random.random() < 0.7 else random.choice(pairs) for _ in range(k)))
lines, wants = [], []
for t in texts:
    for name in NAMES:
        lines.append(f"{name.replace('_', '')} {t.encode('utf-8').hex()}\n")
        wants.append(py_enc(t, name))
got = subprocess.run([dump, "encode-lines"], input="".join(lines), capture_output=True, text=True, check=True).stdout.splitlines()
sbad = sum(1 for g, w in zip(got, wants) if g != w)
for (l, g, w) in [(l, g, w) for l, g, w in zip(lines, got, wants) if g != w][:10]:
    print("文字列の不一致", l.strip()[:80], g[:60], w[:60])
print(f"文字列の符号化: {len(wants)} 件中 {sbad} 件不一致")
dbad += sbad
sys.exit(1 if bad or dbad else 0)
