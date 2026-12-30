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

Usage: greek-nt-finder [OPTIONS] [FILE]

Arguments:
  [FILE]  UTF-8 text file, or - for standard input (default: -)

Options:
      --positions  Print each verse with its start and end byte offsets, tab-separated
  -h, --help       Print help
  -V, --version    Print version";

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
    let mut file = None;
    let mut positions = false;
    for arg in env::args_os().skip(1) {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            Some("-V" | "--version") => {
                println!("greek-nt-finder {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            Some("--positions") => positions = true,
            Some(option) if option.len() > 1 && option.starts_with('-') => {
                eprintln!("greek-nt-finder: unknown option {option}");
                return ExitCode::from(2);
            }
            _ if file.is_some() => {
                eprintln!("greek-nt-finder: unexpected argument {}", arg.display());
                return ExitCode::from(2);
            }
            _ => file = Some(arg),
        }
    }
    let file = file.unwrap_or_else(|| "-".into());
    let text = match read(&file) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("greek-nt-finder: {}: {error}", file.display());
            return ExitCode::from(2);
        }
    };
    let found = Locator::default().locate(&text);
    if positions {
        for p in found.positions {
            println!("{}\t{}\t{}", p.reference, p.start, p.end);
        }
    } else {
        for reference in found.references {
            println!("{reference}");
        }
    }
    ExitCode::SUCCESS
}
