"""Builds data/builder-sans.json, the text metrics r-engine measures the BuilderSans family with (src/text_measure.rs), from
Studio recordings of TextService:GetTextBoundsAsync (tools/text-fonts/builder-sans/, each line printed alike by 3 sessions):
glyphs-<weight>.txt from the text_glyphs_builder_sans_<weight> probes, runs-<weight>.txt from text_runs_builder_sans_<weight>,
and sizes-<weight>.txt, each character alone at every TextSize from 1 to 100. Builder Sans has no open font file and none goes
into the repository: the tables are solved from the widths alone (builder_exact.py), and Builder metrics are only for drawing UI
meant for Roblox.

The tables are in the shape of data/text-fonts.json's faces. A pen sums the advances and the kerns between neighbouring
characters (the space kerns like any glyph), except the kern into the text's first letter (the characters before it are shaped
as a run of their own: ".T" alone measures unkerned, "a.T" kerned). A width the tables do not rebuild stops the build.

    python tools/text-fonts/builder_sans.py [--only <weight>]

--only solves and checks one weight and writes nothing. Needs numpy (pip install numpy).
"""

import argparse
import concurrent.futures
import json
import os
import re

import builder_exact

HERE = os.path.dirname(os.path.abspath(__file__))
INPUT = os.path.join(HERE, 'builder-sans')
PARITY = os.path.join(HERE, '..', 'parity')
OUT = os.path.join(HERE, '..', '..', 'data', 'builder-sans.json')
WEIGHTS = ['Thin', 'Light', 'Regular', 'Medium', 'SemiBold', 'Bold', 'ExtraBold']
# pairs whose lines a ligature or another glyph substitution changes: left out of the kern solve
ARROWS = ['->', '<-', '-^', '^-']
# kerns that a weight's own lines leave between two values and another recording settles: Regular's "AX" is 9 or 10, and 10 gives
# text_fit_faces' "3OYo /LTAXG)l" its 42 px at size 72 in a 35 px frame
SETTLED = {'Regular': {(ord('A'), ord('X')): 10}}


def read(weight):
    glyph1, glyph32, pairs, spaced, runs, ligatures, recordings = {}, {}, {}, {}, {}, {}, []
    for name in (f'glyphs-{weight.lower()}.txt', f'runs-{weight.lower()}.txt'):
        for line in open(os.path.join(INPUT, name), encoding='utf-8'):
            p = line.split()
            if not p:
                continue
            if p[0] == '#':
                found = re.search(r'recording (\S+)', line)
                if found:
                    recordings.append(found.group(1))
            elif p[0] == 'glyph':
                glyph1[int(p[1])], glyph32[int(p[1])] = int(p[2]), int(p[3])
            elif p[0] == 'pairs':
                for i, w in enumerate(p[2:]):
                    pairs[(int(p[1]), 33 + i)] = int(w)
            elif p[0] == 'spaced':
                spaced[int(p[1])] = tuple(map(int, p[2:5]))
            elif p[0] == 'runs':
                for i, w in enumerate(p[2:]):
                    runs[(int(p[1]), 33 + i)] = int(w)
            elif p[0] == 'ligature':
                ligatures[p[1]] = tuple(map(int, p[2:5]))
    return glyph1, glyph32, pairs, spaced, runs, ligatures, recordings


def kern_key(b, c):
    if b == 32 and c == 32:
        return ('k', 32, 32)
    return ('k', b, c)


def lines(glyph1, glyph32, pairs, spaced, runs, left_out):
    out = []
    for c in sorted(glyph1):
        out.append((chr(c), glyph1[c]))
        if (c, c) not in left_out:
            out.append((chr(c) * 32, glyph32[c]))
    for c in sorted(spaced):
        text = ' '.join([chr(c)] * 10)
        out += [(text, spaced[c][0]), (' ' + text, spaced[c][1]), (text + ' ', spaced[c][2])]
    for (p, q), w in sorted(pairs.items()):
        if (p, q) not in left_out:
            out.append((' '.join([chr(p) + chr(q)] * 10), w))
    for (p, q), w in sorted(runs.items()):
        if (p, q) not in left_out and (q, p) not in left_out:
            out.append(((chr(p) + chr(q)) * 10, w))
    return out


def clusters(text, ligatures):
    order = sorted(ligatures, key=lambda s: (-len(s), s))
    i, out = 0, []
    while i < len(text):
        found = next((s for s in order if text.startswith(s, i)), None)
        out.append(found or text[i])
        i += len(found) if found else 1
    return out


def sentences(weight):
    """the text_family_faces probe's text and its recorded server widths in this weight: [(text, TextSize, width)]"""
    text = re.search(r'local Text = "(.*)"', open(os.path.join(PARITY, 'probes', 'text_family_faces.luau'), encoding='utf-8').read())
    out = []
    for line in open(os.path.join(PARITY, 'expected', 'server', 'text_family_faces.txt'), encoding='utf-8'):
        found = re.fullmatch(rf'BuilderSans {weight} Normal (\d+): (\d+) \d+ \| (\d+): (\d+) \d+', line.strip())
        if found:
            out += [(text.group(1), int(found.group(1)), int(found.group(2))), (text.group(1), int(found.group(3)), int(found.group(4)))]
    return out


def width_at(values, ligatures, text, size, own=None):
    """a text's rounded end pen in px on a server at TextSize size"""
    return (pen_at(values, ligatures, text, size, own=own) + 32) // 64


def pen_at(values, ligatures, text, size, height=builder_exact.HEIGHT, em=builder_exact.EM, own=None):
    """a text's end pen in 26.6 on a server at TextSize size, as src/text_measure.rs lays it out: advances scaled to 26.6 and
    rounded, kerns floored at the shaper's scale; `own`: the kerns a ligature has apart from its last character's"""
    line = (size + 1) * 64
    x_scale = (line * 65536 + height // 2) // height
    shaper = (x_scale * em + 32768) // 65536
    units = clusters(text, ligatures)
    first = next((i for i, unit in enumerate(units) if unit[0].isalpha()), None)
    total = 0
    for i, unit in enumerate(units):
        if i and i != first:
            left = units[i - 1]
            kern = ligatures[unit][1] if left == unit and unit in ligatures else values.get(kern_key(ord(left[-1]), ord(unit[0])), 0)
            kern = (own or {}).get((left, ord(unit[0])), kern)
            total += kern * shaper // em
        advance = ligatures[unit][0] if unit in ligatures else values.get(('a', ord(unit)), 0)
        total += ((advance * x_scale + 32) // 64 + 512) // 1024
    return total


def face_data(values, ligatures, height=builder_exact.HEIGHT, em=builder_exact.EM, own=None):
    advances = {k[1]: v for k, v in values.items() if k[0] == 'a'}
    chars = ''.join(chr(c) for c in sorted(advances))
    order = sorted(ligatures, key=lambda s: (-len(s), s))
    code = {s: 128 + i for i, s in enumerate(order)}
    kerns = {}
    for k, v in values.items():
        if k[0] == 'k' and v and k[1] < 128 and k[2] < 128:
            kerns[(k[1], k[2])] = v
    printable = range(32, 127)
    for s in order:
        last, first = ord(s[-1]), ord(s[0])
        for c in printable:
            if kerns.get((last, c)):
                kerns[(code[s], c)] = kerns[(last, c)]
            if kerns.get((c, first)):
                kerns[(c, code[s])] = kerns[(c, first)]
        for t in order:
            value = ligatures[s][1] if s == t else kerns.get((last, ord(t[0])), 0)
            if value:
                kerns[(code[s], code[t])] = value
    for (s, right), value in (own or {}).items():
        kerns[(code[s], right)] = value
    flat = []
    for (left, right), value in sorted(kerns.items()):
        flat += [left, right, value]
    return {
        'unitsPerEm': em, 'ascender': height, 'descender': 0, 'lineGap': 0,
        'chars': chars, 'advances': [advances[ord(ch)] for ch in chars],
        'ligatures': order, 'ligatureAdvances': [ligatures[s][0] for s in order],
        'kerns': flat,
    }


def read_sizes(weight):
    """{code or ligature: its widths alone at TextSize 1 to 100} and the recording's name; nothing where a weight has none"""
    path = os.path.join(INPUT, f'sizes-{weight.lower()}.txt')
    if not os.path.exists(path):
        return {}, []
    text = open(path, encoding='utf-8').read()
    rows = [line.split() for line in text.splitlines() if line.startswith('sizes ')]
    return {p[1]: list(map(int, p[2:])) for p in rows}, re.findall(r'recording (\S+)', text)


def build(weight):
    """the weight's face and the recordings it is solved from"""
    sizes, sized = read_sizes(weight)
    glyph1, glyph32, pairs, spaced, runs, recorded, recordings = read(weight)
    values, ligatures, own, failing = builder_exact.solve((glyph1, glyph32, pairs, spaced, runs, recorded), sizes, ARROWS, SETTLED.get(weight))
    left_out = {(ord(s[0]), ord(s[1])) for s in list(recorded) + ARROWS if len(s) == 2}
    every = [(t, 100, w) for t, w in lines(glyph1, glyph32, pairs, spaced, runs, left_out)]
    every += [(t, 100, w) for s, ws in recorded.items() for t, w in zip((s, s * 10, ' '.join([s] * 10)), ws)]
    alone = [(chr(int(s)) if s.isdigit() else s, size, w) for s, ws in sizes.items() for size, w in enumerate(ws, 1)]
    said = []
    for name, checks in (('widths at size 100', every), ('widths alone at sizes 1 to 100', alone), ('sentences', sentences(weight))):
        wrong = [(text, size, w, width_at(values, ligatures, text, size, own=own)) for text, size, w in checks]
        wrong = [entry for entry in wrong if entry[2] != entry[3]]
        said.append(f'{len(checks) - len(wrong)} of {len(checks)} {name}' + (f' (off: {wrong[:8]})' if wrong else ''))
    if failing or any('off:' in entry for entry in said):
        raise SystemExit(f'BuilderSans {weight}: rebuilds only {", ".join(said)}; pairs without kerns {failing}')
    print(f'BuilderSans {weight}: rebuilds {", ".join(said)}, '
          f'ligatures {ligatures}, ligature kerns of their own {own}', flush=True)
    return face_data(values, ligatures, own=own), recordings + sized


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--only', choices=WEIGHTS)
    args = parser.parse_args()
    if args.only:
        build(args.only)
        return
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        built = list(pool.map(build, WEIGHTS))
    out = {
        'about': 'BuilderSans text metrics solved from Studio recordings by tools/text-fonts/builder_sans.py. Only for drawing UI'
                 ' meant for Roblox.',
        'recordings': [name for _, recordings in built for name in recordings],
        'familyFaces': {'BuilderSans': [f'{weight} Normal' for weight in WEIGHTS]},
        'faces': {f'BuilderSans {weight} Normal': face for weight, (face, _) in zip(WEIGHTS, built)},
    }
    with open(OUT, 'w', encoding='utf-8', newline='\n') as file:
        json.dump(out, file, ensure_ascii=False, separators=(',', ':'))
        file.write('\n')


if __name__ == '__main__':
    main()
