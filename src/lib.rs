//! Find New Testament references in Greek text.
//!
//! ```
//! let finder = greek_nt_finder::Locator::default();
//! let found = finder.locate("Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ.");
//! assert_eq!(found.references, ["Matthew 1:1"]);
//! ```

mod alignment;
mod greek;
mod words;

use alignment::{distance, equal_letters, extend};
use indexmap::IndexMap;
use std::collections::HashSet;
pub use words::{Match, Word};

const SPELLINGS: &str = include_str!(concat!(env!("OUT_DIR"), "/spellings.txt"));
const WORDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/words.bin"));
const VERSES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/verses.bin"));
const NAMES: [&str; 27] = [
    "Matthew",
    "Mark",
    "Luke",
    "John",
    "Acts",
    "Romans",
    "1 Corinthians",
    "2 Corinthians",
    "Galatians",
    "Ephesians",
    "Philippians",
    "Colossians",
    "1 Thessalonians",
    "2 Thessalonians",
    "1 Timothy",
    "2 Timothy",
    "Titus",
    "Philemon",
    "Hebrews",
    "James",
    "1 Peter",
    "2 Peter",
    "1 John",
    "2 John",
    "3 John",
    "Jude",
    "Revelation",
];
const SEED: usize = 8;

#[derive(Clone, Copy)]
struct Hit {
    begin: usize,
    end: usize,
    left: usize,
    right: usize,
    score: usize,
}

impl Hit {
    fn gap(&self, q: &[u8], text: &[u8], i: usize, j: usize) -> Option<isize> {
        let x = i as isize - self.end as isize;
        let y = j as isize - self.right as isize;
        if x > 64 || x.min(y) <= -(SEED as isize) || (x.min(y) < 0 && x != y) {
            return None;
        }
        let gap = x.max(y) + 3 * (x - y).abs();
        if gap > 64 {
            return None;
        }
        if gap > 24
            && distance(&q[self.end..i], &text[self.right..j]) * 100 > x.max(y) as usize * 65
        {
            return None;
        }
        Some(gap)
    }

    fn refine(mut self, q: &[u8], text: &[u8]) -> Option<Self> {
        let rev = |s: &[u8]| s.iter().rev().take(48).copied().collect::<Vec<_>>();
        let (a, b) = extend(&rev(&q[..self.begin]), &rev(&text[..self.left]));
        self.begin -= a;
        self.left -= b;
        let (a, b) = extend(
            &q[self.end..(self.end + 48).min(q.len())],
            &text[self.right..(self.right + 48).min(text.len())],
        );
        self.end += a;
        self.right += b;
        let span = (self.end - self.begin).max(self.right - self.left);
        let errors = distance(&q[self.begin..self.end], &text[self.left..self.right]);
        self.score = span.saturating_sub(2 * errors);
        (self.score >= 26 && errors * 100 <= span * 27).then_some(self)
    }

    fn overlap(&self, p: &Self) -> usize {
        self.end.min(p.end).saturating_sub(self.begin.max(p.begin))
    }

    fn conflicts(&self, p: &Self) -> bool {
        let overlap = self.overlap(p);
        if overlap <= 8 {
            return false;
        }
        let (a, b) = if self.begin <= p.begin {
            (self, p)
        } else {
            (p, self)
        };
        b.begin < a.begin + 8 || b.end < a.end + 8 || a.right.abs_diff(b.left + overlap) > 100
    }

    fn continues(&self, p: &Self) -> bool {
        self.end <= p.begin && self.right.abs_diff(p.left) < 24
    }
}

/// Book, chapter and verse, with books numbered from Matthew = 1 to Revelation = 27.
pub type Verse = [u8; 3];

/// Where the input quotes a verse, from its first to its last matching letter.
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    /// Single verse, such as `John 1:1`.
    pub reference: String,
    pub verse: Verse,
    /// Byte offset of the first matching letter.
    pub start: usize,
    /// Byte offset just past the last matching letter.
    pub end: usize,
}

struct Span {
    verse: usize,
    start: usize,
    end: usize,
    last: usize,
}

/// Passages found by [`Locator::locate`].
#[derive(Clone, Debug, PartialEq)]
pub struct Matches {
    /// Reference ranges in reading order, such as `John 1:1–3`.
    pub references: Vec<String>,
    /// Distinct verses in reading order.
    pub verses: Vec<Verse>,
    /// Location of each verse in reading order, with one entry per quotation.
    pub positions: Vec<Position>,
    /// The edition's words in reading order, listed once per quotation.
    pub words: Vec<Word>,
    /// Close competing matches or short isolated passages to review.
    pub alternatives: Vec<String>,
    /// Reported verses supported by fewer than eight matching letters.
    pub fragments: Vec<String>,
    /// Fraction of the normalized input inside matched spans.
    pub coverage: f64,
}

/// A word of the edition and its place among the letters.
struct Token {
    start: usize,
    end: usize,
    text: &'static str,
}

/// Searchable index of the bundled edition. Build it once with
/// [`Locator::default`] and reuse it.
pub struct Locator {
    text: Vec<u8>,
    words: Vec<Token>,
    seeds: Vec<u64>,
    starts: Vec<usize>,
    refs: Vec<Verse>,
}

// Pack eight five-bit letters and a 24-bit text offset in one sorted entry.
fn key(word: &[u8]) -> u64 {
    word.iter().fold(0u64, |k, &letter| k << 5 | letter as u64) << 24
}

impl Default for Locator {
    fn default() -> Self {
        let spellings: Vec<_> = SPELLINGS
            .lines()
            .map(|word| (word, greek::letters(word, false).0))
            .collect();
        let mut ids = WORDS
            .as_chunks::<2>()
            .0
            .iter()
            .map(|id| u16::from_le_bytes(*id) as usize);
        let mut text = Vec::new();
        let mut words = Vec::with_capacity(WORDS.len() / 2);
        let mut starts = Vec::new();
        let mut refs: Vec<Verse> = Vec::new();
        for &[count, book, chapter, verse] in VERSES.as_chunks::<4>().0 {
            if refs.last().is_some_and(|last| last[0] != book) {
                text.extend([0; 100]);
            }
            starts.push(text.len());
            refs.push([book, chapter, verse]);
            for id in ids.by_ref().take(count as usize) {
                let (spelling, letters) = &spellings[id];
                let start = text.len();
                text.extend(letters);
                words.push(Token {
                    start,
                    end: text.len(),
                    text: spelling,
                });
            }
        }
        let mut seeds: Vec<_> = text
            .windows(SEED)
            .enumerate()
            .step_by(3)
            .map(|(pos, w)| key(w) | pos as u64)
            .collect();
        seeds.sort_unstable();
        Self {
            text,
            words,
            seeds,
            starts,
            refs,
        }
    }
}

impl Locator {
    fn candidates(&self, q: &[u8]) -> Vec<Hit> {
        let mut active: IndexMap<isize, Vec<Hit>> = IndexMap::new();
        for (i, w) in q.windows(SEED).enumerate() {
            let k = key(w);
            let lo = self.seeds.partition_point(|&s| s < k);
            let count = self.seeds[lo..]
                .iter()
                .take(17)
                .take_while(|&&s| s < k + (1 << 24))
                .count();
            if count > 16 {
                continue;
            }
            for entry in &self.seeds[lo..lo + count] {
                let j = (entry & 0xffffff) as usize;
                let bucket = (j as isize - i as isize).div_euclid(16);
                let mut best = None;
                let mut cost = 65;
                for b in [bucket, bucket - 1, bucket + 1] {
                    if let Some(hits) = active.get(&b) {
                        let first = hits.partition_point(|m| m.end + 64 < i);
                        for (n, m) in hits.iter().enumerate().skip(first) {
                            // Bound traceback memory even when a whole book is pasted.
                            if i - m.begin >= 2048 {
                                continue;
                            }
                            if let Some(gap) = m.gap(q, &self.text, i, j)
                                && gap < cost
                            {
                                best = Some((b, n));
                                cost = gap;
                            }
                        }
                    }
                }
                let mut hit = if let Some((b, n)) = best {
                    active[&b].remove(n)
                } else {
                    Hit {
                        begin: i,
                        end: i,
                        left: j,
                        right: j,
                        score: 0,
                    }
                };
                hit.end = i + SEED;
                hit.right = j + SEED;
                active.entry(bucket).or_default().push(hit);
            }
        }
        active
            .into_values()
            .flatten()
            .filter(|m| m.end - m.begin >= 21)
            .filter_map(|m| m.refine(q, &self.text))
            .collect()
    }

    fn evidence(&self, q: &[u8], matches: &[Hit]) -> (IndexMap<usize, usize>, Vec<Span>) {
        let mut counts = IndexMap::new();
        let mut spans: Vec<Span> = Vec::new();
        let mut seen = HashSet::new();
        for m in matches {
            let mut verse = self.verse_at(m.left);
            for (x, y) in equal_letters(&q[m.begin..m.end], &self.text[m.left..m.right]) {
                let (at, pos) = (m.begin + x, m.left + y);
                while verse + 1 < self.starts.len() && self.starts[verse + 1] <= pos {
                    verse += 1;
                }
                // Long passages split into overlapping hits, sometimes inside a verse.
                let open = spans
                    .iter_mut()
                    .rev()
                    .find(|s| s.verse == verse && (at < s.end || at < s.end + 64 && pos > s.last));
                if let Some(span) = open {
                    span.start = span.start.min(at);
                    span.end = span.end.max(at + 1);
                    span.last = span.last.max(pos);
                } else {
                    spans.push(Span {
                        verse,
                        start: at,
                        end: at + 1,
                        last: pos,
                    });
                }
                if seen.insert(pos) {
                    *counts.entry(verse).or_default() += 1;
                }
            }
        }
        spans.sort_by_key(|s| s.start);
        (counts, spans)
    }

    fn verse_at(&self, pos: usize) -> usize {
        self.starts.partition_point(|&start| start <= pos) - 1
    }

    fn label(&self, id: usize) -> String {
        let [book, chapter, verse] = self.refs[id];
        format!("{} {chapter}:{verse}", NAMES[book as usize - 1])
    }

    fn ranges(&self, ids: impl Iterator<Item = usize>) -> Vec<String> {
        let mut results = Vec::new();
        let mut ids = ids.peekable();
        while let Some(start) = ids.next() {
            let [book, chapter, _] = self.refs[start];
            let mut end = start;
            while let Some(&next) = ids.peek() {
                let [_, c, v] = self.refs[end];
                if next != end + 1
                    || !(self.refs[next] == [book, c, v + 1] || self.refs[next] == [book, c + 1, 1])
                {
                    break;
                }
                end = next;
                ids.next();
            }
            let mut label = self.label(start);
            if end != start {
                let [_, c, v] = self.refs[end];
                if c == chapter {
                    label += &format!("–{v}");
                } else {
                    label += &format!("–{c}:{v}");
                }
            }
            results.push(label);
        }
        results
    }

    /// Find the passages in one document.
    pub fn locate(&self, text: &str) -> Matches {
        let (q, sources) = greek::letters(text, true);
        let hits = self.candidates(&q);
        let mut ranked: Vec<_> = hits
            .iter()
            .map(|m| {
                let bonus = hits.iter().any(|p| m.continues(p) || p.continues(m));
                (m.score + 15 * usize::from(bonus), *m)
            })
            .collect();
        ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let mut chosen: Vec<(usize, Hit)> = Vec::new();
        let mut alternatives = Vec::new();
        for (score, m) in ranked {
            if let Some((rank, p)) = chosen.iter().find(|(_, p)| m.conflicts(p)) {
                if score * 10 >= rank * 9 && m.left.abs_diff(p.left) > 48 {
                    alternatives.push(m);
                }
            } else if !chosen.is_empty()
                && m.score < 40
                && chosen
                    .iter()
                    .all(|(_, p)| m.right + 100 < p.left || p.right + 100 < m.left)
            {
                alternatives.push(m);
            } else {
                chosen.push((score, m));
            }
        }
        let mut ordered: Vec<_> = chosen.into_iter().map(|(_, m)| m).collect();
        ordered.sort_by_key(|m| m.begin);
        let (counts, spans) = self.evidence(&q, &ordered);
        let (rivals, _) = self.evidence(&q, &alternatives);
        let covered = ordered.iter().map(|m| m.end - m.begin).sum::<usize>()
            - ordered
                .windows(2)
                .map(|w| w[0].overlap(&w[1]))
                .sum::<usize>();
        let fragments = counts.iter().filter(|(_, n)| **n < 8).map(|(&i, _)| i);
        let alternatives = rivals.keys().filter(|v| !counts.contains_key(*v)).copied();
        let coverage = covered as f64 / q.len().max(1) as f64;
        Matches {
            references: self.ranges(counts.keys().copied()),
            verses: counts.keys().map(|&i| self.refs[i]).collect(),
            positions: spans
                .iter()
                .map(|s| Position {
                    reference: self.label(s.verse),
                    verse: self.refs[s.verse],
                    start: sources[s.start].start,
                    end: sources[s.end - 1].end,
                })
                .collect(),
            words: self.align_words(
                text,
                ordered.iter().map(|m| {
                    let bytes = sources[m.begin].start..sources[m.end - 1].end;
                    (bytes, m.left..m.right)
                }),
            ),
            fragments: self.ranges(fragments),
            alternatives: self.ranges(alternatives),
            coverage: (coverage * 1000.).round_ties_even() / 1000.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    const FIRST: &str = "Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.";
    const THIRD: &str = "Πάντα δι’ αὐτοῦ ἐγένετο, καὶ χωρὶς αὐτοῦ ἐγένετο οὐδὲ ἓν ὃ γέγονεν.";
    const LAW: &str =
        "Ὅτι ὁ νόμος διὰ Μωϋσέως ἐδόθη, ἡ χάρις καὶ ἡ ἀλήθεια διὰ Ἰησοῦ χριστοῦ ἐγένετο.";

    static LOCATOR: LazyLock<Locator> = LazyLock::new(Locator::default);

    fn references(text: &str) -> Vec<String> {
        LOCATOR.locate(text).references
    }

    #[test]
    fn edition_boundaries() {
        let locator = &*LOCATOR;
        assert_eq!(locator.refs.len(), 7953);
        assert_eq!(locator.refs[0], [1, 1, 1]);
        assert_eq!(locator.refs.last(), Some(&[27, 22, 21]));
        let ids = [[5, 8, 36], [5, 8, 38], [5, 8, 39], [5, 8, 40], [5, 9, 1]];
        let positions = ids.map(|v| locator.refs.iter().position(|r| *r == v).unwrap());
        assert_eq!(
            locator.ranges(positions.into_iter()),
            ["Acts 8:36", "Acts 8:38–9:1"]
        );
    }

    #[test]
    fn partial_verses_abbreviations_and_spelling() {
        assert_eq!(
            references(
                "ο λογος ην προς τον θν και θς ην ο λογος ουτος ην εν αρχη προς τον θν παντα δι αυτου εγαινετο"
            ),
            ["John 1:1–3"]
        );
    }

    #[test]
    fn omissions_and_discontinuous_passages() {
        let notes = "σχόλιον".repeat(30);
        assert_eq!(
            references(&format!("{FIRST} {THIRD} {notes} {LAW}")),
            ["John 1:1", "John 1:3", "John 1:17"]
        );
        assert_eq!(
            references(&format!("{LAW} {FIRST}")),
            ["John 1:17", "John 1:1"]
        );
    }

    #[test]
    fn short_boundary_fragment() {
        let found = LOCATOR.locate(&format!("θεόν. {THIRD}"));
        assert_eq!(found.references, ["John 1:2–3"]);
        assert_eq!(found.fragments, ["John 1:2"]);
    }

    fn quotations(text: &str) -> Vec<(String, &str)> {
        let positions = LOCATOR.locate(text).positions;
        positions
            .into_iter()
            .map(|p| (p.reference, &text[p.start..p.end]))
            .collect()
    }

    #[test]
    fn positions_slice_the_input() {
        let first = FIRST.trim_end_matches('.');
        let third = THIRD.trim_end_matches('.');
        let notes = "σχόλια ".repeat(30);
        assert_eq!(
            quotations(&format!("[1] {FIRST} {notes}{THIRD} {notes}{FIRST}")),
            [
                ("John 1:1", first),
                ("John 1:3", third),
                ("John 1:1", first)
            ]
            .map(|(label, quote)| (label.to_string(), quote))
        );
        assert_eq!(
            quotations("ο λογος ην προς τον θν και θς ην ο λογος. ουτος ην εν αρχη προς τον θ̅ν̅."),
            [
                ("John 1:1", "ο λογος ην προς τον θν και θς ην ο λογος"),
                ("John 1:2", "ουτος ην εν αρχη προς τον θ̅ν̅"),
            ]
            .map(|(label, quote)| (label.to_string(), quote))
        );
    }

    #[test]
    fn positions_cover_whole_books() {
        for csv in [
            include_str!("../data/MAR.csv"),
            include_str!("../data/JOH.csv"),
            include_str!("../data/REV.csv"),
        ] {
            let verses: Vec<_> = csv
                .lines()
                .skip(1)
                .map(|row| row.splitn(3, ',').nth(2).unwrap())
                .collect();
            let text = verses.join("\n");
            let found = quotations(&text);
            assert_eq!(found.len(), verses.len());
            for ((label, quote), verse) in found.iter().zip(verses) {
                assert_eq!(
                    greek::letters(quote, false).0,
                    greek::letters(verse, false).0,
                    "{label}"
                );
            }
        }
    }

    #[test]
    fn identical_passages() {
        let found = LOCATOR.locate("Ὅπου ὁ σκώληξ αὐτῶν οὐ τελευτᾷ, καὶ τὸ πῦρ οὐ σβέννυται.");
        let mut all = [found.references, found.alternatives].concat();
        all.sort();
        assert_eq!(all, ["Mark 9:44", "Mark 9:46", "Mark 9:48"]);
    }

    #[test]
    fn no_evidence() {
        for text in ["", "no Greek here", "και ειπεν", &"σημείωσις".repeat(70)] {
            assert!(references(text).is_empty());
        }
    }
}
