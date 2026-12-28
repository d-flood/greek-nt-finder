# Greek NT Finder

Find New Testament references in Greek text. The package includes all 27 books of Robinson–Pierpont 2018. Searches run locally and need no model or network connection.

## Command line

From the repository with [uv](https://docs.astral.sh/uv/), run the following example.

```sh
printf '%s\n' 'Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.' | uv run greek-nt-finder
```

```text
John 1:1
```

Use `uv run greek-nt-finder page.txt` for a UTF-8 file. Omit the filename or pass `-` to read standard input until EOF. With Python 3.10 or newer you can also run `python -m pip install .` in a virtual environment and invoke `greek-nt-finder` directly.

Each input is one document. Line breaks can fall anywhere. Standard output contains one reference range per line, in reading order. The finder reports each verse once, keeps gaps separate and groups consecutive verses. No match produces empty output with exit status 0. Input errors go to standard error and return a nonzero status.

## Python

```python
from greek_nt_finder import find_references

references = find_references("Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ.")
assert references == "Matthew 1:1"
```

For a pipeline, call `find_references(text)` once per page in the same Python process. It builds the index on first use and reuses it. To inspect uncertain matches, create a `Locator()` and call `locator.locate(text)`. The result includes the following fields.

| Field | Meaning |
| --- | --- |
| `references` | List of formatted reference ranges |
| `verses` | Distinct (book, chapter, verse) tuples, numbered from Matthew = 1 to Revelation = 27 |
| `alternatives` | Close competing matches or short isolated passages to review |
| `fragments` | Reported verses supported by fewer than eight matching letters |
| `coverage` | Fraction of normalized input inside matched spans, independent of match accuracy |

## How it works

1. Normalize Greek letter forms and remove accents, punctuation and spaces. Expand common sacred abbreviations in the search copy.
2. Look up eight-letter sequences in an in-memory index sampled every third letter of the edition. Chain hits in reading order while allowing insertions and omissions.
3. Extend the boundaries, check edit distance with RapidFuzz and use nearby matches to resolve repeated wording.
4. Map aligned letters back to verse IDs and format the ranges.

The finder works best on passages of several lines. Short quotations, parallel passages, and quotations embedded in commentary can be ambiguous. The output follows the edition's numbering, which can differ from other editions and manuscript transcriptions.

## Edition and tests

The [27 CSV files](src/greek_nt_finder/data) come unchanged from the [Robinson–Pierpont 2018 Unicode edition](https://github.com/ByzTxt/byzantine-majority-text/tree/27a45ff1b7be6c17ccbfeac414f3f55732ae8e28/csv-unicode/ccat/no-variants). The 7,953 verse rows exclude the duplicate alternative extracts ACT24 and PA. The [public-domain dedication](src/greek_nt_finder/data/LICENSE.txt) applies to the bundled edition.

Run `uv run python -m unittest discover -s tests`.
