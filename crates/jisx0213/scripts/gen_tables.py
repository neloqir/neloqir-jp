#!/usr/bin/env python3
"""JIS X 0213:2004 の対応表を CPython の codecs（euc_jis_2004・iso2022_jp_2004）から作り、src/tables.rs に書く。

使い方: python3 scripts/gen_tables.py > src/tables.rs
"""
import sys

CELLS = 2 * 94 * 94


def euc_bytes(plane, row, col):
    return bytes([0xA0 + row, 0xA0 + col]) if plane == 1 else bytes([0x8F, 0xA0 + row, 0xA0 + col])


def idx(plane, row, col):
    return (plane - 1) * 8836 + (row - 1) * 94 + (col - 1)


cells = [0] * CELLS
pairs = []
for plane in (1, 2):
    for row in range(1, 95):
        for col in range(1, 95):
            try:
                s = euc_bytes(plane, row, col).decode("euc_jis_2004")
            except UnicodeDecodeError:
                continue
            if len(s) == 1:
                cells[idx(plane, row, col)] = ord(s)
            else:
                assert len(s) == 2
                cells[idx(plane, row, col)] = 0x80000000 | len(pairs)
                pairs.append((ord(s[0]), ord(s[1]), idx(plane, row, col)))

# 符号化: 全符号位置を euc_jis_2004 で符号化し、多バイトになるものを記録する（復号できない向きの対応も含む）
encode = []
for cp in range(0x80, 0x110000):
    if 0xD800 <= cp <= 0xDFFF:
        continue
    try:
        b = chr(cp).encode("euc_jis_2004")
    except UnicodeEncodeError:
        continue
    if len(b) == 2 and b[0] >= 0xA1:
        encode.append((cp, idx(1, b[0] - 0xA0, b[1] - 0xA0)))
    elif len(b) == 3 and b[0] == 0x8F:
        encode.append((cp, idx(2, b[1] - 0xA0, b[2] - 0xA0)))

# ISO-2022-JP-2004 で ESC $ B（JIS X 0208）を使う第1面の区点
jis0208 = bytearray((8836 + 7) // 8)
for row in range(1, 95):
    for col in range(1, 95):
        v = cells[idx(1, row, col)]
        if v == 0:
            continue
        s = chr(v) if v < 0x80000000 else chr(pairs[v & 0xFFFF][0]) + chr(pairs[v & 0xFFFF][1])
        try:
            enc = s.encode("iso2022_jp_2004")
        except UnicodeEncodeError:
            continue
        if enc.startswith(b"\x1b$B"):
            i = idx(1, row, col)
            jis0208[i // 8] |= 1 << (i % 8)

out = sys.stdout
out.write("// このファイルは scripts/gen_tables.py で生成しました（CPython の codecs から）。手で編集しないでください。\n")
out.write(f"// Python {sys.version.split()[0]}\n\n")
out.write("/// 面区点（`(面-1)*8836 + (区-1)*94 + (点-1)`）→ 符号位置。0 は未定義、最上位ビットが立っていれば PAIRS の添字。\n")
out.write(f"pub(crate) static CELLS: [u32; {CELLS}] = [\n")
for i in range(0, CELLS, 12):
    out.write("    " + ", ".join(f"0x{v:X}" for v in cells[i:i + 12]) + ",\n")
out.write("];\n\n")
out.write("/// 2つの符号位置の並び（基底文字, 結合文字, 面区点の添字）。\n")
out.write(f"pub(crate) static PAIRS: [(u32, u32, u16); {len(pairs)}] = [\n")
for a, b, i in pairs:
    out.write(f"    (0x{a:X}, 0x{b:X}, {i}),\n")
out.write("];\n\n")
out.write("/// 符号位置 → 面区点の添字（符号位置の昇順）。\n")
out.write(f"pub(crate) static ENCODE: [(u32, u16); {len(encode)}] = [\n")
for i in range(0, len(encode), 6):
    out.write("    " + ", ".join(f"(0x{c:X}, {v})" for c, v in encode[i:i + 6]) + ",\n")
out.write("];\n\n")
out.write("/// ISO-2022-JP-2004 で ESC $ B（JIS X 0208）として出力する第1面の区点（ビット集合）。\n")
out.write(f"pub(crate) static JIS0208: [u8; {len(jis0208)}] = [\n")
for i in range(0, len(jis0208), 24):
    out.write("    " + ", ".join(str(v) for v in jis0208[i:i + 24]) + ",\n")
out.write("];\n")
print(f"cells={sum(1 for v in cells if v)} pairs={len(pairs)} encode={len(encode)} jis0208={sum(bin(b).count('1') for b in jis0208)}", file=sys.stderr)
