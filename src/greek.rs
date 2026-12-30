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

pub fn letters(text: &str, abbreviations: bool) -> Vec<u8> {
    let mut result = Vec::new();
    let mut word = String::new();
    for ch in text.nfkd().flat_map(char::to_lowercase).chain([' ']) {
        match ch {
            '\u{300}'..='\u{36f}' => (),
            'ς' => word.push('σ'),
            'ϛ' => word.push_str("στ"),
            'ȣ' => word.push_str("ου"),
            'ϗ' => word.push_str("και"),
            'α'..='ω' => word.push(ch),
            _ if !word.is_empty() => {
                let full = if abbreviations { expand(&word) } else { &word };
                result.extend(full.chars().map(|c| (c as u32 - 'α' as u32 + 1) as u8));
                word.clear();
            }
            _ => (),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_search_forms() {
        assert_eq!(
            letters("Ἰησοῦς ϗ Χρι\nστὸϲ", false),
            letters("ιησουσκαιχριστοσ", false)
        );
        assert_eq!(letters("ι̅υ χυ", true), letters("ιησουχριστου", false));
    }
}
