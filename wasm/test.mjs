import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createFinder } from "../web/finder.mjs";

const { findReferences, locate } = await createFinder(readFileSync(new URL("../web/finder.wasm", import.meta.url)));
const john = "Ἐν ἀρχῇ ἦν ὁ λόγος,\nκαὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.";
const matthew = "Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ.";

test("ordered passages, word breaks and abbreviations", () => {
  assert.equal(findReferences(john + "\n" + matthew), "John 1:1\nMatthew 1:1");
  assert.equal(findReferences("ο λογος ην προς τον θν και θς ην ο λογος ουτος ην εν αρχη προς τον θν παντα δι αυτου εγαινετο"), "John 1:1–3");
  assert.equal(findReferences(john.replace(/\s/g, "")), "John 1:1");
});

test("stable structured response and no stale matches", () => {
  const { words, ...found } = locate(matthew);
  assert.equal(words.length, 8);
  assert.deepEqual(found, {
    references: ["Matthew 1:1"], verses: [[1,1,1]],
    positions: [{ reference: "Matthew 1:1", verse: [1,1,1], start: 0, end: matthew.length - 1 }],
    coverage: 1, fragments: [], alternatives: []
  });
  for (const input of ["", "και ειπεν", "no Greek here"]) assert.equal(findReferences(input), "");
  assert.throws(() => locate(null), TypeError);
});

test("positions slice the input string", () => {
  const text = `𝔓 ${john}\n\n${matthew} 😀 ${john}`;
  assert.deepEqual(locate(text).positions.map(p => [p.reference, text.slice(p.start, p.end)]), [
    ["John 1:1", john.slice(0, -1)], ["Matthew 1:1", matthew.slice(0, -1)], ["John 1:1", john.slice(0, -1)]
  ]);
});

test("words slice the input string", () => {
  const text = "𝔓 😀 ἐν ἀρχῇ ἦν ὁ λό\nγος καὶ λόγοσ ἦν πρὸς τὸν θ̅ν̅ καὶ θεὸς ἦν ὁ λώγος.";
  const { words } = locate(text);
  assert.deepEqual(words[4], {
    verse: [4,1,1], text: "λόγος", start: text.indexOf("λό\nγος"), end: text.indexOf(" καὶ"), match: "same", uncertain: false
  });
  assert.deepEqual(words.map(w => [text.slice(w.start, w.end), w.match]).filter(([, match]) => match !== "same"), [
    ["", "missing"], ["λώγος", "spelling"]
  ]);
  assert.equal(words[6].start, text.indexOf("λόγοσ"));
  assert.equal(text.slice(words[11].start, words[11].end), "θ̅ν̅");
});

test("long passages and reuse after memory growth", () => {
  const csv = readFileSync(new URL("../data/JOH.csv", import.meta.url), "utf8");
  assert.equal(findReferences(csv.split("\n").slice(1, 35).join("\n")), "John 1:1–34");
  assert.equal(findReferences(" ".repeat(2000000) + matthew), "Matthew 1:1");
  assert.equal(findReferences(john), "John 1:1");
});
