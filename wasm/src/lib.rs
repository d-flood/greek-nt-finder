use greek_nt_finder::{Locator, Match};
use serde_json::json;
use std::cell::RefCell;

thread_local! {
    static INDEX: Locator = Locator::default();
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn init() {
    INDEX.with(|_| ());
}

#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|buf| {
        buf.resize(len, 0);
        buf.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn locate() -> usize {
    BUFFER.with_borrow_mut(|buf| {
        let text = std::str::from_utf8(buf).unwrap();
        let found = INDEX.with(|finder| finder.locate(text));
        let (mut byte, mut unit) = (0, 0);
        let mut utf16 = |offset: usize| {
            if offset >= byte {
                unit += text[byte..offset].encode_utf16().count();
            } else {
                unit -= text[offset..byte].encode_utf16().count();
            }
            byte = offset;
            unit
        };
        let positions: Vec<_> = found
            .positions
            .iter()
            .map(|p| {
                json!({
                    "reference": p.reference,
                    "verse": p.verse,
                    "start": utf16(p.start),
                    "end": utf16(p.end),
                })
            })
            .collect();
        let words: Vec<_> = found
            .words
            .iter()
            .map(|w| {
                json!({
                    "verse": w.verse,
                    "text": w.text,
                    "start": utf16(w.start),
                    "end": utf16(w.end),
                    "match": match w.matched {
                        Match::Same => "same",
                        Match::Spelling => "spelling",
                        Match::Different => "different",
                        Match::Missing => "missing",
                    },
                    "uncertain": w.uncertain,
                })
            })
            .collect();
        buf.clear();
        let result = json!({
            "references": found.references,
            "verses": found.verses,
            "positions": positions,
            "words": words,
            "alternatives": found.alternatives,
            "fragments": found.fragments,
            "coverage": found.coverage,
        });
        serde_json::to_writer(&mut *buf, &result).unwrap();
        buf.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    BUFFER.with_borrow(|buf| buf.as_ptr())
}
