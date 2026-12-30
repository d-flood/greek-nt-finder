use std::{ops::Range, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;

fn expand(word: &str) -> &str {
    match word {
        "θσ" => "θεοσ",
        "θυ" => "θεου",
        "θω" => "θεω",
        "θν" => "θεον",
        "κσ" => "κυριοσ",
        "κυ" => "κυριου",
        "κω" => "κυριω",
        "κν" => "κυριον",
        "κε" => "κυριε",
        "ισ" => "ιησουσ",
        "ιυ" => "ιησου",
        "ιν" => "ιησουν",
        "χσ" => "χριστοσ",
        "χυ" => "χριστου",
        "χω" => "χριστω",
        "χν" => "χριστον",
        "πνα" => "πνευμα",
        "πνσ" => "πνευματοσ",
        "πνι" => "πνευματι",
        "πηρ" => "πατηρ",
        "πρσ" => "πατροσ",
        "πρι" => "πατρι",
        "πρα" => "πατερα",
        "ιηλ" => "ισραηλ",
        "ιλημ" => "ιερουσαλημ",
        _ => word,
    }
}

/// Contractions that count only where the edition has the full word, since some are also words.
const CONTRACTIONS: [(&str, &str); 46] = [
    ("θεο", "θ"),
    ("θεω", "θω"),
    ("θεε", "θε"),
    ("κυριο", "κ"),
    ("κυρι", "κ"),
    ("ιησου", "ι"),
    ("ιησο", "ι"),
    ("χριστο", "χ"),
    ("χριστ", "χ"),
    ("πνευματο", "πν"),
    ("πνευματ", "πν"),
    ("πνευμ", "πν"),
    ("πατηρ", "πηρ"),
    ("πατερ", "περ"),
    ("πατερ", "πρ"),
    ("πατρο", "πρ"),
    ("πατρ", "πρ"),
    ("μητηρ", "μηρ"),
    ("μητερ", "μρ"),
    ("μητρο", "μρ"),
    ("μητρ", "μρ"),
    ("υιο", "υ"),
    ("υι", "υ"),
    ("ανθρωπο", "αν"),
    ("ανθρωπ", "αν"),
    ("ουραν", "ουν"),
    ("σωτηρο", "σρ"),
    ("σωτηρ", "σρ"),
    ("σωτηρ", "σηρ"),
    ("σταυρο", "στρ"),
    ("σταυρ", "στρ"),
    ("δαυιδ", "δαδ"),
    ("δαυιδ", "δαυδ"),
    ("δαυιδ", "δδ"),
    ("ισραηλ", "ιηλ"),
    ("ισραηλ", "ισλ"),
    ("ιερουσαλημ", "ιλημ"),
    ("ιερουσαλημ", "ιελημ"),
    ("ιερουσαλημ", "ιηλμ"),
    ("ιερουσαλημ", "ιλμ"),
    ("ιερουσαλημ", "ιημ"),
    ("ιωανν", "ιω"),
    ("ιωαννησ", "ιω"),
    ("ιωαννην", "ιω"),
    ("ιωαννου", "ιω"),
    ("ιωαννη", "ιω"),
];

/// Contracted spellings of a normalized word.
pub fn contractions(word: &[u8]) -> Vec<Vec<u8>> {
    static LETTERS: LazyLock<Vec<[Vec<u8>; 2]>> = LazyLock::new(|| {
        CONTRACTIONS
            .iter()
            .map(|(stem, short)| [stem, short].map(|s| letters(s, false).0))
            .collect()
    });
    LETTERS
        .iter()
        .filter_map(|[stem, short]| {
            let at = word.windows(stem.len()).position(|w| w == stem)?;
            Some([&word[..at], short, &word[at + stem.len()..]].concat())
        })
        .filter(|short| short.len() > 1)
        .collect()
}

pub const fn code(letter: char) -> u8 {
    (letter as u32 - 'α' as u32 + 1) as u8
}

pub fn spell(letters: &[u8]) -> String {
    letters
        .iter()
        .filter_map(|&n| char::from_u32('α' as u32 + n as u32 - 1))
        .collect()
}

/// Normalized letters, each with the byte range of its source in `text`.
pub fn letters(text: &str, abbreviations: bool) -> (Vec<u8>, Vec<Range<usize>>) {
    let mut result = Vec::new();
    let mut sources = Vec::new();
    let mut word = String::new();
    let mut spans: Vec<Range<usize>> = Vec::new();
    let chars = text.char_indices().flat_map(|(start, source)| {
        let end = start + source.len_utf8();
        std::iter::once(source)
            .nfkd()
            .flat_map(char::to_lowercase)
            .map(move |ch| (ch, start..end))
    });
    for (ch, span) in chars.chain([(' ', text.len()..text.len())]) {
        match ch {
            '\u{300}'..='\u{36f}' => {
                if let Some(last) = spans.last_mut() {
                    last.end = span.end;
                }
            }
            'ς' => word.push('σ'),
            'ϛ' => word.push_str("στ"),
            'ȣ' => word.push_str("ου"),
            'ϗ' => word.push_str("και"),
            'α'..='ω' => word.push(ch),
            _ if !word.is_empty() => {
                let full = if abbreviations { expand(&word) } else { &word };
                result.extend(full.chars().map(code));
                if full == word {
                    sources.append(&mut spans);
                } else {
                    let whole = spans[0].start..spans[spans.len() - 1].end;
                    sources.resize(result.len(), whole);
                }
                word.clear();
            }
            _ => (),
        }
        // Greek letters take two UTF-8 bytes.
        spans.resize(word.len() / 2, span);
    }
    (result, sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_search_forms() {
        assert_eq!(
            letters("Ἰησοῦς ϗ Χρι\nστὸϲ", false).0,
            letters("ιησουσκαιχριστοσ", false).0
        );
        assert_eq!(letters("ι̅υ χυ", true).0, letters("ιησουχριστου", false).0);
    }

    #[test]
    fn letters_keep_their_sources() {
        let sources = |text| {
            let (letters, spans) = letters(text, true);
            assert_eq!(letters.len(), spans.len());
            spans.into_iter().map(|s| &text[s]).collect::<Vec<_>>()
        };
        assert_eq!(sources("«ᾧ, ϗ"), ["ᾧ", "ϗ", "ϗ", "ϗ"]);
        assert_eq!(
            sources("ω\u{314}\u{342}\u{345}ν"),
            ["ω\u{314}\u{342}\u{345}", "ν"]
        );
        assert_eq!(sources("ὁ θ̅ν̅."), ["ὁ", "θ̅ν̅", "θ̅ν̅", "θ̅ν̅", "θ̅ν̅"]);
    }
}
