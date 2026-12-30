use crate::{
    Locator, Verse,
    alignment::{distance, equal_letters},
    greek::{code, contractions, letters, spell},
};
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;

const MAX_WORD: usize = 24;
// Alignment costs of starting and lengthening a gap, and of a word boundary on one side only.
const OPEN: u32 = 2;
const EXTEND: u32 = 2;
const CLASH: u32 = 3;

/// How the input spells a word of the edition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// The same letters, or an abbreviation of the word.
    Same,
    /// A spelling that sounds alike, such as `ι` for `ει`.
    Spelling,
    /// Another word or form.
    Different,
    /// No counterpart in the input.
    Missing,
}

/// A word of the edition and the input that stands for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub verse: Verse,
    /// The edition's word in its original spelling.
    pub text: &'static str,
    /// Byte offset of the first letter. A missing word starts and ends where it would stand.
    pub start: usize,
    /// Byte offset just past the last letter.
    pub end: usize,
    pub matched: Match,
    /// A line break in or beside this word could not be placed with confidence.
    pub uncertain: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Gap {
    None,
    Space,
    Line,
}

struct Page {
    letters: Vec<u8>,
    sources: Vec<Range<usize>>,
    /// What precedes each letter, and what follows the last one.
    gaps: Vec<Gap>,
}

impl Page {
    fn new(text: &str) -> Self {
        let (letters, sources) = letters(text, false);
        let inner = sources
            .windows(2)
            .map(|pair| match text.get(pair[0].end..pair[1].start) {
                None | Some("") => Gap::None,
                Some(gap) if gap.contains(['\n', '\r']) => Gap::Line,
                Some(_) => Gap::Space,
            });
        let gaps = std::iter::once(Gap::Line)
            .chain(inner)
            .chain([Gap::Line])
            .collect();
        Self {
            letters,
            sources,
            gaps,
        }
    }

    fn token_start(&self, at: usize) -> usize {
        let from = at.saturating_sub(MAX_WORD);
        (from..=at)
            .rev()
            .find(|&x| self.gaps[x] != Gap::None)
            .unwrap_or(at)
    }

    fn token_end(&self, at: usize) -> usize {
        (at..self.gaps.len().min(at + MAX_WORD))
            .find(|&x| self.gaps[x] != Gap::None)
            .unwrap_or(at)
    }
}

/// A stretch of the input that follows the edition without a jump.
struct Passage {
    page: Range<usize>,
    text: Range<usize>,
    /// Word starts of the edition inside long runs of equal letters.
    cuts: Vec<(usize, usize)>,
}

/// A word of the edition with the input letters aligned to it.
struct Entry {
    word: usize,
    page: Range<usize>,
    matched: Match,
    uncertain: bool,
}

impl Locator {
    pub(crate) fn align_words(
        &self,
        text: &str,
        hits: impl Iterator<Item = (Range<usize>, Range<usize>)>,
    ) -> Vec<Word> {
        let page = Page::new(text);
        let mut entries: Vec<Entry> = Vec::new();
        for passage in self.passages(&page, hits) {
            let mut next = self.entries(&page, passage).into_iter().peekable();
            while let (Some(last), Some(first)) = (entries.last(), next.peek())
                && first.page.start < last.page.end
            {
                if last.matched == Match::Same {
                    next.next();
                } else {
                    entries.pop();
                }
            }
            while entries.last().is_some_and(|e| e.matched == Match::Missing) {
                entries.pop();
            }
            entries.extend(next.skip_while(|e| e.matched == Match::Missing));
        }
        entries
            .into_iter()
            .map(|entry| {
                let token = &self.words[entry.word];
                let start = page.sources[entry.page.start].start;
                Word {
                    verse: self.refs[self.verse_at(token.start)],
                    text: token.text,
                    start,
                    end: if entry.page.is_empty() {
                        start
                    } else {
                        page.sources[entry.page.end - 1].end
                    },
                    matched: entry.matched,
                    uncertain: entry.uncertain,
                }
            })
            .collect()
    }

    fn word_at(&self, pos: usize) -> usize {
        self.words.partition_point(|w| w.start <= pos) - 1
    }

    fn starts_word(&self, pos: usize) -> bool {
        self.words.binary_search_by_key(&pos, |w| w.start).is_ok()
    }

    fn ends_word(&self, pos: usize) -> bool {
        self.words[self.word_at(pos - 1)].end == pos
    }

    fn passages(
        &self,
        page: &Page,
        hits: impl Iterator<Item = (Range<usize>, Range<usize>)>,
    ) -> Vec<Passage> {
        let mut passages: Vec<Passage> = Vec::new();
        for (bytes, text) in hits {
            let letters = page.sources.partition_point(|s| s.start < bytes.start)
                ..page.sources.partition_point(|s| s.start < bytes.end);
            let cuts = self.cuts(page, &letters, &text);
            match passages.last_mut() {
                Some(last) if self.follows(page, last, &letters, &text) => {
                    let (x, y) = last.cuts.last().copied().unwrap_or_default();
                    last.cuts
                        .extend(cuts.into_iter().filter(|cut| cut.0 > x && cut.1 > y));
                    last.page.end = letters.end;
                    last.text.end = text.end;
                }
                _ => passages.push(Passage {
                    page: letters,
                    text,
                    cuts,
                }),
            }
        }
        for p in &mut passages {
            p.page = page.token_start(p.page.start)..page.token_end(p.page.end);
            p.text = self.words[self.word_at(p.text.start)].start
                ..self.words[self.word_at(p.text.end - 1)].end;
        }
        passages
    }

    fn follows(
        &self,
        page: &Page,
        last: &Passage,
        letters: &Range<usize>,
        text: &Range<usize>,
    ) -> bool {
        if letters.end <= last.page.end
            || text.end <= last.text.end
            || text.start <= last.text.start
        {
            return false;
        }
        let extra = letters.start as isize - last.page.end as isize;
        let omitted = text.start as isize - last.text.end as isize;
        if extra <= 8 && omitted >= extra {
            omitted - extra < 24 || self.verse_at(last.text.end - 1) >= self.verse_at(text.start)
        } else if extra < 0 {
            extra - omitted < 24
        } else if omitted <= 8 {
            omitted >= -8 && extra < 64
        } else {
            let longest = extra.max(omitted) as usize;
            longest <= 64
                && distance(
                    &page.letters[last.page.end..letters.start],
                    &self.text[last.text.end..text.start],
                ) * 100
                    <= longest * 65
        }
    }

    fn cuts(
        &self,
        page: &Page,
        letters: &Range<usize>,
        text: &Range<usize>,
    ) -> Vec<(usize, usize)> {
        let pairs = equal_letters(&page.letters[letters.clone()], &self.text[text.clone()]);
        let mut cuts = Vec::new();
        let mut from = letters.start;
        for run in pairs.chunk_by(|a, b| b.0 == a.0 + 1 && b.1 == a.1 + 1) {
            let (x, y) = (letters.start + run[0].0, text.start + run[0].1);
            // Bound the alignment table when long stretches lack a clear run.
            let margin = if x - from > 1000 { 2 } else { 8 };
            let inner = y + margin..(y + run.len()).saturating_sub(margin);
            let first = self.words.partition_point(|w| w.start < inner.start);
            for word in self.words[first..]
                .iter()
                .take_while(|w| w.start <= inner.end)
            {
                from = x + word.start - y;
                cuts.push((from, word.start));
            }
        }
        cuts
    }

    fn entries(&self, page: &Page, passage: Passage) -> Vec<Entry> {
        let Passage {
            page: xs,
            text: ys,
            cuts,
        } = passage;
        let first = self.word_at(ys.start);
        let count = self.word_at(ys.end - 1) + 1 - first;
        let mut entries: Vec<_> = (first..first + count)
            .map(|word| Entry {
                word,
                page: 0..0,
                matched: Match::Missing,
                uncertain: false,
            })
            .collect();
        // The edition position of each input letter that matches exactly.
        let mut owners = vec![None; xs.len()];
        let (mut x, mut y) = (xs.start, ys.start);
        for (next_x, next_y) in cuts.into_iter().chain([(xs.end, ys.end)]) {
            for (spot, letters) in self.align(page, x..next_x, y..next_y) {
                let entry = &mut entries[self.word_at(spot.start) - first];
                if entry.page.is_empty() {
                    entry.page = letters.clone();
                }
                entry.page.end = letters.end;
                if spot.len() > 1 || page.letters[letters.start] == self.text[spot.start] {
                    let last = letters.len() - 1;
                    for (n, x) in letters.enumerate() {
                        owners[x - xs.start] = Some(if n == last {
                            spot.end - 1
                        } else {
                            spot.start + n
                        });
                    }
                }
            }
            (x, y) = (next_x, next_y);
        }
        self.claim_edges(page, &xs, &mut entries);
        for entry in &mut entries {
            if self.is_stray(page, entry) {
                entry.page = 0..0;
            }
        }
        self.claim_edges(page, &xs, &mut entries);
        for entry in &mut entries {
            if !entry.page.is_empty() {
                entry.matched = self.compare(&page.letters[entry.page.clone()], entry.word);
            }
        }
        while entries
            .last()
            .is_some_and(|e| !self.anchors(page, e, false))
        {
            entries.pop();
        }
        let first = entries.iter().position(|e| self.anchors(page, e, true));
        entries.drain(..first.unwrap_or(entries.len()));
        self.mark_uncertain(page, &owners, xs.start, &mut entries);
        entries
    }

    /// Whether a word holds only a few letters from the middle of a longer token.
    fn is_stray(&self, page: &Page, entry: &Entry) -> bool {
        let token = &self.words[entry.word];
        let Range { start, end } = entry.page;
        2 * (end - start) < token.end - token.start
            && (page.gaps[start] == Gap::None || page.gaps[end] == Gap::None)
    }

    /// Give each word the unaligned letters that share its token.
    fn claim_edges(&self, page: &Page, xs: &Range<usize>, entries: &mut [Entry]) {
        let filled: Vec<_> = (0..entries.len())
            .filter(|&i| !entries[i].page.is_empty())
            .collect();
        for (n, &i) in filled.iter().enumerate() {
            let next = filled
                .get(n + 1)
                .map_or(xs.end, |&next| entries[next].page.start);
            let end = &mut entries[i].page.end;
            while *end < next && page.gaps[*end] == Gap::None {
                *end += 1;
            }
            let end = *end;
            if let Some(&next) = filled.get(n + 1) {
                let start = &mut entries[next].page.start;
                while *start > end && page.gaps[*start] == Gap::None {
                    *start -= 1;
                }
            }
        }
        if let Some(&i) = filled.first() {
            let start = &mut entries[i].page.start;
            while *start > xs.start && page.gaps[*start] == Gap::None {
                *start -= 1;
            }
        }
        let mut next = xs.end;
        for entry in entries.iter_mut().rev() {
            if entry.page.is_empty() {
                entry.page = next..next;
            }
            next = entry.page.start;
        }
    }

    fn compare(&self, found: &[u8], word: usize) -> Match {
        let token = &self.words[word];
        let expected = &self.text[token.start..token.end];
        if found == expected {
            return Match::Same;
        }
        let short = contractions(expected);
        if short.iter().any(|short| short == found) {
            return Match::Same;
        }
        let adscript = letters(&with_adscript(token.text), false).0;
        let heard = sound(found);
        let alike = [expected, &adscript]
            .into_iter()
            .chain(short.iter().map(Vec::as_slice))
            .chain(contractions(&adscript).iter().map(Vec::as_slice))
            .any(|word| sound(word) == heard);
        if alike {
            Match::Spelling
        } else {
            Match::Different
        }
    }

    /// Whether a word is close enough to the edition to begin or end a passage.
    fn anchors(&self, page: &Page, entry: &Entry, begins: bool) -> bool {
        let found = &page.letters[entry.page.clone()];
        let token = &self.words[entry.word];
        let expected = &self.text[token.start..token.end];
        match entry.matched {
            Match::Same | Match::Spelling => true,
            Match::Missing => false,
            Match::Different if begins && page.gaps[entry.page.start] == Gap::Line => {
                expected.ends_with(found) || similar(found, expected)
            }
            Match::Different if !begins && page.gaps[entry.page.end] == Gap::Line => {
                expected.starts_with(found) || similar(found, expected)
            }
            Match::Different => similar(found, expected),
        }
    }

    fn mark_uncertain(
        &self,
        page: &Page,
        owners: &[Option<usize>],
        origin: usize,
        entries: &mut [Entry],
    ) {
        let (Some(first), Some(last)) = (entries.first(), entries.last()) else {
            return;
        };
        let xs = first.page.start..last.page.end;
        for at in (xs.start..=xs.end).filter(|&x| page.gaps[x] == Gap::Line) {
            let before = (at > xs.start).then(|| owners[at - 1 - origin]);
            let after = (at < xs.end).then(|| owners[at - origin]);
            let ends = |y: Option<usize>| y.is_some_and(|y| self.ends_word(y + 1));
            let starts = |y: Option<usize>| y.is_some_and(|y| self.starts_word(y));
            let certain = match (before, after) {
                (Some(Some(a)), Some(Some(b))) if b == a + 1 => true,
                (Some(a), Some(b)) => ends(a) && starts(b),
                (Some(a), None) => ends(a),
                (None, Some(b)) => starts(b),
                (None, None) => true,
            };
            if !certain {
                let from = entries.partition_point(|e| e.page.end < at);
                for entry in entries[from..]
                    .iter_mut()
                    .take_while(|e| e.page.start <= at)
                {
                    entry.uncertain = true;
                }
            }
        }
    }

    /// Aligned letters of the edition and the input. An abbreviation pairs with its whole word.
    fn align(
        &self,
        page: &Page,
        xs: Range<usize>,
        ys: Range<usize>,
    ) -> Vec<(Range<usize>, Range<usize>)> {
        let (q, r) = (&page.letters[xs.clone()], &self.text[ys.clone()]);
        if q == r {
            return ys.zip(xs).map(|(y, x)| (y..y + 1, x..x + 1)).collect();
        }
        let width = q.len() + 1;
        let first = self.word_at(ys.start);
        let words =
            &self.words[first..first + self.words[first..].partition_point(|w| w.start < ys.end)];
        let (mut starts, mut ends) = (vec![false; r.len() + 1], vec![None; r.len() + 1]);
        for word in words {
            starts[word.start - ys.start] = true;
            ends[word.end - ys.start] = Some(word);
        }
        starts[r.len()] = true;
        let broken: Vec<_> = page.gaps[xs.start..=xs.end]
            .iter()
            .map(|gap| *gap != Gap::None)
            .collect();
        let mut trace = vec![Step::default(); width * (r.len() + 1)];
        // Costs of the best path to each cell, and of the best one that omits its last edition letter.
        let mut row = vec![0u32; width];
        let mut omit = vec![u32::MAX / 2; width];
        // Costs at the start of the current word.
        let mut opened: Vec<u32> = Vec::new();
        for y in 0..=r.len() {
            let previous = row.clone();
            let edge = |at: bool| u32::from(!at);
            let mut insert = u32::MAX / 2;
            let forms = ends[y].map_or(Vec::new(), |word| {
                contractions(&self.text[word.start..word.end])
            });
            for x in 0..width {
                let step = &mut trace[y * width + x];
                let mut pair = if x + y == 0 { 0 } else { u32::MAX / 2 };
                if y > 0 {
                    if x > 0 {
                        let gap = page.gaps[xs.start + x - 1];
                        let clash = gap != Gap::Line && starts[y - 1] != (gap == Gap::Space);
                        pair = previous[x - 1]
                            + substitution(q[x - 1], r[y - 1])
                            + CLASH * u32::from(clash);
                    }
                    let open = previous[x] + OPEN + edge(starts[y - 1]);
                    step.omits_more = omit[x] < open;
                    omit[x] = omit[x].min(open) + EXTEND;
                    for form in &forms {
                        if x >= form.len() && q[..x].ends_with(form) {
                            let from = x - form.len();
                            let inside = broken[from + 1..x].contains(&true);
                            let cost = opened[from]
                                + edge(broken[from])
                                + edge(broken[x])
                                + u32::from(inside);
                            if cost < pair {
                                pair = cost;
                                step.contraction = form.len() as u8;
                            }
                        }
                    }
                }
                if x > 0 {
                    let open = row[x - 1] + OPEN + edge(broken[x - 1]);
                    step.inserts_more = insert < open;
                    let clash = broken[x - 1] && !starts[y];
                    insert = insert.min(open) + EXTEND + CLASH * u32::from(clash);
                }
                let omitted = omit[x] + edge(starts[y]);
                let inserted = insert + edge(broken[x]);
                row[x] = pair.min(omitted).min(inserted);
                step.kind = if row[x] == pair {
                    Kind::Pair
                } else if row[x] == omitted {
                    Kind::Omit
                } else {
                    Kind::Insert
                };
            }
            if starts[y] {
                opened.clone_from(&row);
            }
        }
        let mut pairs = Vec::new();
        let (mut x, mut y) = (q.len(), r.len());
        let mut kind = trace[y * width + x].kind;
        while x + y > 0 {
            let step = trace[y * width + x];
            match kind {
                Kind::Pair if step.contraction > 0 => {
                    let length = step.contraction as usize;
                    let start = ends[y].unwrap().start;
                    pairs.push((start..ys.start + y, xs.start + x - length..xs.start + x));
                    x -= length;
                    y = start - ys.start;
                }
                Kind::Pair => {
                    x -= 1;
                    y -= 1;
                    pairs.push((
                        ys.start + y..ys.start + y + 1,
                        xs.start + x..xs.start + x + 1,
                    ));
                }
                Kind::Omit => y -= 1,
                Kind::Insert => x -= 1,
            }
            let more = match kind {
                Kind::Pair => false,
                Kind::Omit => step.omits_more,
                Kind::Insert => step.inserts_more,
            };
            if !more {
                kind = trace[y * width + x].kind;
            }
        }
        pairs.reverse();
        pairs
    }
}

#[derive(Clone, Copy, Default)]
enum Kind {
    #[default]
    Pair,
    Omit,
    Insert,
}

#[derive(Clone, Copy, Default)]
struct Step {
    kind: Kind,
    omits_more: bool,
    inserts_more: bool,
    contraction: u8,
}

fn substitution(a: u8, b: u8) -> u32 {
    const ETA: u8 = code('η');
    const IOTA: u8 = code('ι');
    const OMICRON: u8 = code('ο');
    const UPSILON: u8 = code('υ');
    const OMEGA: u8 = code('ω');
    match (a, b) {
        _ if a == b => 0,
        (ETA | IOTA | UPSILON, ETA | IOTA | UPSILON) => 2,
        (OMICRON | OMEGA, OMICRON | OMEGA) => 2,
        _ => 4,
    }
}

fn similar(found: &[u8], expected: &[u8]) -> bool {
    distance(found, expected) * 2 <= found.len().max(expected.len())
}

/// The spelling with each iota subscript written out.
fn with_adscript(word: &str) -> String {
    word.nfd()
        .map(|c| if c == '\u{345}' { 'ι' } else { c })
        .collect()
}

/// Letters that scribes confuse, reduced to one spelling.
fn sound(word: &[u8]) -> String {
    let word = spell(word);
    let mut chars = word.chars().peekable();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        let merged = match (c, chars.peek()) {
            // Keep `ου` apart from `οι`.
            ('ο', Some('υ')) => Some('u'),
            ('ε' | 'ο', Some('ι')) => Some('ι'),
            ('α', Some('ι')) => Some('ε'),
            _ => None,
        };
        if let Some(vowel) = merged {
            chars.next();
            result.push(vowel);
            continue;
        }
        match c {
            'η' | 'υ' => result.push('ι'),
            'ω' => result.push('ο'),
            'α' | 'ε' | 'ι' | 'ο' => result.push(c),
            _ if result.ends_with(c) => (),
            _ => result.push(c),
        }
    }
    if let Some(stem) = result.strip_suffix('ν')
        && stem.chars().count() > 2
        && ["ε", "σι", "ξι", "ψι", "εστι"]
            .iter()
            .any(|end| stem.ends_with(end))
    {
        result.truncate(stem.len());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{Match::*, *};
    use std::sync::LazyLock;

    static LOCATOR: LazyLock<Locator> = LazyLock::new(Locator::default);

    const OPENING: &str = "εν αρχη ην ο λογος και ο λογος ην προς τον θεον";
    const CLOSING: &str = "και θεος ην ο λογος ουτος ην εν αρχη προς τον θεον";

    fn words(text: &str) -> Vec<(&'static str, &str, Match, bool)> {
        LOCATOR
            .locate(text)
            .words
            .into_iter()
            .map(|w| (w.text, &text[w.start..w.end], w.matched, w.uncertain))
            .collect()
    }

    fn changes(text: &str) -> Vec<(&'static str, &str, Match)> {
        words(text)
            .into_iter()
            .filter(|w| w.2 != Same)
            .map(|(word, found, matched, _)| (word, found, matched))
            .collect()
    }

    #[test]
    fn line_breaks_inside_and_between_words() {
        let text = "ἐν ἀρχῇ ἦν ὁ λό\nγος καὶ ὁ λόγος\nἦν πρὸς τὸν θεόν";
        let found = words(text);
        assert_eq!(found[4], ("λόγος", "λό\nγος", Same, false));
        assert_eq!(found[7], ("λόγος", "λόγος", Same, false));
        assert_eq!(found[8], ("ἦν", "ἦν", Same, false));
        assert_eq!(found.len(), 12);
    }

    #[test]
    fn fragments_that_look_like_abbreviations() {
        for (text, word, found) in [
            (
                "ειπεν ο κυ\nριος τω κυριω μου καθου εκ δεξιων μου",
                "κύριος",
                "κυ\nριος",
            ),
            (
                "φωνη βοωντος εν τη ερημω ετοιμασατε την οδον κυ\nριου ευθειας ποιειτε τας τριβους αυτου",
                "κυρίου",
                "κυ\nριου",
            ),
        ] {
            let split: Vec<_> = words(text)
                .into_iter()
                .filter(|w| w.1.contains('\n'))
                .collect();
            assert_eq!(split, [(word, found, Same, false)]);
        }
    }

    #[test]
    fn contractions_need_the_full_word_in_the_edition() {
        for (text, word, found) in [
            (
                "τοτε λεγει τω ανω εκτεινον την χειρα σου και εξετεινε",
                "ἀνθρώπῳ",
                "ανω",
            ),
            (
                "υμεις εκ των κατω εστε εγω εκ των ανω ειμι υμεις εκ του κοσμου τουτου εστε",
                "ἄνω",
                "ανω",
            ),
            (
                "ο εκ του ουνου ερχομενος επανω παντων εστιν και ο εωρακεν",
                "οὐρανοῦ",
                "ουνου",
            ),
        ] {
            assert!(words(text).contains(&(word, found, Same, false)), "{word}");
        }
    }

    #[test]
    fn missing_extra_and_changed_words() {
        let text = "εν αρχη ην λογος και ο λογος ην προς τον θεον";
        assert_eq!(changes(text), [("ὁ", "", Missing)]);
        let missing = &LOCATOR.locate(text).words[3];
        assert_eq!(&text[missing.start..], "λογος και ο λογος ην προς τον θεον");

        let text = "εν αρχη ην ο λογος και ο λογος αει ην προς τον θεον";
        assert!(changes(text).is_empty());
        assert!(!words(text).iter().any(|w| w.1.contains("αει")));

        assert_eq!(
            changes("εν αρχι ην ο λογγος και ο λογος ην προς τον κυριον και θεος ην ο λογος"),
            [
                ("ἀρχῇ", "αρχι", Spelling),
                ("λόγος", "λογγος", Spelling),
                ("θεόν", "κυριον", Different),
            ]
        );
    }

    #[test]
    fn sounds() {
        let verdict = |found: &str, expected: &str| {
            let word = LOCATOR.words.iter().position(|w| w.text == expected);
            LOCATOR.compare(&letters(found, false).0, word.unwrap())
        };
        for (found, expected) in [
            ("αυτωι", "αὐτῷ"),
            ("εστι", "ἐστίν"),
            ("ειπε", "εἶπεν"),
            ("ημεισ", "ὑμεῖς"),
            ("εγεννετο", "ἐγένετο"),
            ("ουνωι", "οὐρανῷ"),
        ] {
            assert_eq!(verdict(found, expected), Spelling, "{found}");
        }
        for (found, expected) in [("τωι", "τοῦ"), ("με", "μὲν"), ("αυτην", "αὐτῇ")]
        {
            assert_eq!(verdict(found, expected), Different, "{found}");
        }
    }

    #[test]
    fn interrupted_verse_has_no_missing_words() {
        for notes in ["σχολια ".repeat(30), "φησιν ο ευαγγελιστης ".into()]
        {
            let text = format!("{OPENING} {notes}{CLOSING}");
            assert!(changes(&text).is_empty());
            assert_eq!(words(&text).len(), 24);
        }
        let skipped = "ουτος ηλθεν εις μαρτυριαν ινα μαρτυρηση";
        let resumed = "ινα παντες πιστευσωσιν δι αυτου ουκ ην εκεινος το φως";
        let text = format!("{skipped} {}{resumed}", "σχολια ".repeat(30));
        assert!(words(&text).iter().all(|w| w.2 != Missing));
    }

    #[test]
    fn pages_that_start_and_end_inside_words() {
        let text = "γος ην προς τον θεον και θεος ην ο λογος ουτος ην εν αρχη προς τον θεον παν";
        let found = words(text);
        assert_eq!(found[0], ("λόγος", "γος", Different, true));
        assert_eq!(found[found.len() - 1], ("Πάντα", "παν", Different, true));
        assert!(
            found[1..found.len() - 1]
                .iter()
                .all(|w| w.2 == Same && !w.3)
        );
    }

    #[test]
    fn unclear_line_breaks() {
        let text = "εν αρχη ην ο λο\nιος και ο λογος ην προς τον θεον";
        assert_eq!(words(text)[4], ("λόγος", "λο\nιος", Different, true));
    }

    #[test]
    fn whole_book_in_short_lines() {
        let csv = include_str!("../data/JOH.csv");
        let mut text = String::new();
        let mut spellings = Vec::new();
        for (n, word) in csv
            .lines()
            .skip(1)
            .flat_map(|row| row.splitn(3, ',').nth(2).unwrap().split_whitespace())
            .enumerate()
        {
            let word = word.trim_matches(|c: char| !c.is_alphabetic());
            let written = match word.char_indices().nth(2) {
                Some((at, _)) if n % 5 == 0 => [&word[..at], "\n", &word[at..]].concat(),
                _ => word.to_string(),
            };
            text += &written;
            text.push(' ');
            spellings.push(written);
        }
        let found = words(&text);
        assert_eq!(found.len(), spellings.len());
        for (word, written) in found.iter().zip(&spellings) {
            assert_eq!((word.1, word.2, word.3), (written.as_str(), Same, false));
        }
    }
}
