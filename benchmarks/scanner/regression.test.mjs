import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import QRCode from "qrcode";
import { Scanner } from "../../packages/js/dist/scan.js";
import { cameraFrame } from "./camera.mjs";
import { datasetRange, fixtureCases, suiteCases } from "./corpus.mjs";
import { frontierSvg, meanScanTimes, paretoFrontier } from "./frontier.mjs";
import { accumulateTotals, score } from "./score.mjs";
import { tileSize } from "./styled.mjs";

test("the scanner recovers labeled distortions and rejects no-code frames", async () => {
  const scanner = await Scanner.load();
  const required = new Set([
    "clean_baseline_v7_0", "pitch_60_v3_1", "yaw_50_v5_1", "cylinder_100_v3_0",
    "ripple_0.03_v1_0", "small_1.15_v5_0", "low-contrast_16_v7_0",
  ]);
  const checked = new Set();
  for await (const { id, frame, expected } of fixtureCases("synthetic", required)) {
    const results = scanner.scan(frame);
    assert.deepEqual(results.map(code => code.text), [expected], id);
    checked.add(id);
  }
  assert.deepEqual(checked, required);
  for await (const { id, frame } of fixtureCases("negative")) {
    assert.deepEqual(scanner.scan(frame), [], id);
  }
});

test("full version 40 payloads and frame-filling labels round-trip", async () => {
  const scanner = await Scanner.load();
  const checked = [];
  for await (const item of fixtureCases("large")) {
    if (item.seed !== 73) continue;
    if (item.group === "capacity") {
      assert.equal(item.modules, 177);
      const extra = item.mode === "numeric" ? "0" : "A";
      assert.throws(() => QRCode.create([{ mode: item.mode, data: item.expected + extra }],
        { version: item.version, errorCorrectionLevel: item.ecc }), /too big/i);
    } else if (item.group !== "frame fill" || item.level !== "0.98") {
      continue;
    }
    const results = scanner.scan(item.frame);
    assert.deepEqual(results.map(code => code.text), [item.expected], item.id);
    checked.push(item.id);
  }
  assert.equal(new Set(checked).size, 8);
});

test("the camera models spread light by focus or motion and produce repeatable exposures", () => {
  const geometry = { width: 65, height: 65 };
  const light = new Float32Array(65 * 65);
  light[32 * 65 + 32] = 1;
  function pixel(frame, dx, dy) {
    return frame.data[4 * ((32 + dy) * 65 + 32 + dx)];
  }
  const sharp = cameraFrame(light, geometry, {}, 73);
  const focus = cameraFrame(light, geometry, { focusRadius: 3 }, 73);
  assert.equal(pixel(sharp, 0, 0), 255);
  assert.ok(pixel(focus, 0, 0) < 255);
  assert.ok(pixel(focus, 2, 0) > 0);
  assert.equal(pixel(focus, 2, 0), pixel(focus, 0, -2));
  assert.equal(pixel(focus, 4, 0), 0);
  const motion = cameraFrame(light, geometry, { motionLength: 11 }, 73);
  assert.ok(pixel(motion, 4, 2) > pixel(motion, -2, 4));
  const settings = { peakElectrons: 20, jpegQuality: 18 };
  light.fill(0.5);
  const noisy = cameraFrame(light, geometry, settings, 73);
  assert.deepEqual(noisy, cameraFrame(light, geometry, settings, 73));
  assert.notDeepEqual(noisy, cameraFrame(light, geometry, settings, 109));
});

test("qr.rs quiet-zone pairs preserve the symbol and colored logos stay centered", async () => {
  const cases = new Map();
  for await (const item of fixtureCases("styled")) {
    if (item.style !== "square" || item.seed !== 73 || item.focusRadius) continue;
    cases.set(item.logo + "-" + item.quietModules, item.frame);
    if (cases.size === 6) break;
  }
  assert.equal(cases.size, 6);
  assert.notDeepEqual(cases.get("bw-4").data, cases.get("none-4").data);
  const scanner = await Scanner.load();
  for (const logo of ["none", "bw", "color"]) {
    const padded = cases.get(logo + "-4");
    const unpadded = cases.get(logo + "-0");
    const left = Math.floor((padded.width - tileSize) / 2);
    const top = Math.floor((padded.height - tileSize) / 2);
    let colored = 0;
    for (let y = 0; y < tileSize; y++) {
      const at = 4 * ((top + y) * padded.width + left);
      assert.deepEqual(padded.data.subarray(at, at + tileSize * 4), unpadded.data.subarray(at, at + tileSize * 4));
      assert.equal(padded.data[at - 4], 255);
      assert.ok(unpadded.data[at - 4] < 255);
      for (let x = 0; x < tileSize; x++) {
        const i = at + 4 * x;
        if (padded.data[i] === padded.data[i + 1] && padded.data[i] === padded.data[i + 2]) continue;
        assert.ok(Math.hypot(x + 0.5 - tileSize / 2, y + 0.5 - tileSize / 2) < tileSize * 0.1);
        colored++;
      }
    }
    assert.equal(colored > 0, logo === "color");
    assert.deepEqual((scanner.scan(padded)).map(code => code.text), ["https://example.org/ticket/73"]);
  }
});

test("multi-code frames require every labeled occurrence in any order", () => {
  const row = { suite: "opencv", expected: ["left", "right", "left"] };
  assert.equal(score(["right", "left", "left"], row), "hit");
  assert.equal(score(["left", "right"], row), "partial");
  assert.equal(score(["right", "left", "wrong"], row), "partial");
  assert.equal(score(["left", "right", "left", "extra"], row), "extra text");
  assert.equal(score(["wrong"], row), "other text");
  assert.equal(score([], row), "miss");
});

test("dataset ranges use inclusive positive image numbers from one suite", () => {
  const barcelona = new Set(["barcelona"]);
  assert.deepEqual(datasetRange("10-10", barcelona), { first: 10, last: 10 });
  for (const value of ["0-1", "5-1", "1.5-6", "1-9007199254740992"]) {
    assert.throws(() => datasetRange(value, barcelona), /inclusive image numbers/);
  }
  assert.throws(() => datasetRange("1-2", new Set(["barcelona", "opencv"])), /one public dataset/);
});

test("web QR ranges read checked-in images in manifest order", async () => {
  const suites = new Set(["web-qr"]);
  const ids = [];
  for await (const item of suiteCases(suites, undefined, datasetRange("48-49", suites))) {
    assert.equal(item.suite, "web-qr");
    assert.equal(item.frame.data.length, item.frame.width * item.frame.height * 4);
    ids.push(item.id);
  }
  assert.deepEqual(ids, ["web-kyle-qr-code-on-book-cover", "web-andrew-qr"]);
  await assert.rejects(suiteCases(suites, undefined, datasetRange("163-163", suites)).next(), /only 162 images/);
});

test("benchmark totals combine hits and negative controls across report parts", () => {
  const totals = {};
  accumulateTotals(totals, [{ suite: "negative", scans: { reader: { status: "clear" } } },
    { suite: "opencv", scans: { reader: { status: "partial" } } }]);
  accumulateTotals(totals, [{ suite: "opencv", scans: { reader: { status: "hit" } } }]);
  assert.deepEqual(totals, { negative: { images: 1, hits: { reader: 1 } }, opencv: { images: 2, hits: { reader: 1 } } });
});

test("web fixtures score exact payload hashes and keep unlabeled frames out of accuracy", () => {
  const hash = createHash("sha384").update("  café").digest("hex");
  const frame = { suite: "web-qr", expectedSHA384: [hash, hash] };
  assert.equal(score(["  café", "  café"], frame), "hit");
  assert.equal(score(["  café"], frame), "partial");
  assert.equal(score(["café"], frame), "other text");
  assert.equal(score(["  café", "  café", "extra"], frame), "extra text");
  const unknown = { suite: "web-qr", unlabeled: true };
  for (const texts of [[], ["candidate"]]) assert.equal(score(texts, unknown), "unlabeled");
  const totals = {};
  accumulateTotals(totals, [
    { ...frame, scans: { reader: { status: "hit" } } },
    { ...unknown, scans: { reader: { status: "unlabeled" } } },
  ]);
  assert.deepEqual(totals["web-qr"], { images: 2, unlabeled: 1, hits: { reader: 1 } });
});

test("mean time includes misses, errors and repeats on exactly the scored positive images", () => {
  function row(suite, status, ms, unlabeled = false) {
    return { suite, unlabeled, scans: { scanner: { status, ms } } };
  }
  const controls = [
    row("negative", "clear", [90, 100]),
    row("web-qr", "unlabeled", [100, 110], true),
  ];
  assert.equal(meanScanTimes(controls, ["scanner"]), undefined);
  const rows = [
    ...controls,
    row("synthetic", "hit", [1, 2]),
    row("opencv", "miss", [3, 4]),
    row("web-qr", "error", [6, 8]),
  ];
  assert.equal(meanScanTimes(rows, ["scanner"]).get("scanner"), 4);
});

test("the Pareto frontier keeps exact ties and uses unrounded times and hit counts", () => {
  const fast = { name: "fast", ms: 0.451, total: 10 };
  const tie = { name: "tie", ms: 0.451, total: 10 };
  const accurate = { name: "accurate", ms: 0.454, total: 12 };
  const points = [
    accurate, fast, tie,
    { name: "slower", ms: 0.453, total: 10 },
    { name: "fewer", ms: 0.454, total: 11 },
    { name: "both", ms: 2, total: 9 },
  ];
  assert.deepEqual(paretoFrontier(points), [fast, tie, accurate]);
  const svg = frontierSvg(points, 12);
  assert.match(svg, /<polyline class="line" points="[^"]+"/);
  assert.match(svg, /class="label"[^>]*>slower</);
  assert.match(svg, /class="best"[^>]*>accurate</);
  assert.doesNotMatch(svg, /NaN|Infinity/);
  assert.throws(() => frontierSvg([{ ...fast, ms: 0 }], 12), /positive, finite/);
});

test("scanner labels reuse embedded logos and keep the package language in the tooltip", () => {
  const svg = frontierSvg([
    { name: "qr", logo: "JavaScript", ms: 1, total: 8 },
    { name: "zxing-wasm", logo: "JavaScript", ms: 2, total: 7 },
    { name: "Open QR (Low)", logo: "open-qr", ms: 3, total: 9 },
  ], 10);
  assert.equal(svg.match(/<symbol id="logo-JavaScript"/g).length, 1);
  assert.equal(svg.match(/<use href="#logo-JavaScript"/g).length, 2);
  assert.match(svg, /<title>zxing-wasm \(JavaScript\)/);
  assert.match(svg, /<use href="#logo-open-qr"/);
  assert.match(svg, /text-anchor:start"[^>]*>Open QR \(Low\)<\/text>/);
  assert.match(svg, /text-anchor:end"[^>]*>qr<\/text>/);
  assert.match(svg, /<path class="axes"/);
  assert.doesNotMatch(svg, /class="(language|grid)"/);
});
