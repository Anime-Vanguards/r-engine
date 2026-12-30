"""Build data/family-widths.json from measurements of TextService:GetTextBoundsAsync in a
Studio client at device scale 1.5. Run python tools/text-fonts/family_widths.py.
Only widths of text, for UI meant for Roblox. No font files are needed or included.

In family-widths/ each face has a list of TextSizes followed by widths, all in GUI
units. The script sets the family, weight and Normal style on GetTextBoundsParams,
sets Width to zero, preloads the face and measures the X component of the result.
For a string s, it measures "H" .. string.rep("`" .. s, 192). H starts a run of letters. The backtick separates copies without adjusting the
spacing on either side. Subtract the empty run (separator): 192 copies of one 26.6
unit at this scale advance exactly two GUI units, even after rounding to pixels.

advance: s is one character or ligature, written as decimal character codes joined
by hyphens. pairs: s is the row's string followed by each string in advance order,
at the last size. sample: the text alone, without the prefix and repetition.
The last size resolves single units of both advance and pair spacing. Check the
solution against every size, including pairs that shape into a different cluster.
"""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / 'data' / 'family-widths.json'
# Equivalent line spans (ascender minus descender), gaps and units per em.
# Fitted by trying integer spans against all 36 sizes. Only the difference of the
# vertical metrics enters the scale, so the convention here is descender = 0.
SCALES = {
    'BuilderExtended': (1260, 0, 1000),
    'Guru': (2426, 31, 2048),
    'HighwayGothic': (1107, 0, 1000),
    'RomanAntique': (1049, 0, 1000),
    'Zekton': (1200, 0, 1000),
}


def read(path):
    data = {'advance': {}, 'pairs': {}, 'sample': {}}
    for line in path.read_text(encoding='utf-8').splitlines():
        if line.startswith('#'):
            continue
        key, *values = line.split()
        if key == 'family':
            data[key] = values
        elif key in ('sizes', 'separator'):
            data[key] = list(map(int, values))
        else:
            text = ''.join(chr(int(c)) for c in values[0].split('-'))
            if text in data[key]:
                raise ValueError(f'{path}: duplicate {key} {text!r}')
            data[key][text] = list(map(int, values[1:]))
    return data


def build(path):
    data = read(path)
    family, weight = data['family']
    height, gap, em = SCALES[family]
    chars = ''.join(map(chr, range(32, 127)))
    order = list(data['advance'])
    ligatures = order[len(chars):]
    if order[:len(chars)] != list(chars) or list(data['pairs']) != order:
        raise ValueError(f'{path}: incomplete or misordered rows')
    # Guru joins ii before fi and ffi. E.g. the four letters in ffii give ff + ii.
    early = ['ii'] if family == 'Guru' else []
    if ligatures[:len(early)] != early:
        raise ValueError(f'{path}: expected {early} first')

    def scales(size):
        line = (size * 3 // 2 + 1) * 64
        request = line * height // (height + gap)
        x = (request * 65536 + height // 2) // height
        return x, (x * em + 32768) // 65536

    def clusters(text):
        i = 0
        while i < len(text):
            for part in ligatures:
                if text.startswith(part, i) and (part in early or not any(
                        text.startswith(first, j) for first in early for j in range(i + 1, i + len(part)))):
                    break
            else:
                part = text[i]
            yield part
            i += len(part)

    def advance(units, x):
        return ((units * x + 32) // 64 + 512) // 1024

    sizes = data['sizes']
    zero = data['separator']
    scale, shaper = scales(sizes[-1])
    widths = {}
    for part, measured in data['advance'].items():
        units = ((measured[-1] - zero[-1]) * 32768 + scale // 2) // scale
        for size, base, total in zip(sizes, zero, measured, strict=True):
            if base + 2 * advance(units, scales(size)[0]) != total:
                raise ValueError(f'{path}: advance {part!r} size {size}')
        widths[part] = units

    kerns = {}
    for left, row in data['pairs'].items():
        for right, measured in zip(order, row, strict=True):
            if list(clusters(left + right)) != [left, right]:
                continue
            delta = (measured - zero[-1]) // 2 - advance(widths[left], scale) - advance(widths[right], scale)
            if delta:
                kerns[left, right] = (delta * em + shaper - 1) // shaper

    def pen(text, size):
        x, shaping = scales(size)
        parts = list(clusters(text))
        return (sum(advance(widths[part], x) for part in parts)
                + sum(kerns.get(pair, 0) * shaping // em for pair in zip(parts, parts[1:])))

    for left, row in data['pairs'].items():
        for right, measured in zip(order, row, strict=True):
            if zero[-1] + 2 * pen(left + right, sizes[-1]) != measured:
                raise ValueError(f'{path}: pair {left!r}, {right!r}')
    for text, measured in data['sample'].items():
        first = next((i for i, c in enumerate(text) if c.isalpha()), len(text))
        for size, total in zip(sizes, measured, strict=True):
            pixels = (pen(text[:first], size) + pen(text[first:], size) + 32) // 64
            if (pixels * 2 + 2) // 3 != total:
                raise ValueError(f'{path}: sample {text!r} size {size}')

    codes = {c: ord(c) for c in chars}
    codes.update({part: 128 + i for i, part in enumerate(ligatures)})
    flat = []
    for (a, b), units in kerns.items():
        flat.extend([codes[a], codes[b], units])
    return family, weight, {
        'unitsPerEm': em, 'ascender': height, 'descender': 0, 'lineGap': gap,
        'chars': chars, 'advances': [widths[c] for c in chars],
        'ligatures': ligatures, 'ligatureAdvances': [widths[c] for c in ligatures],
        'earlyLigatures': len(early), 'kerns': flat,
    }


def main():
    families, faces = {}, {}
    for path in sorted((HERE / 'family-widths').glob('*.txt')):
        family, weight, data = build(path)
        key = f'{family} {weight} Normal'
        if key in faces:
            raise ValueError(f'Duplicate {key}')
        families.setdefault(family, []).append(f'{weight} Normal')
        faces[key] = data
    if set(families) != set(SCALES) or len(faces) != 9:
        raise ValueError('Missing face')
    out = {'familyFaces': families, 'faces': faces}
    OUT.write_bytes((json.dumps(out, separators=(',', ':')) + '\n').encode())
    print(f'{len(faces)} faces in {OUT.name}')


if __name__ == '__main__':
    main()
