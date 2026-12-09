// Scores what a decoder outside Node read (see native/) and adds it to a
// results file from run.mjs, as one more decoder.
//
//   node add-native.mjs <results.json> <frames> <name> <scans.json> <label> <note>
import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

const [resultsFile, frames, name, scansFile, label, note] = process.argv.slice(2);
assert.ok(note, "usage: node add-native.mjs <results.json> <frames> <name> <scans.json> <label> <note>");

async function readJson(file) {
  return JSON.parse(await readFile(file, "utf8"));
}

function score(texts, { expected, suite }) {
  if (expected === undefined) return texts.length ? "false positive" : "clear";
  if (texts.includes(expected)) return suite !== "upstream" && texts.length > 1 ? "extra text" : "hit";
  return texts.length ? "other text" : "miss";
}

const results = await readJson(resultsFile);
const manifest = await readJson(join(frames, "manifest.json"));
const scans = await readJson(scansFile);
assert.deepEqual(manifest.map(frame => frame.id), results.rows.map(row => row.id), "the frames are not this run's images");
for (const [index, row] of results.rows.entries()) {
  const { texts, error, ms } = scans[manifest[index].file];
  row.scans[name] = { status: error ? "error" : score(texts, row), texts, error, ms };
}
(results.metadata.native ??= {})[name] = { label, note };
await writeFile(resultsFile, JSON.stringify(results, undefined, 2) + "\n");
