// Scores what a decoder outside Node read (see native/) and adds it to a
// results file from run.mjs, as one more decoder.
//
//   node add-native.mjs <results.json> <frames> <name> <scans.json> <label> <note> [chartLabel]
import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { score } from "./score.mjs";

const [resultsFile, frames, name, scansFile, label, note, chartLabel] = process.argv.slice(2);
assert.ok(note, "usage: node add-native.mjs <results.json> <frames> <name> <scans.json> <label> <note> [chartLabel]");

async function readJson(file) {
  return JSON.parse(await readFile(file, "utf8"));
}

const results = await readJson(resultsFile);
const manifest = await readJson(join(frames, "manifest.json"));
const scans = await readJson(scansFile);
assert.deepEqual(manifest.map(frame => frame.id), results.rows.map(row => row.id), "the frames are not this run's images");
for (const [index, row] of results.rows.entries()) {
  const { texts, error, ms } = scans[manifest[index].file];
  assert.ok(error || Array.isArray(texts), `Missing scan for ${row.id}`);
  assert.ok(ms.every(time => Number.isFinite(time) && time >= 0), `Invalid timing for ${row.id}`);
  if (chartLabel) assert.equal(ms.length, results.metadata.repeats, `Repeat count for ${row.id}`);
  row.scans[name] = { status: error ? "error" : score(texts, row), texts, error, ms };
}
(results.metadata.native ??= {})[name] = { label, note, chartLabel };
await writeFile(resultsFile, JSON.stringify(results, undefined, 2) + "\n");
