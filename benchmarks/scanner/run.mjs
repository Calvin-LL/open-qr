import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { cpus } from "node:os";
import { join } from "node:path";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { PNG } from "pngjs";
import { fixtureCases, photoCases, upstreamCases } from "./corpus.mjs";
import { createDecoders } from "./decoders.mjs";

const { values } = parseArgs({ options: {
  "zxing-dir": { type: "string" },
  suite: { type: "string", multiple: true },
  output: { type: "string" },
  images: { type: "string" },
  repeats: { type: "string", default: "3" },
} });
const repeats = Number(values.repeats);
assert.ok(Number.isSafeInteger(repeats) && repeats > 0, "--repeats must be a positive integer");

const suiteNames = ["synthetic", "large", "camera", "styled", "negative", "photos", "upstream"];
const suites = new Set(values.suite ?? suiteNames);
if (values["zxing-dir"]) suites.add("upstream");
for (const suite of suites) assert.ok(suiteNames.includes(suite), "Unknown suite: " + suite);

async function* cases() {
  for (const suite of suites) {
    if (suite === "photos") yield* photoCases();
    else if (suite === "upstream") yield* upstreamCases(values["zxing-dir"]);
    else yield* fixtureCases(suite);
  }
}

async function measure(scan, frame) {
  // Some readers reuse or transfer the input buffer. Copy outside the timer.
  const input = { width: frame.width, height: frame.height, data: frame.data.slice() };
  const start = performance.now();
  let texts;
  let error;
  try {
    texts = await scan(input);
  } catch (cause) {
    error = String(cause);
  }
  const ms = performance.now() - start;
  if (!error) assert.ok(Array.isArray(texts) && texts.every(text => typeof text === "string"));
  return { texts, error, ms };
}

function score(texts, { expected, suite }) {
  if (expected === undefined) return texts.length ? "false positive" : "clear";
  if (texts.includes(expected)) return suite !== "upstream" && texts.length > 1 ? "extra text" : "hit";
  return texts.length ? "other text" : "miss";
}

const { readers, close } = await createDecoders();
const names = Object.keys(readers);
const rows = [];
try {
  const { value: control } = await fixtureCases("synthetic").next();
  for (let i = 0; i < 3; i++) {
    for (const [name, scan] of Object.entries(readers)) {
      const result = await measure(scan, control.frame);
      assert.deepEqual(result.texts, [control.expected], name + " failed warmup: " + result.error);
    }
  }
  if (values.images) await mkdir(values.images, { recursive: true });
  let previousGroup;
  for await (const { frame, ...item } of cases()) {
    if (previousGroup !== item.group) console.error("Scanning " + item.group);
    previousGroup = item.group;
    if (values.images && item.suite !== "upstream") {
      await writeFile(join(values.images, item.id + ".png"), PNG.sync.write(frame));
    }
    const scans = {};
    for (let pass = 0; pass < repeats; pass++) {
      for (let j = 0; j < names.length; j++) {
        const name = names[(rows.length + pass + j) % names.length];
        const { texts, error, ms } = await measure(readers[name], frame);
        const status = error ? "error" : score(texts, item);
        if (pass === 0) scans[name] = { status, texts, error, ms: [] };
        const scan = scans[name];
        if (pass && (status !== scan.status || error !== scan.error ||
          !isDeepStrictEqual(texts?.toSorted(), scan.texts?.toSorted()))) {
          (scan.variations ??= []).push({ pass: pass + 1, status, texts, error });
        }
        scan.ms.push(ms);
      }
    }
    for (const scan of Object.values(scans)) {
      if (scan.variations) {
        scan.firstStatus = scan.status;
        scan.status = "inconsistent";
      }
    }
    rows.push({ ...item, width: frame.width, height: frame.height, scans });
  }
} finally {
  await close();
}

function counts(cases, name) {
  const hits = cases.filter(row => ["hit", "clear"].includes(row.scans[name].status));
  return hits.length + "/" + cases.length;
}

const bySuite = Map.groupBy(rows, row => row.suite);
const timings = [];
for (const [suite, cases] of bySuite) {
  const groups = Map.groupBy(cases, row => row.group);
  const table = names.map(decoder => {
    const samples = cases.flatMap(row => row.scans[decoder].ms).sort((a, b) => a - b);
    const p50ms = +samples[Math.ceil(0.5 * samples.length) - 1].toFixed(2);
    const p95ms = +samples[Math.ceil(0.95 * samples.length) - 1].toFixed(2);
    timings.push({ suite, decoder, p50ms, p95ms });
    return { decoder, ...Object.fromEntries(Array.from(groups, ([group, items]) =>
      [group, counts(items, decoder)])), p50ms, p95ms };
  });
  console.log(suite);
  console.table(table);
}
const summary = names.map(name => {
  const results = { decoder: name };
  for (const [suite, cases] of bySuite) {
    results[suite === "negative" ? "negativesClear" : suite] = counts(cases, name);
  }
  results.upstream ??= "skipped";
  results.otherText = rows.filter(row => row.scans[name].status === "other text").length;
  results.inconsistent = rows.filter(row => row.scans[name].status === "inconsistent").length;
  results.errors = rows.filter(row => {
    const scan = row.scans[name];
    return scan.error || scan.variations?.some(attempt => attempt.error);
  }).length;
  const baseline = timings.find(result => result.suite === "synthetic" && result.decoder === name);
  if (baseline) Object.assign(results, { p50ms: baseline.p50ms, p95ms: baseline.p95ms });
  return results;
});
console.table(summary);
for (const row of rows) {
  for (const [name, scan] of Object.entries(row.scans)) {
    if (scan.error) console.error(name, row.id, scan.error);
    for (const attempt of scan.variations ?? []) {
      console.error(name, row.id, "pass", attempt.pass, attempt.error ?? attempt.status, "(first pass:", scan.firstStatus + ")");
    }
  }
}
if (values.output) {
  const lock = JSON.parse(await readFile(new URL("package-lock.json", import.meta.url), "utf8"));
  const versions = Object.fromEntries(names.filter(name => name !== "oqr")
    .map(name => [name, lock.packages["node_modules/" + name].version]));
  const wasm = await readFile(new URL("../../packages/js/dist/wasm/oqr_scan_bg.wasm", import.meta.url));
  const metadata = {
    node: process.version, platform: process.platform, arch: process.arch, cpu: cpus()[0].model,
    revision: execFileSync("git", ["rev-parse", "HEAD"], { cwd: new URL("../", import.meta.url), encoding: "utf8" }).trim(),
    wasmSHA384: createHash("sha384").update(wasm).digest("hex"), versions, repeats,
  };
  await writeFile(values.output, JSON.stringify({ metadata, summary, timings, rows }, undefined, 2) + "\n");
}
if (summary.some(reader => reader.errors)) process.exitCode = 1;
