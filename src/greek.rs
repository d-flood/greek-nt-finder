use std::ops::Range;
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
                result.extend(full.chars().map(|c| (c as u32 - 'α' as u32 + 1) as u8));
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
