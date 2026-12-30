# Greek NT Finder

Find New Testament passages in Greek text. The matcher runs locally against the [Robinson–Pierpont 2018 edition](https://github.com/ByzTxt/byzantine-majority-text/tree/27a45ff1b7be6c17ccbfeac414f3f55732ae8e28/csv-unicode/ccat/no-variants) bundled in [data/](data/). A few lines of context help distinguish passages that share the same wording.

## Run it

You'll need Rust 1.91 or newer. From the project root, this example prints `John 1:1`.

```sh
printf '%s\n' 'Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν.' | cargo run --quiet
```

For a UTF-8 file, use `cargo run --quiet -- page.txt`. The command prints one reference range per line in reading order. Add `--positions` to see each verse occurrence with its start and end byte offsets.

To try it in a browser, run `node wasm/standalone.mjs` and open `dist/greek-nt-finder.html`.

## Use it in code

Create the finder once and reuse it across documents.

`words` pairs each word of the edition with the input and marks it as the same, a spelling difference, a different word or missing. A word split across lines has a range that contains the line break. Words found only in the input have no entry.

In **Rust**, the matcher lives in [src/lib.rs](src/lib.rs). Positions are byte offsets.

```rust
let finder = greek_nt_finder::Locator::default();
let matches = finder.locate(text);
```

In **JavaScript**, use `findReferences(text)` for plain text or `locate(text)` for [structured results](web/finder.d.mts). Positions work directly with `text.slice(start, end)`.

```js
import { createFinder } from "./web/finder.mjs";

const finder = await createFinder();
const matches = finder.locate(text);
```

## Build and test

Run `cargo test` for the Rust code. After changing the matcher or the bundled text, rebuild the checked-in `web/finder.wasm` and run the WebAssembly tests.

```sh
rustup target add wasm32-unknown-unknown
./wasm/build.sh
node --test wasm/test.mjs
```
