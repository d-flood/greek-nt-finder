use std::{collections::HashMap, env, fs, path::PathBuf};

fn main() {
    let data = PathBuf::from("data");
    println!("cargo:rerun-if-changed={}", data.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let books = "MAT MAR LUK JOH ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM HEB JAM 1PE 2PE 1JO 2JO 3JO JUD REV";
    let mut spellings = String::new();
    let mut ids = HashMap::new();
    let mut words = Vec::new();
    let mut verses = Vec::new();
    for (i, code) in books.split_whitespace().enumerate() {
        let csv = fs::read_to_string(data.join(format!("{code}.csv"))).unwrap();
        for row in csv.lines().skip(1) {
            let mut fields = row.splitn(3, ',');
            let chapter: u8 = fields.next().unwrap().parse().unwrap();
            let verse: u8 = fields.next().unwrap().parse().unwrap();
            let before = words.len();
            for word in fields.next().unwrap().split_whitespace() {
                let word = word.trim_matches(|c: char| !c.is_alphabetic() && c != '’');
                let next = ids.len();
                let id = *ids.entry(word.to_string()).or_insert_with(|| {
                    spellings.push_str(word);
                    spellings.push('\n');
                    next
                });
                words.extend(u16::try_from(id).unwrap().to_le_bytes());
            }
            let count = u8::try_from((words.len() - before) / 2).unwrap();
            verses.extend([count, i as u8 + 1, chapter, verse]);
        }
    }
    assert_eq!(verses.len(), 7953 * 4);
    fs::write(out.join("spellings.txt"), spellings).unwrap();
    fs::write(out.join("words.bin"), words).unwrap();
    fs::write(out.join("verses.bin"), verses).unwrap();
}
