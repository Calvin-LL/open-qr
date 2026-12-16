import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { cpus } from "node:os";
import { basename, join } from "node:path";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { PNG } from "pngjs";
import { bundledSuites, datasetRange, fixtureCases, suiteCases } from "./corpus.mjs";
import { createDecoders } from "./decoders.mjs";
import { accumulateTotals, score } from "./score.mjs";

const { values } = parseArgs({ options: {
  "zxing-dir": { type: "string" },
  suite: { type: "string", multiple: true },
  output: { type: "string" },
  range: { type: "string" },
  images: { type: "string" },
  repeats: { type: "string", default: "3" },
} });
const repeats = Number(values.repeats);
assert.ok(Number.isSafeInteger(repeats) && repeats > 0, "--repeats must be a positive integer");

const suites = new Set(values.suite ?? bundledSuites);
if (values["zxing-dir"]) suites.add("upstream");

const range = datasetRange(values.range, suites);
const partSize = 1000;
const split = suites.has("barcelona") && (!range || range.last - range.first + 1 > partSize);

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

const { readers, close } = await createDecoders();
const names = Object.keys(readers);
const rows = [];
const parts = [];
const totals = {};
let imagesScanned = 0;
const metadata = values.output ? await runMetadata(names) : undefined;
const partDirectory = split && values.output ? await mkdtemp(values.output + ".parts-") : undefined;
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
  for await (const { frame, ...item } of suiteCases(suites, values["zxing-dir"], range)) {
    if (previousGroup !== item.group) console.error("Scanning " + item.group);
    previousGroup = item.group;
    if (values.images && item.suite !== "upstream") {
      await writeFile(join(values.images, item.id + ".png"), PNG.sync.write(frame));
    }
    const scans = {};
    for (let pass = 0; pass < repeats; pass++) {
      for (let j = 0; j < names.length; j++) {
        const name = names[(imagesScanned + pass + j) % names.length];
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
    imagesScanned++;
    if (split && rows.length === partSize) await finishPart();
  }
} finally {
  await close();
}

await finishPart();
if (split) {
  console.table(Object.entries(totals).map(([suite, { images, hits }]) => ({ suite, images, ...hits })));
  if (values.output) {
    await writeFile(values.output, JSON.stringify({ metadata, parts, totals }, undefined, 2) + "\n");
  }
}

function counts(cases, name) {
  const labeled = cases.filter(row => !row.unlabeled);
  if (cases.length && !labeled.length) return "unlabeled";
  const hits = labeled.filter(row => ["hit", "clear"].includes(row.scans[name].status));
  return hits.length + "/" + labeled.length;
}

async function finishPart() {
  if (!rows.length) return;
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
  if (summary.some(reader => reader.errors)) process.exitCode = 1;
  if (split) accumulateTotals(totals, rows);
  if (values.output) {
    let file = values.output;
    if (partDirectory) {
      const name = String(parts.length + 1).padStart(4, "0") + ".json";
      file = join(partDirectory, name);
      parts.push(join(basename(partDirectory), name));
    }
    await writeFile(file, JSON.stringify({ metadata, summary, timings, rows }, undefined, 2) + "\n");
  }
  rows.length = 0;
}

async function runMetadata(names) {
  const lock = JSON.parse(await readFile(new URL("package-lock.json", import.meta.url), "utf8"));
  const versions = Object.fromEntries(names.filter(name => name !== "open-qr")
    .map(name => [name, lock.packages["node_modules/" + name].version]));
  const wasm = await readFile(new URL("../../packages/js/dist/wasm/open_qr_scan_bg.wasm", import.meta.url));
  return {
    node: process.version, platform: process.platform, arch: process.arch, cpu: cpus()[0].model,
    revision: execFileSync("git", ["rev-parse", "HEAD"], { cwd: new URL("../", import.meta.url), encoding: "utf8" }).trim(),
    wasmSHA384: createHash("sha384").update(wasm).digest("hex"), versions, repeats,
    suites: [...suites], range,
  };
}
