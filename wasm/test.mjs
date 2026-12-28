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
  assert.deepEqual(locate(matthew), {
    references: ["Matthew 1:1"], verses: [[1,1,1]], coverage: 1, fragments: [], alternatives: []
  });
  for (const input of ["", "και ειπεν", "no Greek here"]) assert.equal(findReferences(input), "");
  assert.throws(() => locate(null), TypeError);
});

test("long passages and reuse after memory growth", () => {
  const csv = readFileSync(new URL("../src/greek_nt_finder/data/JOH.csv", import.meta.url), "utf8");
  assert.equal(findReferences(csv.split("\n").slice(1, 35).join("\n")), "John 1:1–34");
  assert.equal(findReferences(" ".repeat(2000000) + matthew), "Matthew 1:1");
  assert.equal(findReferences(john), "John 1:1");
});
