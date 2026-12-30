# Greek NT Finder

Find New Testament references in Greek text. The finder bundles all 27 books of Robinson–Pierpont 2018. Searches run locally and need no model or network connection.

It is one Rust library, usable as a command, a crate or a WebAssembly package.

## Command line

```sh
cargo install --path .
printf '%s\n' 'Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.' | greek-nt-finder
```

```text
John 1:1
```

Use `greek-nt-finder page.txt` for a UTF-8 file. Omit the filename or pass `-` to read standard input until EOF.

Each input is one document. Line breaks can fall anywhere. Standard output contains one reference range per line, in reading order. The finder reports each verse once, keeps gaps separate and groups consecutive verses. No match produces empty output with exit status 0. Input errors go to standard error and return a nonzero status.

Add `--positions` to print one verse per line with the start and end byte offsets of its text in the input, separated by tabs. A verse quoted twice is listed twice.

```text
John 1:1	0	134
```

## Rust

```toml
[dependencies]
greek-nt-finder = { path = "../greek-nt-finder" }
```

```rust
let finder = greek_nt_finder::Locator::default();
let found = finder.locate("Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ.");
assert_eq!(found.references, ["Matthew 1:1"]);
```

`Locator::default()` builds the index, so create it once and reuse it. `locate` returns the following fields.

| Field | Meaning |
| --- | --- |
| `references` | List of formatted reference ranges |
| `verses` | Distinct [book, chapter, verse] entries, numbered from Matthew = 1 to Revelation = 27 |
| `positions` | `reference`, `verse`, `start` and `end` of each quoted verse. A verse quoted twice has two entries |
| `alternatives` | Close competing matches or short isolated passages to review |
| `fragments` | Reported verses supported by fewer than eight matching letters |
| `coverage` | Fraction of normalized input inside matched spans, independent of match accuracy |

Positions run from the first to the last letter that matches the edition, so a variant at the edge of a verse can fall outside. In Rust they are byte offsets, so `&text[p.start..p.end]` is the quoted text.

## WebAssembly

The [web folder](web) is an npm package with TypeScript types and no dependencies. Install it with `npm install ../greek-nt-finder/web`, or serve [finder.mjs](web/finder.mjs) and [finder.wasm](web/finder.wasm) together without a bundler.

```js
import { createFinder } from "greek-nt-finder";

const { findReferences, locate } = await createFinder();
const text = "Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.";
console.log(findReferences(text)); // John 1:1
console.log(locate(text).verses);  // [[4, 1, 1]]

const [{ start, end }] = locate(text).positions;
console.log(text.slice(start, end)); // the text of John 1:1
```

`findReferences` returns newline-separated ranges or an empty string. `locate` returns the fields above, with positions as JavaScript string indices. Both are synchronous, so use a Web Worker for large batches.

Call `createFinder()` once per page or worker, in the browser rather than during prerendering (`onMount` in Svelte). It also accepts a URL, ArrayBuffer or Uint8Array for the Wasm binary. The binary is about 390 kB gzipped.

With Vite 7 or earlier, the development server needs `optimizeDeps: { exclude: ["greek-nt-finder"] }` in the Vite config.

For a demo, run `node wasm/standalone.mjs` and open `dist/greek-nt-finder.html` directly from disk.

## Development

```sh
cargo test
rustup target add wasm32-unknown-unknown
./wasm/build.sh
node --test wasm/test.mjs
```

[build.sh](wasm/build.sh) rebuilds the checked-in `web/finder.wasm`. Run it after changing the matcher or the data.

## How it works

1. Normalize Greek letter forms and remove accents, punctuation and spaces. Expand common sacred abbreviations in the search copy.
2. Look up eight-letter sequences in an in-memory index sampled every third letter of the edition. Chain hits in reading order while allowing insertions and omissions.
3. Extend the boundaries, check edit distance with [bit-parallel alignment](src/alignment.rs) and use nearby matches to resolve repeated wording.
4. Map aligned letters back to verse IDs and format the ranges.

[build.rs](build.rs) packs the edition into a byte per Greek letter plus verse offsets. For long inputs the matcher starts a new chain after about 2,048 letters to limit alignment memory.

The finder works best on passages of several lines. Short quotations, parallel passages, and quotations embedded in commentary can be ambiguous. The output follows the edition's numbering, which can differ from other editions and manuscript transcriptions.

## Edition

The [27 CSV files](data) come unchanged from the [Robinson–Pierpont 2018 Unicode edition](https://github.com/ByzTxt/byzantine-majority-text/tree/27a45ff1b7be6c17ccbfeac414f3f55732ae8e28/csv-unicode/ccat/no-variants). The 7,953 verse rows exclude the duplicate alternative extracts ACT24 and PA. The [public-domain dedication](data/LICENSE.txt) applies to the bundled edition.
