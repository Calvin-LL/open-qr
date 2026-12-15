import assert from "node:assert/strict";
import { test } from "node:test";
import { PNG } from "pngjs";
import {
  generateQrCode,
  generateQrCodeSequence,
  generateQrCodeWithPng,
  init,
  qrCodeToPng,
  squarePng,
} from "oqr/generate";
import { Scanner } from "oqr/scan";

await init();
const scanner = await Scanner.load();

function read(input, size = 600) {
  const { png } = generateQrCodeWithPng(input, size);
  const image = PNG.sync.read(Buffer.from(png));
  return scanner.scan({ data: image.data, width: image.width, height: image.height });
}

test("a generated code scans back to its text", () => {
  const text = "The quick brown fox, 0123456789, 漢字";
  const [code] = read({ data: { text } });
  assert.equal(code.text, text);
  // The kanji are stored as Shift JIS, so only plain text has the bytes of its UTF-8
  assert.deepEqual([...read({ data: { text: "lower case" } })[0].bytes], [...Buffer.from("lower case")]);
  assert.equal(code.corners.length, 4);
  assert.equal(code.bitMatrix.dimension, 17 + 4 * code.version);
});

test("a web address goes in upper case when the code gets smaller", () => {
  const smallest = generateQrCode({ data: { text: "https://example.com" } });
  const asGiven = generateQrCode({
    data: { text: "https://example.com" },
    encoding: { autoCapitalizeDomain: false },
  });
  assert.equal(smallest.version, 1);
  assert.equal(asGiven.version, 2);
  assert.equal(read({ data: { text: "https://example.com" } })[0].text, "https://EXAMPLE.COM");
});

test("the result carries an SVG and a PNG", () => {
  const { qrCode, png } = generateQrCodeWithPng({ data: { text: "oqr" } }, 256);
  assert.ok(qrCode.svg.startsWith("<svg"));
  assert.ok(png instanceof Uint8Array);
  assert.deepEqual([...png.subarray(1, 4)], [0x50, 0x4e, 0x47]);
});

test("a message splits over a sequence of codes", () => {
  const text = "A message long enough to be worth splitting over several QR codes. ".repeat(4);
  const { symbols, parity } = generateQrCodeSequence({ data: { text } }, 3);
  assert.equal(symbols.length, 3);
  assert.ok(symbols.every((symbol) => symbol.version === symbols[0].version));
  assert.equal(
    parity,
    Buffer.from(text).reduce((parity, byte) => parity ^ byte, 0),
  );
  assert.throws(() => generateQrCodeSequence({ data: { text } }, 17));
  assert.throws(() => generateQrCodeSequence({ data: { text: "hello" } }, 6));

  const parts = symbols.map((symbol, index) => {
    const image = PNG.sync.read(Buffer.from(qrCodeToPng(symbol, 500)));
    const [code] = scanner.scan({ data: image.data, width: image.width, height: image.height });
    assert.deepEqual(code.structuredAppend, { index, total: 3, parity });
    return code.text;
  });
  assert.equal(parts.join(""), text);
});

test("raw bytes round trip through a padded grayscale frame", () => {
  const message = Uint8Array.from([0x00, 0xff, 0x80, 0x7f]);
  const { png } = generateQrCodeWithPng({ data: { bytes: [...message] } }, 300);
  const { data: rgba, width, height } = PNG.sync.read(Buffer.from(png));
  const rowStride = width + 20;
  const gray = new Uint8Array(rowStride * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      gray[y * rowStride + x] = rgba[(y * width + x) * 4];
    }
  }

  const [padded] = scanner.scanGray({ data: gray, width, height, rowStride });
  assert.deepEqual([...padded.bytes], [...message]);
  const packed = gray.filter((_, index) => index % rowStride < width);
  const [code] = scanner.scanGray({ data: packed, width, height }, { effort: "low" });
  assert.deepEqual([...code.bytes], [...message]);
  assert.throws(() => scanner.scanGray({ data: gray.subarray(0, 99), width: 10, height: 10 }));
});

test("a square PNG has whole pixels for every module", () => {
  const image = PNG.sync.read(Buffer.from(squarePng("hello", 3)));
  assert.equal(image.width, (21 + 2 * 4) * 3);
  assert.equal(scanner.scan({ data: image.data, width: image.width, height: image.height })[0].text, "hello");
  assert.throws(() => squarePng("hello", 0));
});

test("both halves are also on the package root", async () => {
  const { generate, scan } = await import("oqr");
  assert.equal(generate.generateQrCode, generateQrCode);
  assert.equal(scan.Scanner, Scanner);
});

test("a style names a base and only what it changes", () => {
  const data = { text: "oqr" };
  const svg = (style) => generateQrCode({ data, style }).svg;
  assert.equal(svg(undefined), svg({}));
  assert.equal(svg({ base: "rounded" }), svg({}));
  assert.notEqual(svg({ base: "square" }), svg({}));
  assert.ok(svg({ modules: { color: "#1d4ed8" } }).toLowerCase().includes("1d4ed8"));
  assert.notEqual(svg({ base: "square", finderOuter: { topLeftRadius: 2 } }), svg({ base: "square" }));
  assert.throws(() => svg({ base: "wavy" }));
});

test("scanner accepts low, medium, and high effort and rejects invalid values", () => {
  const { png } = generateQrCodeWithPng({ data: { text: "effort test" } }, 400);
  const image = PNG.sync.read(Buffer.from(png));
  const frame = { data: image.data, width: image.width, height: image.height };

  for (const effort of ["low", "medium", "high"]) {
    const [code] = scanner.scan(frame, { effort });
    assert.equal(code.text, "effort test");
  }
  assert.equal(scanner.scan(frame, {})[0].text, "effort test");
  assert.throws(() => scanner.scan(frame, { effort: "ultra" }), /Invalid scan effort/);
});
