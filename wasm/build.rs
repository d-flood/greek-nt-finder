use std::{env, fs, path::PathBuf};
#[path = "src/greek.rs"]
mod greek;

fn main() {
    println!("cargo:rerun-if-changed=src/greek.rs");
    let data = PathBuf::from("../src/greek_nt_finder/data");
    println!("cargo:rerun-if-changed={}", data.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let books = "MAT MAR LUK JOH ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM HEB JAM 1PE 2PE 1JO 2JO 3JO JUD REV";
    let mut text = Vec::new();
    let mut refs = Vec::new();
    for (i, code) in books.split_whitespace().enumerate() {
        if i > 0 {
            text.extend([0; 100]);
        }
        let csv = fs::read_to_string(data.join(format!("{code}.csv"))).unwrap();
        for row in csv.lines().skip(1) {
            let mut fields = row.splitn(3, ',');
            let chapter: u8 = fields.next().unwrap().parse().unwrap();
            let verse: u8 = fields.next().unwrap().parse().unwrap();
            refs.extend((text.len() as u32).to_le_bytes());
            refs.extend([i as u8 + 1, chapter, verse]);
            text.extend(greek::letters(fields.next().unwrap(), false));
        }
    }
    assert!(text.len() < 1 << 24);
    assert_eq!(refs.len(), 7953 * 7);
    fs::write(out.join("text.bin"), text).unwrap();
    fs::write(out.join("refs.bin"), refs).unwrap();
}
