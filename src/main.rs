use greek_nt_finder::Locator;
use std::{
    env,
    ffi::OsStr,
    fs,
    io::{self, Read},
    process::ExitCode,
};

const HELP: &str = "\
Find New Testament references in Greek text, one passage per output line.

Usage: greek-nt-finder [FILE]

Arguments:
  [FILE]  UTF-8 text file, or - for standard input (default: -)

Options:
  -h, --help     Print help
  -V, --version  Print version";

fn read(file: &OsStr) -> io::Result<String> {
    if file == "-" {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        Ok(text)
    } else {
        fs::read_to_string(file)
    }
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let file = args.next().unwrap_or_else(|| "-".into());
    if let Some(extra) = args.next() {
        eprintln!("greek-nt-finder: unexpected argument {}", extra.display());
        return ExitCode::from(2);
    }
    match file.to_str() {
        Some("-h" | "--help") => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some("-V" | "--version") => {
            println!("greek-nt-finder {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(option) if option.len() > 1 && option.starts_with('-') => {
            eprintln!("greek-nt-finder: unknown option {option}");
            return ExitCode::from(2);
        }
        _ => (),
    }
    let text = match read(&file) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("greek-nt-finder: {}: {error}", file.display());
            return ExitCode::from(2);
        }
    };
    for reference in Locator::default().locate(&text).references {
        println!("{reference}");
    }
    ExitCode::SUCCESS
}
