"""Find New Testament references in Greek text, one passage per output line."""

import argparse
from pathlib import Path
import sys

from . import find_references


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", nargs="?", default="-", help="UTF-8 text file (default: standard input)")
    args = parser.parse_args()
    try:
        text = sys.stdin.read() if args.file == "-" else Path(args.file).read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        parser.error(str(exc))
    references = find_references(text)
    if references:
        print(references)


if __name__ == "__main__":
    main()
