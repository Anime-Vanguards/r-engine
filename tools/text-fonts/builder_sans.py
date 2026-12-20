"""Builds data/builder-sans.json, the text metrics r-engine measures the BuilderSans family with (src/text_measure.rs), from
Studio recordings of TextService:GetTextBoundsAsync (tools/text-fonts/builder-sans/: glyphs-<weight>.txt from the
text_glyphs_builder_sans_<weight> probes, runs-<weight>.txt from text_runs_builder_sans_<weight>, each line printed alike by 3
sessions). Builder Sans has no open font file and none goes into the repository: the tables are solved from the widths alone,
and Builder metrics are only for drawing UI meant for Roblox.

The tables are in the shape of data/text-fonts.json's faces, with units per em = ascender = 6464 (101 x 64), descender and
line gap 0: at TextSize 100 on a server (101 px line) FreeType's x scale is 1.0, so a table unit is one 26.6 unit there and
every recorded width is the rounded end pen of its text: 64 w - 32 <= pen <= 64 w + 31. The pen sums the advances and the
kerns between neighbouring characters (the space kerns like any glyph), except the kern into the text's first letter (the
characters before it are shaped as a run of their own: ".T" alone measures unkerned, "a.T" kerned).

Per weight: one linear program over every recorded line (the advances, the kerns, the least total kern size), integer
advances, self-kerns and space kerns near its values that fit each line holding no other kern, then each pair's two kerns by
enumeration. Candidate ligatures (the runs probes' "ligature" lines: alone, ten times, ten times spaced) are kept as plain
kerns where those fit their lines, else as a glyph of their own (advance and self-kern) kerning as its end characters. Last,
single kerns and advances move, keeping every size-100 line holding them that fits, until the text_family_faces probe's text
measures at sizes 20 and 48 as its recording (tools/parity/expected/server/text_family_faces.txt) says.

A weight whose characters were also measured alone at every TextSize (sizes-<weight>.txt) is solved exactly instead, in units of
its own (builder_exact.py), and nothing of it is tuned.

    python tools/text-fonts/builder_sans.py [--cache <dir>] [--only <weight>]

--cache keeps each weight's solved face there and reuses it (a weight takes minutes); --only solves one weight into the cache.
Needs numpy and scipy (pip install numpy scipy).
"""

import argparse
import collections
import json
import math
import os
import re

import numpy as np
from scipy.optimize import Bounds, LinearConstraint, linprog, milp
from scipy.sparse import coo_matrix

import builder_exact

HERE = os.path.dirname(os.path.abspath(__file__))
INPUT = os.path.join(HERE, 'builder-sans')
PARITY = os.path.join(HERE, '..', 'parity')
OUT = os.path.join(HERE, '..', '..', 'data', 'builder-sans.json')
WEIGHTS = ['Thin', 'Light', 'Regular', 'Medium', 'SemiBold', 'Bold', 'ExtraBold']
UNITS = 6464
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


def terms(text):
    """what a text's end pen sums: advances and kerns, by key, with their counts"""
    first = next((i for i, ch in enumerate(text) if ch.isalpha()), None)
    out = collections.Counter()
    for i, ch in enumerate(text):
        out[('a', ord(ch))] += 1
        if i and i != first:
            out[kern_key(ord(text[i - 1]), ord(ch))] += 1
    return out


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


def fits(pen, w):
    return 64 * w - 32 <= pen <= 64 * w + 31


def pen(values, counted):
    return sum(n * values.get(k, 0) for k, n in counted.items())


def solve_lp(rows):
    keys = sorted({k for t, _ in rows for k in t})
    index = {k: i for i, k in enumerate(keys)}
    n = len(keys)
    kerns = [i for i, k in enumerate(keys) if k[0] == 'k']
    m = n + len(kerns)
    r, c, v, b = [], [], [], []
    for j, (t, w) in enumerate(rows):
        for k, count in t.items():
            r += [j, len(rows) + j]
            c += [index[k], index[k]]
            v += [count, -count]
    b = [64 * w + 31 for _, w in rows] + [-(64 * w - 32) for _, w in rows]
    base = 2 * len(rows)
    for j, i in enumerate(kerns):
        r += [base + 2 * j] * 2 + [base + 2 * j + 1] * 2
        c += [i, n + j, i, n + j]
        v += [1, -1, -1, -1]
        b += [0, 0]
    matrix = coo_matrix((v, (r, c)), shape=(base + 2 * len(kerns), m)).tocsr()
    cost = np.zeros(m)
    cost[n:] = 1
    bounds = [(0, 20000) if k[0] == 'a' else (-3000, 3000) for k in keys] + [(0, None)] * len(kerns)
    result = linprog(cost, A_ub=matrix, b_ub=np.array(b, float), bounds=bounds, method='highs')
    if result.status != 0:
        raise SystemExit(f'linear program: {result.message}')
    return {k: result.x[i] for i, k in enumerate(keys)}


def anchor(values, rows, reach=4):
    """integer advances, self-kerns and space kerns within reach of the LP's, fitting the lines that hold no kern between two
    different printing characters (a line it cannot fit costs 100 a unit it misses by), closest to the LP's"""
    own = [(t, w) for t, w in rows if not any(k[0] == 'k' and k[1] != k[2] and 32 not in k[1:] for k in t)]
    keys = sorted({k for t, _ in own for k in t})
    index = {k: i for i, k in enumerate(keys)}
    n = len(keys)
    slack = 2 * n
    r, c, v, low, high = [], [], [], [], []
    for j, (t, w) in enumerate(own):
        for k, count in t.items():
            r.append(j)
            c.append(index[k])
            v.append(count)
        r += [j, j]
        c += [slack + 2 * j, slack + 2 * j + 1]
        v += [1, -1]
        low.append(64 * w - 32)
        high.append(64 * w + 31)
    row = len(own)
    for i, k in enumerate(keys):
        r += [row, row, row + 1, row + 1]
        c += [i, n + i, i, n + i]
        v += [1, -1, -1, -1]
        low += [-np.inf, -np.inf]
        high += [values[k], -values[k]]
        row += 2
    m = slack + 2 * len(own)
    matrix = coo_matrix((v, (r, c)), shape=(row, m)).tocsr()
    lower = np.array([round(values[k]) - reach for k in keys] + [0] * (m - n), float)
    upper = np.array([round(values[k]) + reach for k in keys] + [np.inf] * (m - n), float)
    cost = np.concatenate([np.zeros(n), np.ones(n), np.full(m - slack, 100.0)])
    result = milp(cost, constraints=LinearConstraint(matrix, low, high),
                  integrality=np.concatenate([np.ones(n), np.zeros(m - n)]), bounds=Bounds(lower, upper), options={'time_limit': 600})
    out = {k: int(round(x)) for k, x in values.items()}
    if result.x is None:
        print('  anchor:', result.message)
        return out
    for i, k in enumerate(keys):
        out[k] = int(round(result.x[i]))
    return out


def repair(lp, values, rows, reach=60):
    """each pair's two kerns: the integers nearest the LP's that fit all the pair's lines (the rest held), smallest first"""
    groups = collections.defaultdict(list)
    for t, w in rows:
        pairs = {tuple(sorted(k[1:])) for k in t if k[0] == 'k' and k[1] != k[2] and 32 not in k[1:]}
        if len(pairs) == 1:
            groups[pairs.pop()].append((t, w))
    broken = 0
    for (p, q), group in sorted(groups.items()):
        a, b = ('k', p, q), ('k', q, p)
        if all(fits(pen(values, t), w) for t, w in group):
            continue
        start_a, start_b = int(round(lp.get(a, 0))), int(round(lp.get(b, 0)))
        linear = [(pen(values, t) - t.get(a, 0) * values.get(a, 0) - t.get(b, 0) * values.get(b, 0), t.get(a, 0), t.get(b, 0), w)
                  for t, w in group]
        best = None
        for ka in range(start_a - reach, start_a + reach + 1):
            for kb in range(start_b - reach, start_b + reach + 1):
                if all(fits(rest + na * ka + nb * kb, w) for rest, na, nb, w in linear):
                    candidate = (abs(ka) + abs(kb), ka, kb)
                    if best is None or candidate < best:
                        best = candidate
        if best is None:
            broken += 1
        else:
            values[a], values[b] = best[1], best[2]
    return broken


def clusters(text, ligatures):
    order = sorted(ligatures, key=lambda s: (-len(s), s))
    i, out = 0, []
    while i < len(text):
        found = next((s for s in order if text.startswith(s, i)), None)
        out.append(found or text[i])
        i += len(found) if found else 1
    return out


def width(values, ligatures, text):
    """a text's rounded end pen at size 100 from the tables (ligatures kern as their end characters, with themselves by their
    own self-kern)"""
    units = clusters(text, ligatures)
    first = next((i for i, unit in enumerate(units) if unit[0].isalpha()), None)
    total = 0
    for i, unit in enumerate(units):
        total += ligatures[unit][0] if unit in ligatures else values.get(('a', ord(unit)), 0)
        if i and i != first:
            left = units[i - 1]
            if left == unit and unit in ligatures:
                total += ligatures[unit][1]
            else:
                total += values.get(kern_key(ord(left[-1]), ord(unit[0])), 0)
    return (total + 32) // 64


def solve_ligatures(values, recorded):
    ligatures = {}
    for text in sorted(recorded, key=lambda s: (len(s), s)):
        want = recorded[text]
        texts = (text, text * 10, ' '.join([text] * 10))
        if len(text) == 2:
            p, q = ord(text[0]), ord(text[1])
            a, b = ('k', p, q), ('k', q, p)
            best = None
            for ka in range(-400, 401):
                values[a] = ka
                values[b] = 0
                if width(values, ligatures, texts[0]) != want[0] or width(values, ligatures, texts[2]) != want[2]:
                    continue
                for kb in range(-400, 401):
                    values[b] = kb
                    if width(values, ligatures, texts[1]) == want[1]:
                        candidate = (abs(ka) + abs(kb), ka, kb)
                        if best is None or candidate < best:
                            best = candidate
            values.pop(a, None)
            values.pop(b, None)
            if best:
                values[a], values[b] = best[1], best[2]
                continue
        # a glyph of its own: advance from the text alone and spaced, self-kern from the run
        space = values[('a', 32)] + values.get(('k', ord(text[-1]), 32), 0) + values.get(('k', 32, ord(text[0])), 0)
        best = None
        for advance in range(64 * want[0] - 32, 64 * want[0] + 32):
            if not fits(10 * advance + 9 * space, want[2]):
                continue
            low = math.ceil((64 * want[1] - 32 - 10 * advance) / 9)
            high = math.floor((64 * want[1] + 31 - 10 * advance) / 9)
            if low <= high:
                kern = min(max(0, low), high)
                candidate = (abs(kern), advance, kern)
                if best is None or candidate < best:
                    best = candidate
        if best is None:
            raise SystemExit(f'ligature {text}: neither kerns nor a glyph fit {want}')
        ligatures[text] = (best[1], best[2])
    return ligatures


def sentences(weight):
    """the text_family_faces probe's text and its recorded server widths in this weight: [(text, TextSize, width)]"""
    text = re.search(r'local Text = "(.*)"', open(os.path.join(PARITY, 'probes', 'text_family_faces.luau'), encoding='utf-8').read())
    out = []
    for line in open(os.path.join(PARITY, 'expected', 'server', 'text_family_faces.txt'), encoding='utf-8'):
        found = re.fullmatch(rf'BuilderSans {weight} Normal (\d+): (\d+) \d+ \| (\d+): (\d+) \d+', line.strip())
        if found:
            out += [(text.group(1), int(found.group(1)), int(found.group(2))), (text.group(1), int(found.group(3)), int(found.group(4)))]
    return out


def width_at(values, ligatures, text, size, **scale):
    """a text's rounded end pen in px on a server at TextSize size"""
    return (pen_at(values, ligatures, text, size, **scale) + 32) // 64


def pen_at(values, ligatures, text, size, height=UNITS, em=UNITS, own=None):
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


def unpack(face):
    values = {('a', ord(ch)): a for ch, a in zip(face['chars'], face['advances'])}
    selfs = {}
    for i in range(0, len(face['kerns']), 3):
        left, right, value = face['kerns'][i:i + 3]
        if left < 128 and right < 128:
            values[('k', left, right)] = value
        elif left == right:
            selfs[left] = value
    ligatures = {s: (a, selfs.get(128 + i, 0)) for i, (s, a) in enumerate(zip(face['ligatures'], face['ligatureAdvances']))}
    return values, ligatures


def tune(weight, face, reach=60):
    """moves single kerns or advances, keeping every size-100 line holding them that fits, until the recorded sentences of
    text_family_faces measure as recorded at their sizes; returns the face and how many sentences still don't"""
    glyph1, glyph32, pairs, spaced, runs, recorded, _ = read(weight)
    left_out = {(ord(s[0]), ord(s[1])) for s in list(recorded) + ARROWS if len(s) == 2}
    rows = [(terms(text), w) for text, w in lines(glyph1, glyph32, pairs, spaced, runs, left_out)]
    by_key = collections.defaultdict(list)
    for t, w in rows:
        for k in t:
            by_key[k].append((t, w))
    values, ligatures = unpack(face)
    ligature_lines = [(t, w) for s, ws in recorded.items() for t, w in zip((s, s * 10, ' '.join([s] * 10)), ws)]
    extra = sentences(weight)

    def right(values):
        return [width_at(values, ligatures, text, size) == w for text, size, w in extra]

    def held(values, key):
        return sum(fits(pen(values, t), w) for t, w in by_key[key])

    ligatures_right = sum(width(values, ligatures, t) == w for t, w in ligature_lines)
    for n, (text, size, w) in enumerate(extra):
        now = right(values)
        if now[n]:
            continue
        keys = sorted(k for k in terms(text) if k[0] == 'k' or k[0] == 'a')
        found = None
        for step in range(1, reach + 1):
            for key in keys:
                for change in (step, -step):
                    trial = dict(values)
                    trial[key] = values.get(key, 0) + change
                    after = right(trial)
                    if after[n] and all(a or not b for a, b in zip(after, now)) and held(trial, key) >= held(values, key) and \
                            sum(width(trial, ligatures, t) == w for t, w in ligature_lines) >= ligatures_right:
                        found = trial
                        break
                if found:
                    break
            if found:
                break
        if found:
            values = found
            continue
        # no one change: each key in turn as far toward the recorded width as its lines allow
        sign = 1 if 64 * w > pen_at(values, ligatures, text, size) else -1
        for key in keys:
            if right(values)[n]:
                break
            for step in range(reach, 0, -1):
                trial = dict(values)
                trial[key] = values.get(key, 0) + sign * step
                if sign * (64 * w - pen_at(trial, ligatures, text, size)) < -31:
                    continue
                if all(a or not b for i, (a, b) in enumerate(zip(right(trial), now)) if i != n) and \
                        held(trial, key) >= held(values, key) and \
                        sum(width(trial, ligatures, t) == w for t, w in ligature_lines) >= ligatures_right:
                    values = trial
                    break
    wrong = right(values).count(False)
    return face_data(values, ligatures), wrong


def face_data(values, ligatures, height=UNITS, em=UNITS, own=None):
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


def build_exact(weight, sizes):
    glyph1, glyph32, pairs, spaced, runs, recorded, recordings = read(weight)
    values, ligatures, own, failing = builder_exact.solve((glyph1, glyph32, pairs, spaced, runs, recorded), sizes, ARROWS, SETTLED.get(weight))
    scale = {'height': builder_exact.HEIGHT, 'em': builder_exact.EM, 'own': own}
    left_out = {(ord(s[0]), ord(s[1])) for s in list(recorded) + ARROWS if len(s) == 2}
    every = [(t, 100, w) for t, w in lines(glyph1, glyph32, pairs, spaced, runs, left_out)]
    every += [(t, 100, w) for s, ws in recorded.items() for t, w in zip((s, s * 10, ' '.join([s] * 10)), ws)]
    alone = [(chr(int(s)) if s.isdigit() else s, size, w) for s, ws in sizes.items() for size, w in enumerate(ws, 1)]
    said = []
    for name, checks in (('widths at size 100', every), ('widths alone at sizes 1 to 100', alone), ('sentences', sentences(weight))):
        wrong = [(text, size, w, width_at(values, ligatures, text, size, **scale)) for text, size, w in checks]
        wrong = [entry for entry in wrong if entry[2] != entry[3]]
        said.append(f'{len(checks) - len(wrong)} of {len(checks)} {name}' + (f' (off: {wrong[:8]})' if wrong else ''))
    print(f'BuilderSans {weight}, exact: rebuilds {", ".join(said)}; pairs without kerns {[chr(p) + chr(q) for p, q in failing]}, '
          f'ligatures {ligatures}, ligature kerns of their own {own}', flush=True)
    return face_data(values, ligatures, **scale), recordings


def build(weight):
    glyph1, glyph32, pairs, spaced, runs, recorded, recordings = read(weight)
    left_out = {(ord(s[0]), ord(s[1])) for s in list(recorded) + ARROWS if len(s) == 2}
    texts = lines(glyph1, glyph32, pairs, spaced, runs, left_out)
    rows = [(terms(text), w) for text, w in texts]
    lp = solve_lp(rows)
    values = anchor(lp, rows)
    broken = repair(lp, values, rows)
    ligatures = solve_ligatures(values, recorded)
    every = texts + [(t, w) for s, ws in recorded.items() for t, w in zip((s, s * 10, ' '.join([s] * 10)), ws)]
    good = sum(1 for text, w in every if width(values, ligatures, text) == w)
    print(f'BuilderSans {weight}: {good} of {len(every)} recorded widths rebuilt, {broken} pairs off, ligatures {sorted(ligatures)}', flush=True)
    return face_data(values, ligatures), recordings


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--cache')
    parser.add_argument('--only', choices=WEIGHTS)
    args = parser.parse_args()
    faces, recordings = {}, []
    for weight in WEIGHTS:
        if args.only and weight != args.only:
            continue
        sizes, sized = read_sizes(weight)
        if sizes:
            faces[f'BuilderSans {weight} Normal'], used = build_exact(weight, sizes)
            recordings += used + sized
            continue
        cached = os.path.join(args.cache, f'{weight}.json') if args.cache else None
        if cached and os.path.exists(cached):
            faces[f'BuilderSans {weight} Normal'], used = json.load(open(cached, encoding='utf-8'))
        else:
            faces[f'BuilderSans {weight} Normal'], used = build(weight)
            if cached:
                os.makedirs(args.cache, exist_ok=True)
                json.dump([faces[f'BuilderSans {weight} Normal'], used], open(cached, 'w', encoding='utf-8'))
        faces[f'BuilderSans {weight} Normal'], wrong = tune(weight, faces[f'BuilderSans {weight} Normal'])
        print(f'BuilderSans {weight}: {wrong} recorded sentences off after tuning', flush=True)
        recordings += used
    if args.only:
        return
    out = {
        'about': 'BuilderSans text metrics solved from Studio recordings by tools/text-fonts/builder_sans.py (a face of 6464 units per'
                 ' em is in 26.6 units at TextSize 100, one of 1000 is solved exactly). Only for drawing UI meant for Roblox.',
        'recordings': recordings,
        'familyFaces': {'BuilderSans': [f'{weight} Normal' for weight in WEIGHTS]},
        'faces': faces,
    }
    with open(OUT, 'w', encoding='utf-8', newline='\n') as file:
        json.dump(out, file, ensure_ascii=False, separators=(',', ':'))
        file.write('\n')


if __name__ == '__main__':
    main()
