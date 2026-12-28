"""Find New Testament passages in Greek text."""

from bisect import bisect_right
from collections import defaultdict
import csv
from dataclasses import dataclass
from pathlib import Path
import re
import unicodedata

from rapidfuzz.distance import Levenshtein

EDITION = Path(__file__).with_name("data")
FILES = ("MAT MAR LUK JOH ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM "
         "HEB JAM 1PE 2PE 1JO 2JO 3JO JUD REV").split()
BOOKS = ("Matthew|Mark|Luke|John|Acts|Romans|1 Corinthians|2 Corinthians|Galatians|Ephesians|"
         "Philippians|Colossians|1 Thessalonians|2 Thessalonians|1 Timothy|2 Timothy|Titus|"
         "Philemon|Hebrews|James|1 Peter|2 Peter|1 John|2 John|3 John|Jude|Revelation").split("|")
FORMS = str.maketrans({"ς": "σ", "ϛ": "στ", "ȣ": "ου", "ϗ": "και"})
SEED = 8
SACRA = {
    "θσ": "θεοσ", "θυ": "θεου", "θω": "θεω", "θν": "θεον",
    "κσ": "κυριοσ", "κυ": "κυριου", "κω": "κυριω", "κν": "κυριον", "κε": "κυριε",
    "ισ": "ιησουσ", "ιυ": "ιησου", "ιν": "ιησουν",
    "χσ": "χριστοσ", "χυ": "χριστου", "χω": "χριστω", "χν": "χριστον",
    "πνα": "πνευμα", "πνσ": "πνευματοσ", "πνι": "πνευματι",
    "πηρ": "πατηρ", "πρσ": "πατροσ", "πρι": "πατρι", "πρα": "πατερα",
    "ιηλ": "ισραηλ", "ιλημ": "ιερουσαλημ",
}


def letters(text, expand=False):
    plain = unicodedata.normalize("NFKD", text).lower().translate(FORMS)
    if expand:
        words = re.findall("[α-ω]+", re.sub("[\u0300-\u036f]", "", plain))
        return "".join(SACRA.get(word, word) for word in words)
    return re.sub("[^α-ω]", "", plain)


def edition():
    for book, code in enumerate(FILES, 1):
        with (EDITION / f"{code}.csv").open(encoding="utf-8") as source:
            for row in csv.DictReader(source):
                yield (book, int(row["chapter"]), int(row["verse"])), row["text"]


def ranges(verses, last):
    result = []
    previous = None
    for book, chapter, verse in verses:
        if previous and previous[0] == book and (
            (chapter, verse) == (previous[1], previous[2] + 1)
            or (previous in last and (chapter, verse) == (previous[1] + 1, 1))
        ):
            end = str(verse) if chapter == start else f"{chapter}:{verse}"
            result[-1] = f"{first}–{end}"
        else:
            start = chapter
            first = f"{BOOKS[book - 1]} {chapter}:{verse}"
            result.append(first)
        previous = book, chapter, verse
    return result


def extend(query, ref):
    """Stop at the best anchored prefix so surrounding notes needn't match."""
    best = (0, 0, 0)
    prev = [-2 * j for j in range(len(ref) + 1)]
    for i, a in enumerate(query, 1):
        row = [-2 * i]
        for j, b in enumerate(ref, 1):
            row.append(max(prev[j - 1] + (2 if a == b else -3), prev[j] - 2, row[-1] - 2))
            if row[j] > best[0]:
                best = row[j], i, j
        if max(row) < best[0] - 12:
            break
        prev = row
    return best[1:]


@dataclass
class Match:
    begin: int
    end: int
    left: int
    right: int
    score: int = 0

    def refine(self, query, ref):
        a, b = extend(query[max(0, self.begin - 48):self.begin][::-1], ref[max(0, self.left - 48):self.left][::-1])
        self.begin -= a
        self.left -= b
        a, b = extend(query[self.end:self.end + 48], ref[self.right:self.right + 48])
        self.end += a
        self.right += b
        span = max(self.end - self.begin, self.right - self.left)
        errors = Levenshtein.distance(query[self.begin:self.end], ref[self.left:self.right])
        self.score = span - 2 * errors
        return self.score >= 26 and errors <= span * .27

    def overlap(self, other):
        return min(self.end, other.end) - max(self.begin, other.begin)

    def conflicts(self, other):
        overlap = self.overlap(other)
        if overlap <= 8:
            return False
        a, b = sorted((self, other), key=lambda m: m.begin)
        return (b.begin - a.begin < 8 or b.end - a.end < 8
                or abs(a.right - b.left - overlap) > 100)


class Locator:
    """Index the bundled Robinson–Pierpont text once for repeated searches."""

    def __init__(self, rows=None):
        if rows is None:
            rows = edition()
        self.refs, self.starts, parts = [], [], []
        offset = 0
        for ref, text in rows:
            if self.refs and ref[0] != self.refs[-1][0]:
                parts.append(" " * 100)
                offset += 100
            self.refs.append(ref)
            self.starts.append(offset)
            parts.append(letters(text))
            offset += len(parts[-1])
        self.last = {a for a, b in zip(self.refs, self.refs[1:]) if a[:2] != b[:2]}
        self.text = "".join(parts)
        self.index = defaultdict(list)
        for pos in range(0, len(self.text) - SEED + 1, 3):
            self.index[self.text[pos:pos + SEED]].append(pos)

    def candidates(self, query):
        """Chain nearby seeds by offset, allowing drift when a word changes length."""
        active = defaultdict(list)
        for i in range(len(query) - SEED + 1):
            hits = self.index.get(query[i:i + SEED])
            if not hits or len(hits) > 16:
                continue
            for j in hits:
                bucket = (j - i) // 16
                best, cost = None, 65
                for key in (bucket, bucket - 1, bucket + 1):
                    for m in active.get(key, ()):
                        x, y = i - m.end, j - m.right
                        if x > 64 or min(x, y) <= -SEED or (min(x, y) < 0 and x != y):
                            continue
                        gap = max(x, y) + 3 * abs(x - y)
                        if gap > 24 and Levenshtein.normalized_similarity(
                                query[m.end:i], self.text[m.right:j]) < .35:
                            continue
                        if gap < cost:
                            best, cost = m, gap
                if best:
                    active[(best.right - best.end) // 16].remove(best)
                    best.end, best.right = i + SEED, j + SEED
                else:
                    best = Match(i, i + SEED, j, j + SEED)
                active[bucket].append(best)
        for matches in active.values():
            for m in matches:
                if m.end - m.begin >= 21 and m.refine(query, self.text):
                    yield m

    def evidence(self, query, matches):
        positions = defaultdict(set)
        for m in matches:
            for op, _, _, start, end in Levenshtein.opcodes(query[m.begin:m.end], self.text[m.left:m.right]):
                if op != "equal":
                    continue
                for pos in range(m.left + start, m.left + end):
                    positions[self.refs[bisect_right(self.starts, pos) - 1]].add(pos)
        return {v: len(found) for v, found in positions.items()}

    def locate(self, text: str) -> dict:
        """Return ordered references, verse IDs, alternatives, short fragments and coverage."""
        query = letters(text, expand=True)
        choices = list(self.candidates(query))

        # Neighbouring text can distinguish repeated formulas in parallel passages.
        def rank(m):
            return m.score + 15 * any(
                (p.end <= m.begin and abs(p.right - m.left) < 24)
                or (m.end <= p.begin and abs(m.right - p.left) < 24)
                for p in choices
            )

        chosen, alternatives = [], []
        for m in sorted(choices, key=rank, reverse=True):
            other = next((p for p in chosen if m.conflicts(p)), None)
            if other:
                if rank(m) >= .9 * rank(other) and abs(m.left - other.left) > 48:
                    alternatives.append(m)
            elif chosen and m.score < 40 and all(
                m.right < p.left - 100 or p.right < m.left - 100 for p in chosen
            ):
                alternatives.append(m)
            else:
                chosen.append(m)
        ordered = sorted(chosen, key=lambda m: m.begin)
        counts = self.evidence(query, ordered)
        verses = list(counts)
        rivals = [v for v in self.evidence(query, alternatives) if v not in counts]
        coverage = sum(m.end - m.begin for m in ordered)
        coverage -= sum(max(0, a.overlap(b)) for a, b in zip(ordered, ordered[1:]))
        return dict(references=ranges(verses, self.last), verses=verses, alternatives=ranges(rivals, self.last),
                    fragments=ranges([v for v in verses if counts[v] < 8], self.last),
                    coverage=round(coverage / max(1, len(query)), 3))
