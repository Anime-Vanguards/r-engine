"""Solves a BuilderSans weight exactly from Studio's recorded widths, for builder_sans.py: each weight's characters were also
measured alone at every TextSize from 1 to 100 (builder-sans/sizes-<weight>.txt, the text_sizes_builder_sans probe).

A character alone measures its advance rounded to a whole px, so 100 sizes bracket the advance to a fraction of a 26.6 unit. Read
against every line height from 600 to 3000 units, those widths have a whole-number advance for each character at 1260 units only
(and its double), so the tables are in those units: ascender 1260, descender 0. The kerns scale as a font of 1000 units per em
does (FreeType's scale, then HarfBuzz's rounded one, floored), which the sentences of text_family_faces and ExtraBold's A before V need.

With the advances known, every other value is enumerated, not fitted:
- a character's advance (where the sizes leave two or more) and its kerns with a space are the ones its own lines allow that
  leave the fewest of its pairs without whole-number kerns;
- a pair's two kerns are the whole numbers that rebuild its lines; where two or three do, the one that characters kerning alike
  have, then the smallest;
- two letters are a ligature of their own where no kerns rebuild their lines and sizes; "ffi" and "ffl" are "ff" and a letter,
  with a kern of their own. "fi" and "fl" are ligatures in every weight: Regular, Medium and Bold need one for "fi", and in
  frames a few px wide Studio never breaks a line inside Regular's "fl", which is as wide as its two letters (text_fit_faces).
Nothing here reads a font file.
"""

import bisect

import numpy as np

HEIGHT = 1260
EM = 1000
REACH = 520  # the largest kern tried
F = ord('f')
JOINED = ('fi', 'fl')
SIZES = np.arange(1, 101, dtype=np.int64)


def x_scale(size):
    """FreeType's x scale at TextSize `size` on a server"""
    return ((size + 1) * 64 * 65536 + HEIGHT // 2) // HEIGHT


def shaper(size):
    return (x_scale(size) * EM + 32768) // 65536


def advance_26(units, size):
    return ((units * x_scale(size) + 32) // 64 + 512) // 1024


def kern_26(units, size):
    return units * shaper(size) // EM


def rounded(pen):
    return (pen + 32) // 64


def letter(code):
    return chr(code).isalpha()


KERN = {kern_26(k, 100): k for k in range(-REACH, REACH + 1)}
KERNS = sorted(KERN)


def between(low, high):
    return KERNS[bisect.bisect_left(KERNS, low):bisect.bisect_right(KERNS, high)]


def kerns_to(base, times, width):
    """the kerns (26.6 at size 100) that, `times` over, bring the pen `base` to `width` px"""
    return between(-((base - (64 * width - 32)) // times), (64 * width + 31 - base) // times)


def times(a, b):
    """how often the kern between a and b counts in ten of the pair: the one into the text's first letter is not applied"""
    return 9 if letter(b) and not letter(a) else 10


class Choice:
    """a character's advance in units, the advance at size 100 in 26.6, and its kerns before and after a space (26.6)"""

    def __init__(self, units, before=0, after=0):
        self.units, self.before, self.after = units, before, after
        self.pen = int(advance_26(units, 100))

    def key(self):
        return abs(KERN[self.before]) + abs(KERN[self.after]), self.units, self.before, self.after


class Weight:
    def __init__(self, recorded, sizes, arrows):
        self.one, self.many, self.pairs, self.spaced, self.runs, self.ligatures = recorded
        self.sizes = {name: np.array(widths, dtype=np.int64) for name, widths in sizes.items()}
        self.arrows = arrows
        self.left_out = {(ord(s[0]), ord(s[1])) for s in list(self.ligatures) + arrows if len(s) == 2}
        self.space = Choice(self.advances('32')[0])
        self.chars = [c for c in sorted(self.one) if c != 32 and str(c) in self.sizes]

    def advances(self, name):
        """the whole-number advances that round to every recorded width of a text alone"""
        widths = self.sizes[name]
        middle = int(widths[99] * HEIGHT / 101)
        units = np.arange(max(0, middle - 13), middle + 14, dtype=np.int64)
        return [int(u) for u in units[(rounded(advance_26(units[:, None], SIZES)) == widths).all(1)]]

    def choices(self, c):
        out = {}
        space = self.space.pen
        alone, led, trailed = self.spaced[c]
        for units in self.advances(str(c)):
            own = Choice(units)
            base = 10 * own.pen + 9 * space
            # (32 of f are 16 ligatures)
            if c != F and not kerns_to(32 * own.pen, 31, self.many[c]):
                continue
            for before in between(-420, 420):
                for after in kerns_to(base + 9 * before, 9, alone):
                    if rounded(base + space + 9 * before + (9 if letter(c) else 10) * after) == led \
                            and rounded(base + space + 10 * before + 9 * after) == trailed:
                        out[units, before, after] = Choice(units, before, after)
        return sorted(out.values(), key=Choice.key)

    def spaced_pair(self, a, b, A, B):
        """the pen of ten of a and b with spaces between, without their kern"""
        return 10 * A.pen + 10 * B.pen + 9 * self.space.pen + 9 * B.before + 9 * A.after

    def pair(self, p, q, P, Q):
        """the two kerns (p before q, q before p) that rebuild the pair's lines"""
        def one(a, b, A, B):
            return kerns_to(self.spaced_pair(a, b, A, B), times(a, b), self.pairs[a, b]) if (a, b) in self.pairs else [0]

        out = []
        for x in one(p, q, P, Q):
            for y in one(q, p, Q, P):
                if all((a, b) not in self.runs or rounded(10 * P.pen + 10 * Q.pen + times(a, b) * f + 9 * g) == self.runs[a, b]
                       for a, b, f, g in ((p, q, x, y), (q, p, y, x))):
                    out.append((x, y))
        return out

    def solved_apart(self, p, q):
        return (p, q) in self.left_out or (q, p) in self.left_out

    def choose(self):
        """each character's choice, and the pairs no whole-number kerns rebuild"""
        options = {c: self.choices(c) for c in self.chars}
        for c, found in options.items():
            if not found:
                raise SystemExit(f'{chr(c)!r}: no advance and space kerns rebuild its lines')
        use = {c: found[0] for c, found in options.items()}

        def off(chosen):
            """how many of these characters' pairs no kerns rebuild; a candidate that is two glyphs in the end counts as a pair"""
            at = {**use, **chosen}
            pairs = sum(not self.pair(c, d, at[c], at[d]) for c in chosen for d in self.chars if d != c and not self.solved_apart(c, d))
            return pairs + sum(not (self.one_glyph if s in JOINED else self.two_glyphs)(s, at[ord(s[0])], at[ord(s[1])]) for s in self.ligatures
                               if len(s) == 2 and s != 'ff' and (ord(s[0]) in chosen or ord(s[1]) in chosen))

        moved = True
        while moved:
            moved = False
            for c in self.chars:
                now = off({c: use[c]})
                if now and len(options[c]) > 1:
                    count, _, best = min((off({c: option}), i, option) for i, option in enumerate(options[c]))
                    if count < now:
                        use[c], moved = best, True
        failing = [(p, q) for i, p in enumerate(self.chars) for q in self.chars[i + 1:]
                   if not self.solved_apart(p, q) and not self.pair(p, q, use[p], use[q])]
        return use, failing

    def pair_kerns(self, use, settled):
        """{(left, right): kern in units}; `settled`: the kerns another recording picks among those the pair's lines allow"""
        fits = {}
        for i, p in enumerate(self.chars):
            for q in self.chars[i + 1:]:
                if not self.solved_apart(p, q):
                    fits[p, q] = self.pair(p, q, use[p], use[q])
        sure = {}
        for (p, q), found in fits.items():
            for key, at in (((p, q), 0), ((q, p), 1)):
                if len({pair[at] for pair in found}) == 1:
                    sure[key] = KERN[found[0][at]]

        def alike(key):
            """by character, the ones whose sure kerns are its own in at least four of five"""
            out = {}
            for c in self.chars:
                out[c] = []
                for d in self.chars:
                    both = [(sure.get(key(c, e)), sure.get(key(d, e))) for e in self.chars] if d != c else []
                    both = [(a, b) for a, b in both if a is not None and b is not None and (a or b)]
                    if len(both) >= 4 and 5 * sum(a == b for a, b in both) >= 4 * len(both):
                        out[c].append(d)
            return out

        left, right = alike(lambda c, e: (c, e)), alike(lambda c, e: (e, c))

        def votes(p, q, kern):
            return sum(sure.get((d, q)) == kern for d in left[p]) + sum(sure.get((p, d)) == kern for d in right[q])

        kerns = {}
        for (p, q), found in fits.items():
            if not found:
                continue
            for key, at in (((p, q), 0), ((q, p), 1)):
                if key in settled:
                    found = [pair for pair in found if KERN[pair[at]] == settled[key]]
                    if not found:
                        raise SystemExit(f'{chr(key[0])}{chr(key[1])}: its lines do not allow the kern {settled[key]}')
            x, y = min(((KERN[a], KERN[b]) for a, b in found),
                       key=lambda k: (-votes(p, q, k[0]) - votes(q, p, k[1]), abs(k[0]) + abs(k[1]), k))
            kerns[p, q], kerns[q, p] = x, y
        for c in self.chars:
            kerns[c, 32], kerns[32, c] = KERN[use[c].before], KERN[use[c].after]
            own = kerns_to(32 * use[c].pen, 31, self.many[c]) if c != F else []
            kerns[c, c] = min((KERN[k] for k in own), key=abs, default=0)
        kerns[32, 32] = min((KERN[k] for k in kerns_to(32 * self.space.pen, 31, self.many[32])), key=abs, default=0)
        # (an arrow is another glyph: only its characters the other way round kern)
        for b, a in self.arrows:
            a, b = ord(a), ord(b)
            if chr(a) + chr(b) not in self.arrows and (a, b) in self.pairs:
                found = kerns_to(self.spaced_pair(a, b, use[a], use[b]), times(a, b), self.pairs[a, b])
                kerns[a, b] = min((KERN[k] for k in found), key=abs, default=0)
        return kerns

    def sized(self, name, pens):
        return name not in self.sizes or bool((rounded(pens) == self.sizes[name]).all())

    def behind(self, p, q, P, Q, kern):
        """whether q before p with this kern rebuilds the reverse pair's line"""
        return p == q or (q, p) not in self.pairs or rounded(self.spaced_pair(q, p, Q, P) + times(q, p) * kern) == self.pairs[q, p]

    def two_glyphs(self, text, P, Q):
        """the kerns (size, p before q, q before p) with which a two-letter candidate is two glyphs"""
        if text == 'ff':
            return []
        p, q = ord(text[0]), ord(text[1])
        alone, run, spaced = self.ligatures[text]
        ends = 9 * self.space.pen + 9 * Q.before + 9 * P.after
        found = []
        for x in kerns_to(P.pen + Q.pen, 1, alone):
            base = 10 * P.pen + 10 * Q.pen + 10 * x
            if rounded(base + ends) != spaced:
                continue
            if not self.sized(text, advance_26(P.units, SIZES) + advance_26(Q.units, SIZES) + kern_26(KERN[x], SIZES)):
                continue
            found += [(abs(KERN[x]) + abs(KERN[y]), KERN[x], KERN[y]) for y in ([x] if p == q else kerns_to(base, 9, run))
                      if rounded(base + 9 * y) == run and self.behind(p, q, P, Q, y)]
        return found

    def one_glyph(self, text, P, Q):
        """(size, advance, self-kern) with which it is a glyph of its own"""
        alone, run, spaced = self.ligatures[text]
        ends = 9 * self.space.pen + 9 * Q.before + 9 * P.after
        middle = int(alone * HEIGHT / 101)
        found = []
        for units in self.advances(text) if text in self.sizes else range(middle - 9, middle + 10):
            pen = int(advance_26(units, 100))
            if rounded(pen) == alone and rounded(10 * pen + ends) == spaced:
                found += [(abs(KERN[y]), units, KERN[y]) for y in kerns_to(10 * pen, 9, run)]
        return found

    def solve_ligatures(self, use, kerns):
        """{ligature: (advance, self-kern)}, {(ligature, letter): kern}; the candidates that are two glyphs add to kerns"""
        ligatures, own = {}, {}
        for text in sorted((s for s in self.ligatures if len(s) == 2), key=lambda s: (s != 'ff', s)):
            p, q = ord(text[0]), ord(text[1])
            found = self.two_glyphs(text, use[p], use[q]) if text not in JOINED else []
            if found:
                _, kerns[p, q], kerns[q, p] = min(found)
            else:
                found = self.one_glyph(text, use[p], use[q])
                if not found:
                    raise SystemExit(f'{text}: neither kerns nor a glyph rebuild its lines')
                ligatures[text] = min(found)[1:]
                if (q, p) in self.pairs:  # (the letters the other way round are two glyphs)
                    back = kerns_to(self.spaced_pair(q, p, use[q], use[p]), times(q, p), self.pairs[q, p])
                    kerns[q, p] = min((KERN[k] for k in back), key=abs, default=0)
        for text in (s for s in self.ligatures if len(s) == 3):
            x = ord(text[2])
            pair = advance_26(ligatures['ff'][0], SIZES) + advance_26(use[x].units, SIZES)
            found = [k for k in range(-REACH, REACH + 1) if self.sized(text, pair + kern_26(k, SIZES))]
            if not found:
                raise SystemExit(f'{text}: no kern between ff and {text[2]} rebuilds its sizes')
            # (where the sizes leave several, or the letter's kern before f is one of several, the ones that rebuild its lines)
            alone, run, spaced = self.ligatures[text]
            ends = 9 * self.space.pen + 9 * use[F].after + 9 * use[x].before
            backs = [KERN[k] for k in kerns_to(self.spaced_pair(x, F, use[x], use[F]), times(x, F), self.pairs[x, F])] if (x, F) in self.pairs else []
            fits = []
            for back in [kerns.get((x, F), 0), *sorted(backs, key=abs)]:
                for k in sorted(found, key=abs):
                    one = int(advance_26(ligatures['ff'][0], 100)) + int(advance_26(use[x].units, 100)) + int(kern_26(k, 100))
                    if rounded(one) == alone and rounded(10 * one + 9 * int(kern_26(back, 100))) == run and rounded(10 * one + ends) == spaced:
                        fits.append((k, back))
            if fits:
                own['ff', x], kerns[x, F] = fits[0]
            else:
                own['ff', x] = min(found, key=abs)
        return ligatures, own

    def others(self):
        """the advances and self-kerns of the characters measured at size 100 only"""
        out = {}
        for c in self.one:
            if c == 32 or str(c) in self.sizes:
                continue
            middle = int(self.one[c] * HEIGHT / 101)
            found = [(abs(KERN[k]), abs(64 * self.one[c] - int(advance_26(u, 100))), u, KERN[k]) for u in range(max(0, middle - 13), middle + 14)
                     if rounded(int(advance_26(u, 100))) == self.one[c] for k in kerns_to(32 * int(advance_26(u, 100)), 31, self.many[c])]
            if found:
                out[c] = min(found)[2:]
        return out


def solve(recorded, sizes, arrows, settled=None):
    """recorded: (glyph1, glyph32, pairs, spaced, runs, ligatures) as builder_sans.read gives them; sizes: {code or ligature: the
    widths at TextSize 1 to 100}; settled: see pair_kerns. The values ({('a', code): advance, ('k', left, right): kern}), the ligatures, the kerns a
    ligature has of its own, and the pairs left without kerns."""
    weight = Weight(recorded, sizes, arrows)
    use, failing = weight.choose()
    kerns = weight.pair_kerns(use, settled or {})
    ligatures, own = weight.solve_ligatures(use, kerns)
    values = {('a', 32): weight.space.units, **{('a', c): choice.units for c, choice in use.items()}}
    for c, (units, kern) in weight.others().items():
        values['a', c], kerns[c, c] = units, kern
    values.update({('k', *key): kern for key, kern in kerns.items()})
    return values, ligatures, own, failing
