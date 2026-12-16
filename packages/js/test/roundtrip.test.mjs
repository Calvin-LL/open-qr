import assert from "node:assert/strict";
import { test } from "node:test";
import { PNG } from "pngjs";
import { generateQrCode, generateQrCodeSequence, init } from "open-qr/generate";
import { ScannedSequence, Scanner } from "open-qr/scan";

await init();
const scanner = await Scanner.load();

function read(data, options, size = 600) {
  const png = generateQrCode(data, options).toPng(size);
  const image = PNG.sync.read(Buffer.from(png));
  return scanner.scan({ data: image.data, width: image.width, height: image.height });
}

test("a generated code scans back to its text", () => {
  const text = "The quick brown fox, 0123456789, 漢字";
  const [code] = read(text);
  assert.equal(code.text, text);
  // The kanji are stored as Shift JIS, so only plain text has the bytes of its UTF-8
  assert.deepEqual([...read("lower case")[0].bytes], [...Buffer.from("lower case")]);
  assert.equal(code.corners.length, 4);
  assert.ok(code.corners.every(({ x, y }) => x > 0 && x < 600 && y > 0 && y < 600));
  const { version, errorCorrectionLevel, maskPattern } = generateQrCode(text);
  assert.deepEqual(
    [code.version, code.errorCorrectionLevel, code.maskPattern],
    [version, errorCorrectionLevel, maskPattern],
  );
  assert.equal(code.details, undefined);
});

test("a code is an SVG, a PNG or a bit matrix", () => {
  const qrCode = generateQrCode("three outputs");
  const png = qrCode.toPng(256);
  assert.deepEqual(Object.keys(qrCode).sort(), [
    "bitMatrix",
    "errorCorrectionLevel",
    "maskPattern",
    "svg",
    "version",
  ]);
  assert.ok(qrCode.svg.startsWith("<svg"));
  assert.ok(png instanceof Uint8Array);
  assert.deepEqual([...png.subarray(1, 4)], [0x50, 0x4e, 0x47]);

  const { bitMatrix } = qrCode;
  assert.equal(bitMatrix.dimension, 17 + 4 * qrCode.version);
  assert.ok(bitMatrix.data instanceof Uint8Array);
  // A corner of a finder, and the ring of light modules inside it
  const { dimension, data } = bitMatrix;
  assert.equal(data.length, dimension * dimension);
  assert.equal(data[0], 1);
  assert.equal(data[dimension + 1], 0);

  // Drawn at 8 pixels a module with a 4 module quiet zone, it scans
  const side = (dimension + 8) * 8;
  const gray = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const column = (x >> 3) - 4;
      const row = (y >> 3) - 4;
      if (column >= 0 && row >= 0 && column < dimension && row < dimension && data[row * dimension + column]) {
        gray[y * side + x] = 0;
      }
    }
  }
  assert.equal(scanner.scanGray({ data: gray, width: side, height: side })[0].text, "three outputs");
});

test("details come only on request", () => {
  const text = "0123456789012345 hello";
  const style = { base: "square" };
  const { details } = generateQrCode(text, { style, details: true });
  assert.deepEqual(
    details.segments.map((segment) => segment.mode),
    ["numeric", "byte"],
  );
  assert.ok(details.svgSize > 21);
  assert.ok(details.statistics.length > 0);
  assert.ok(details.rects.modules.length > 0);
  assert.deepEqual(Object.keys(details.segments[0]).sort(), ["bitCount", "mode", "text"]);
  assert.ok(generateQrCodeSequence(text, 2, { details: true }).every((code) => code.details));

  const qrCode = generateQrCode(text, { style });
  const png = qrCode.toPng(300);
  const image = PNG.sync.read(Buffer.from(png));
  const frame = { data: image.data, width: image.width, height: image.height };
  const [code] = scanner.scan(frame, { details: true });
  assert.deepEqual(
    code.details.segments.map(({ mode, text }) => [mode, text]),
    [
      ["numeric", "0123456789012345"],
      ["byte", " hello"],
    ],
  );
  // A clean render samples back to exactly the modules it was drawn from
  assert.deepEqual(code.details.bitMatrix, qrCode.bitMatrix);
  assert.equal(code.details.moduleRoles.data.length, qrCode.bitMatrix.dimension ** 2);
  assert.equal(code.details.imageData.width, 300);

  const gray = image.data.filter((_, index) => index % 4 === 0);
  const [fromGray] = scanner.scanGray({ data: gray, width: 300, height: 300 }, { details: true });
  assert.deepEqual(fromGray.details.bitMatrix, qrCode.bitMatrix);
  assert.equal(fromGray.details.imageData, undefined);
});

test("a web address goes in upper case when the code gets smaller", () => {
  const smallest = generateQrCode("https://example.com");
  const asGiven = generateQrCode("https://example.com", { autoCapitalizeDomain: false });
  assert.equal(smallest.version, 1);
  assert.equal(asGiven.version, 2);
  assert.equal(read("https://example.com")[0].text, "https://EXAMPLE.COM");
});

test("a message splits over a sequence of codes", () => {
  const text = "A message long enough to be worth splitting over several QR codes. ".repeat(4);
  const generated = generateQrCodeSequence(text, 3);
  const parity = Buffer.from(text).reduce((parity, byte) => parity ^ byte, 0);
  assert.equal(generated.length, 3);
  assert.ok(generated.every((code) => code.version === generated[0].version));
  assert.deepEqual(
    generated.map((code) => code.structuredAppend),
    [0, 1, 2].map((index) => ({ index, total: 3, parity })),
  );
  assert.equal(generateQrCode(text).structuredAppend, undefined);
  assert.throws(() => generateQrCodeSequence(text, 17));
  assert.throws(() => generateQrCodeSequence("hello", 6));

  function scan(qrCode, size = 500) {
    const image = PNG.sync.read(Buffer.from(qrCode.toPng(size)));
    return scanner.scan({ data: image.data, width: image.width, height: image.height })[0];
  }
  const codes = generated.map((qrCode, index) => {
    const code = scan(qrCode);
    assert.deepEqual(code.structuredAppend, { index, total: 3, parity });
    return code;
  });

  // The parts join whatever order they are scanned in
  const scanned = new ScannedSequence();
  assert.deepEqual([scanned.total, scanned.text, scanned.isComplete], [undefined, undefined, false]);
  assert.ok(scanned.add(codes[2]));
  assert.deepEqual([scanned.total, scanned.parity], [3, parity]);
  assert.deepEqual(scanned.missing, [0, 1]);
  assert.ok(scanned.add(codes[0]) && scanned.add(codes[0]));
  assert.deepEqual([scanned.text, scanned.bytes], [undefined, undefined]);
  assert.ok(scanned.add(codes[1]));
  assert.ok(scanned.isComplete);
  assert.deepEqual(scanned.missing, []);
  assert.equal(scanned.text, text);
  assert.deepEqual([...scanned.bytes], [...Buffer.from(text)]);
  assert.equal(new ScannedSequence(codes).text, text);

  // Codes that are not parts of this message are refused
  const other = generateQrCodeSequence("another message, also split in three", 3);
  assert.equal(scanned.add(scan(other[0])), false);
  assert.equal(scanned.add(scan(generateQrCode("on its own"), 300)), false);
  assert.equal(scanned.text, text);
  scanned.clear();
  assert.deepEqual([scanned.total, scanned.parity], [undefined, undefined]);
});

test("raw bytes round trip through a padded grayscale frame", () => {
  const message = Uint8Array.from([0x00, 0xff, 0x80, 0x7f]);
  const png = generateQrCode(message).toPng(300);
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

test("segments are encoded as they are given", () => {
  const segments = [
    { mode: "numeric", text: "0123456789" },
    { mode: "alphanumeric", text: "HELLO" },
    { mode: "byte", bytes: Buffer.from(" world") },
    { mode: "auto", text: "12345678" },
  ];
  const { details } = generateQrCode(segments, { details: true });
  assert.deepEqual(
    details.segments.map((segment) => segment.mode),
    ["numeric", "alphanumeric", "byte", "numeric"],
  );
  assert.equal(read(segments)[0].text, "0123456789HELLO world12345678");
  assert.throws(() => generateQrCode([{ mode: "numeric", text: "abc" }]));
});

test("an image goes in the middle of the code", () => {
  const text = "https://example.com/a-code-with-a-logo-in-the-middle";
  const side = 64;
  const image = {
    svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1" fill="#1d4ed8"/></svg>`,
    alpha: new Uint8Array(side * side).fill(255),
    width: side,
    height: side,
    maxSize: 0.3,
  };
  const options = { errorCorrectionLevel: "high", image };
  const { svg, details } = generateQrCode(text, { ...options, details: true });
  assert.ok(svg.includes("1d4ed8"));
  assert.ok(details.rects.image.width > 0);
  assert.equal(read(text, options)[0].text, text);
  // Nothing is kept from one call to the next
  assert.ok(!generateQrCode(text).svg.includes("1d4ed8"));

  const linked = generateQrCode(text, {
    errorCorrectionLevel: "high",
    image: { url: "https://example.com/logo.png", width: side, height: side },
  });
  assert.ok(linked.svg.includes("https://example.com/logo.png"));
  assert.throws(() => generateQrCode(text, { image: { ...image, alpha: new Uint8Array(3) } }));
  assert.throws(() => generateQrCode(text, { image: { width: side, height: side } }));
});

test("both halves are also on the package root", async () => {
  const { generate, scan } = await import("open-qr");
  assert.equal(generate.generateQrCode, generateQrCode);
  assert.equal(scan.Scanner, Scanner);
});

test("a style names a base and only what it changes", () => {
  function svg(style) {
    return generateQrCode("Open QR", { style }).svg;
  }
  assert.equal(svg(undefined), svg({}));
  assert.equal(svg({ base: "rounded" }), svg({}));
  assert.notEqual(svg({ base: "square" }), svg({}));
  assert.ok(svg({ modules: { color: "#1d4ed8" } }).toLowerCase().includes("1d4ed8"));
  assert.notEqual(svg({ base: "square", finderOuter: { topLeftRadius: 2 } }), svg({ base: "square" }));
  assert.throws(() => svg({ base: "wavy" }));
});

test("scanner accepts low, medium, and high effort and rejects invalid values", () => {
  const png = generateQrCode("effort test").toPng(400);
  const image = PNG.sync.read(Buffer.from(png));
  const frame = { data: image.data, width: image.width, height: image.height };

  for (const effort of ["low", "medium", "high"]) {
    const [code] = scanner.scan(frame, { effort });
    assert.equal(code.text, "effort test");
  }
  assert.equal(scanner.scan(frame, {})[0].text, "effort test");
  assert.throws(() => scanner.scan(frame, { effort: "ultra" }), /Invalid scan effort/);
});
