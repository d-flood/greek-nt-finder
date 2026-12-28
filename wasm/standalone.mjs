import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const read = (file, encoding) => readFileSync(new URL("../web/" + file, import.meta.url), encoding);
const module = read("finder.mjs", "utf8");
const wasm = read("finder.wasm", "base64");
const html = read("index.html", "utf8")
  .replace('import { createFinder } from "./finder.mjs";', () => module)
  .replace("await createFinder()", () => `await createFinder(Uint8Array.from(atob("${wasm}"), c => c.charCodeAt(0)))`);

const dist = new URL("../dist/", import.meta.url);
mkdirSync(dist, { recursive: true });
writeFileSync(new URL("greek-nt-finder.html", dist), html);
