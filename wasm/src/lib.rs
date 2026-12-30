use greek_nt_finder::Locator;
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
        buf.clear();
        let result = json!({
            "references": found.references,
            "verses": found.verses,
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
