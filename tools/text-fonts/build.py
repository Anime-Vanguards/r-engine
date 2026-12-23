"""Builds data/text-fonts.json, the text metrics r-engine measures text with (src/text_measure.rs), from the open font
files tools/text-fonts/sources.json names: each family's own public project, pinned to a commit and checked by SHA-256.
No font file goes into the repository; only the numbers the measurement needs, read from each file's own tables.

Per face: units per em, the hhea ascender, descender and line gap (after instancing a variable font at the face's axes),
the advance of each character of COVERED the font has, its ligatures among those characters (what HarfBuzz's default
features join) with their advances, and the pair adjustments (GPOS or kern, as HarfBuzz applies them) between characters
and ligatures (printable ASCII only). The script checks its own tables: `check` counts the check strings whose pen, rebuilt
from them, equals HarfBuzz's (contextual adjustments may still differ).

    python tools/text-fonts/build.py --cache <dir for downloads> [--only <family>]

Needs fontTools and uharfbuzz (pip install fonttools uharfbuzz).
"""

import argparse
import hashlib
import json
import os
import random
import sys
import urllib.request
import zipfile

import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', '..', 'data', 'text-fonts.json')

WEIGHTS = {'Thin': 100, 'ExtraLight': 200, 'Light': 300, 'Regular': 400, 'Medium': 500, 'SemiBold': 600, 'Bold': 700, 'ExtraBold': 800, 'Heavy': 900}

# Printable ASCII, Latin-1, and the punctuation UI text uses most
COVERED = [chr(c) for c in range(32, 127)] + [chr(c) for c in range(160, 256)] + [chr(c) for c in (0x2013, 0x2014, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E, 0x2022, 0x2026, 0x20AC, 0x2122)]


def fetch(cache, url, sha256):
    name = os.path.join(cache, sha256[:16] + '-' + url.rsplit('/', 1)[-1].replace('%5B', '[').replace('%5D', ']').replace('%2C', ','))
    if not os.path.exists(name):
        with urllib.request.urlopen(url) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != sha256:
            sys.exit(f'{url}: SHA-256 {hashlib.sha256(data).hexdigest()} is not the pinned {sha256}')
        with open(name, 'wb') as file:
            file.write(data)
    with open(name, 'rb') as file:
        if hashlib.sha256(file.read()).hexdigest() != sha256:
            sys.exit(f'{name}: SHA-256 differs from the pinned {sha256}')
    return name


def member(path, name, cache):
    """The font file `name` inside the archive at `path`, for a project that only publishes one"""
    if not name:
        return path
    out = os.path.join(cache, 'members', os.path.basename(path), name.rsplit('/', 1)[-1])
    if not os.path.exists(out):
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with zipfile.ZipFile(path) as archive, open(out, 'wb') as file:
            file.write(archive.read(name))
    return out


def at_units(face, units):
    """The face's numbers at `units` per em (a whole multiple of the file's): for a line its own units cannot say"""
    if not units:
        return face
    times, rest = divmod(units, face['unitsPerEm'])
    assert rest == 0, (units, face['unitsPerEm'])
    for key in ('unitsPerEm', 'ascender', 'descender', 'lineGap'):
        face[key] *= times
    for key in ('advances', 'ligatureAdvances'):
        face[key] = [value * times for value in face[key]]
    face['kerns'] = [value * times if index % 3 == 2 else value for index, value in enumerate(face['kerns'])]
    return face


def instance(path, axes, cache):
    """The file of a static instance at `axes` (the file itself for a static font)."""
    if not axes:
        return path
    tag = '-'.join(f'{k}{v}' for k, v in sorted(axes.items()))
    out = os.path.join(cache, 'instances', os.path.basename(path) + '.' + tag + '.ttf')
    if not os.path.exists(out):
        os.makedirs(os.path.dirname(out), exist_ok=True)
        font = TTFont(path)
        full = {axis.axisTag: axis.defaultValue for axis in font['fvar'].axes}
        full.update(axes)
        instancer.instantiateVariableFont(font, full, inplace=True, updateFontNames=False)
        font.save(out)
    return out


class Shaper:
    def __init__(self, path):
        self.font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))

    def shape(self, text):
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(self.font, buffer, {})
        return [(info.cluster, info.codepoint, pos.x_advance) for info, pos in zip(buffer.glyph_infos, buffer.glyph_positions)]


def build_face(path):
    font = TTFont(path)
    cmap = font.getBestCmap()
    hmtx = font['hmtx']
    shaper = Shaper(path)
    chars = [c for c in COVERED if ord(c) in cmap]
    advance = {c: hmtx[cmap[ord(c)]][0] for c in chars}
    nominal = {gid: hmtx[name][0] for gid, name in enumerate(font.getGlyphOrder())}
    # ligatures: pairs HarfBuzz shapes as one glyph, then triples that hold one of those pairs (Roboto's ffi and ffl, whose ff
    # is two glyphs, extend fi and fl to the left)
    ligatures = {}
    for a in chars:
        for b in chars:
            if a == ' ' or b == ' ':
                continue
            glyphs = shaper.shape(a + b)
            if len(glyphs) == 1:
                ligatures[a + b] = nominal[glyphs[0][1]]
    for pair in list(ligatures):
        for c in chars:
            if c == ' ':
                continue
            for triple in (pair + c, c + pair):
                glyphs = shaper.shape(triple)
                if len(glyphs) == 1:
                    ligatures[triple] = nominal[glyphs[0][1]]
    units = list(chars) + sorted(ligatures, key=lambda text: (-len(text), text))
    width = {**advance, **ligatures}
    kerns = []
    # (pairs of printable ASCII and the ligatures among them: Latin-1 and the punctuation above advance without kerning)
    kerned = [unit for unit in units if all(' ' <= c <= '~' for c in unit)]
    for left in kerned:
        for right in kerned:
            glyphs = shaper.shape(left + right)
            if len(glyphs) != 2 or glyphs[1][0] != len(left.encode('utf-8')):
                continue
            # HarfBuzz can split a kern between the two advances, including an odd unit on the right.
            kern = glyphs[0][2] + glyphs[1][2] - width[left] - width[right]
            if kern:
                kerns.append([left, right, kern])
    face = {
        'unitsPerEm': font['head'].unitsPerEm,
        'ascender': font['hhea'].ascent,
        'descender': font['hhea'].descent,
        'lineGap': font['hhea'].lineGap,
        'chars': ''.join(chars),
        'advances': [advance[c] for c in chars],
        'ligatures': sorted(ligatures, key=lambda text: (-len(text), text)),
        'ligatureAdvances': [ligatures[text] for text in sorted(ligatures, key=lambda text: (-len(text), text))],
        'kerns': kerns,
    }
    check(face, shaper)
    face['kerns'] = pack(face)
    return face


def token(face, unit):
    """A unit's code: a character's own (printable ASCII), a ligature 128 + its index"""
    code = ord(unit) if len(unit) == 1 else 128 + face['ligatures'].index(unit)
    assert len(unit) > 1 or code < 128, unit
    return code


def pack(face):
    """The pair adjustments as one flat list of numbers, three a pair: the left unit's code, the right one's (token), and the
    adjustment (numbers only, so no stretch of it reads as a word or an address)"""
    out = []
    for left, right, kern in face['kerns']:
        out += [token(face, left), token(face, right), kern]
    return out


def pens(face, text):
    """A text's advances in font units from the tables alone, as src/text_measure.rs shapes it."""
    advance = dict(zip(face['chars'], face['advances']))
    advance.update(zip(face['ligatures'], face['ligatureAdvances']))
    kerns = {(a, b): k for a, b, k in face['kerns']} if face['kerns'] and isinstance(face['kerns'][0], list) else {}
    clusters = []
    i = 0
    while i < len(text):
        for ligature in face['ligatures']:
            if text.startswith(ligature, i):
                clusters.append(ligature)
                i += len(ligature)
                break
        else:
            clusters.append(text[i])
            i += 1
    out = []
    for index, cluster in enumerate(clusters):
        step = advance.get(cluster, 0)
        if index + 1 < len(clusters):
            step += kerns.get((cluster, clusters[index + 1]), 0)
        out.append(step)
    return out


def check(face, shaper):
    rng = random.Random(751)
    alphabet = [c for c in face['chars'] if c < '\x7f']
    texts = ['The quick brown fox jumps over the lazy dog', 'Hamburgevons 0123, AW To.ji!', 'office affluent fft jj ll tt']
    texts += [''.join(rng.choice(alphabet) for _ in range(rng.randint(2, 40))) for _ in range(400)]
    bad = 0
    for text in texts:
        ours = sum(pens(face, text))
        theirs = sum(pos for _, _, pos in shaper.shape(text))
        if ours != theirs:
            bad += 1
    face['_check'] = f'{len(texts) - bad}/{len(texts)}'


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--cache', required=True)
    parser.add_argument('--only')
    args = parser.parse_args()
    os.makedirs(args.cache, exist_ok=True)
    sources = json.load(open(os.path.join(HERE, 'sources.json'), encoding='utf-8'))
    old = json.load(open(OUT, encoding='utf-8')) if os.path.exists(OUT) and args.only else None
    faces = dict(old['faces']) if old else {}
    for family in sources['families']:
        if args.only and family['family'] != args.only:
            continue
        for file in family['files']:
            path = member(fetch(args.cache, file['url'], file['sha256']), file.get('member'), args.cache)
            for face in file['faces']:
                weight, style = face.split(' ')
                axes = dict(file.get('axes', {}))
                if 'wght' in file.get('variable', []):
                    axes['wght'] = WEIGHTS[weight]
                key = f"{family['family']} {face}"
                built = at_units(build_face(instance(path, axes, args.cache)), file.get('unitsPerEm'))
                # (the line Studio sets a face on, where it differs from the file's hhea: `metricsSource` says which recordings)
                built.update(file.get('metrics', {}))
                built['check'] = built.pop('_check')
                print(key, built['check'], len(built['kerns']) // 3, 'kerns', len(built['ligatures']), 'ligatures', file=sys.stderr)
                faces[key] = built
    out = {
        'about': 'Text metrics read from open font files by tools/text-fonts/build.py (sources: tools/text-fonts/sources.json). Font units.',
        'familyFiles': sources['familyFiles'],
        'aliases': {name: {key: value for key, value in alias.items() if key != 'source'} for name, alias in sources['aliases'].items()},
        'familyFaces': {name: entry['faces'] for name, entry in sources['familyFaces'].items()},
        'faces': dict(sorted(faces.items())),
    }
    with open(OUT, 'w', encoding='utf-8', newline='\n') as file:
        json.dump(out, file, ensure_ascii=False, separators=(',', ':'))
        file.write('\n')


if __name__ == '__main__':
    main()
