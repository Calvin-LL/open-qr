import assert from "node:assert/strict";
import { test } from "node:test";
import { PNG } from "pngjs";
import { Generator, svgAlpha } from "oqr/generate";
import { ScannedSequence, Scanner } from "oqr/scan";

// A load that fails can be tried again
await assert.rejects(Generator.load(Uint8Array.of(1, 2, 3)));
const generator = await Generator.load();
const scanner = await Scanner.load();

async function read(data, options, size = 600) {
  const png = await generator.generate(data, options).toPng(size);
  const image = PNG.sync.read(Buffer.from(png));
  return scanner.scan({ data: image.data, width: image.width, height: image.height });
}

test("a generated code scans back to its text", async () => {
  const text = "The quick brown fox, 0123456789, 漢字";
  const [code] = await read(text);
  assert.equal(code.text, text);
  // The kanji are stored as Shift JIS, so only plain text has the bytes of its UTF-8
  assert.deepEqual([...(await read("lower case"))[0].bytes], [...Buffer.from("lower case")]);
  const { topLeft, topRight, bottomRight, bottomLeft } = code.corners;
  assert.ok(0 < topLeft.x && topLeft.x < topRight.x && topRight.x < 600);
  assert.ok(0 < topRight.y && topRight.y < bottomRight.y && bottomRight.y < 600);
  assert.ok(Math.abs(bottomLeft.x - topLeft.x) < 5 && Math.abs(bottomLeft.y - bottomRight.y) < 5);
  const { version, errorCorrectionLevel, maskPattern } = generator.generate(text);
  assert.deepEqual(
    [code.version, code.errorCorrectionLevel, code.maskPattern],
    [version, errorCorrectionLevel, maskPattern],
  );
  assert.equal(code.details, undefined);
});

test("a code is an SVG, a PNG or a matrix", async () => {
  const qrCode = generator.generate("three outputs");
  const png = await qrCode.toPng(256);
  assert.deepEqual(Object.keys(qrCode).sort(), [
    "errorCorrectionLevel",
    "maskPattern",
    "matrix",
    "svg",
    "version",
  ]);
  assert.ok(qrCode.svg.startsWith("<svg"));
  assert.ok(png instanceof Uint8Array);
  assert.deepEqual([...png.subarray(1, 4)], [0x50, 0x4e, 0x47]);

  assert.equal(PNG.sync.read(Buffer.from(await qrCode.toPng())).width, 512);
  for (const size of [0, 16385]) {
    await assert.rejects(qrCode.toPng(size), /image size must be 1 to 16384/);
  }

  const { size, data } = qrCode.matrix;
  assert.equal(size, 17 + 4 * qrCode.version);
  assert.ok(data instanceof Uint8Array);
  // A corner of a finder, and the ring of light modules inside it
  assert.equal(data.length, size * size);
  assert.equal(data[0], 1);
  assert.equal(data[size + 1], 0);

  // Drawn at 8 pixels a module with a 4 module quiet zone, it scans
  const side = (size + 8) * 8;
  const gray = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const column = (x >> 3) - 4;
      const row = (y >> 3) - 4;
      if (column >= 0 && row >= 0 && column < size && row < size && data[row * size + column]) {
        gray[y * side + x] = 0;
      }
    }
  }
  assert.equal(scanner.scanGray({ data: gray, width: side, height: side })[0].text, "three outputs");
});

test("details come only on request", async () => {
  const text = "0123456789012345 hello";
  const style = { base: "square" };
  const { details } = generator.generate(text, { style, details: true });
  assert.deepEqual(
    details.segments.map((segment) => segment.mode),
    ["numeric", "byte"],
  );
  assert.ok(details.svgSize > 21);
  assert.ok(details.statistics.length > 0);
  assert.ok(details.rects.modules.length > 0);
  assert.deepEqual(Object.keys(details.segments[0]).sort(), ["bitCount", "mode", "text"]);
  assert.ok(generator.generateSequence(text, 2, { details: true }).every((code) => code.details));

  const qrCode = generator.generate(text, { style });
  const png = await qrCode.toPng(300);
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
  assert.deepEqual(code.details.matrix, qrCode.matrix);
  assert.equal(code.details.moduleRoles.data.length, qrCode.matrix.size ** 2);
  assert.equal(code.details.imageData.width, 300);

  const gray = image.data.filter((_, index) => index % 4 === 0);
  const [fromGray] = scanner.scanGray({ data: gray, width: 300, height: 300 }, { details: true });
  assert.deepEqual(fromGray.details.matrix, qrCode.matrix);
  assert.equal(fromGray.details.imageData, undefined);
});

test("a web address goes in upper case when the code gets smaller", async () => {
  const smallest = generator.generate("https://example.com");
  const asGiven = generator.generate("https://example.com", { autoCapitalizeDomain: false });
  assert.equal(smallest.version, 1);
  assert.equal(asGiven.version, 2);
  assert.equal((await read("https://example.com"))[0].text, "https://EXAMPLE.COM");
});

test("a message splits over a sequence of codes", async () => {
  const text = "A message long enough to be worth splitting over several QR codes. ".repeat(4);
  const generated = generator.generateSequence(text, 3);
  const parity = Buffer.from(text).reduce((parity, byte) => parity ^ byte, 0);
  assert.equal(generated.length, 3);
  assert.ok(generated.every((code) => code.version === generated[0].version));
  assert.deepEqual(
    generated.map((code) => code.structuredAppend),
    [0, 1, 2].map((index) => ({ index, total: 3, parity })),
  );
  assert.equal(generator.generate(text).structuredAppend, undefined);
  assert.throws(() => generator.generateSequence(text, 17));
  assert.throws(() => generator.generateSequence("hello", 6));

  async function scan(qrCode, size = 500) {
    const image = PNG.sync.read(Buffer.from(await qrCode.toPng(size)));
    return scanner.scan({ data: image.data, width: image.width, height: image.height })[0];
  }
  const codes = await Promise.all(generated.map((qrCode) => scan(qrCode)));
  codes.forEach((code, index) => assert.deepEqual(code.structuredAppend, { index, total: 3, parity }));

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
  const other = generator.generateSequence("another message, also split in three", 3);
  assert.equal(scanned.add(await scan(other[0])), false);
  assert.equal(scanned.add(await scan(generator.generate("on its own"), 300)), false);
  assert.equal(scanned.text, text);
  scanned.clear();
  assert.deepEqual([scanned.total, scanned.parity], [undefined, undefined]);
});

test("raw bytes round trip through a padded grayscale frame", async () => {
  const message = Uint8Array.from([0x00, 0xff, 0x80, 0x7f]);
  const png = await generator.generate(message).toPng(300);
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

test("segments are encoded as they are given", async () => {
  const segments = [
    { mode: "numeric", text: "0123456789" },
    { mode: "alphanumeric", text: "HELLO" },
    { mode: "byte", bytes: Buffer.from(" world") },
    { mode: "auto", text: "12345678" },
  ];
  const { details } = generator.generate(segments, { details: true });
  assert.deepEqual(
    details.segments.map((segment) => segment.mode),
    ["numeric", "alphanumeric", "byte", "numeric"],
  );
  assert.equal((await read(segments))[0].text, "0123456789HELLO world12345678");
  assert.throws(() => generator.generate([{ mode: "numeric", text: "abc" }]));
});

test("an image goes in the middle of the code", async () => {
  const text = "https://example.com/a-code-with-a-logo-in-the-middle";
  const side = 64;
  const alpha = { data: new Uint8Array(side * side).fill(255), width: side, height: side };
  const markup = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1" fill="#1d4ed8"/></svg>`;
  function withImage(image) {
    return { minErrorCorrectionLevel: "high", image: { maxSize: 0.3, ...image } };
  }
  const rendered = await svgAlpha(markup);
  assert.deepEqual([rendered.width, rendered.height, rendered.data.length], [256, 256, 256 * 256]);
  assert.ok(rendered.data.every((value) => value === 255));
  await assert.rejects(svgAlpha("not an svg"), /Invalid SVG image/);
  const svg = withImage({ svg: markup, alpha: rendered });
  const { details } = generator.generate(text, { ...svg, details: true });
  assert.ok(details.rects.image.width > 0);
  assert.ok(generator.generate(text, svg).svg.includes("1d4ed8"));
  assert.equal((await read(text, svg))[0].text, text);
  // Nothing is kept from one call to the next
  assert.ok(!generator.generate(text).svg.includes("1d4ed8"));
  const withAlpha = generator.generate(text, withImage({ svg: markup, alpha }));
  assert.ok(withAlpha.svg.includes("1d4ed8"));

  const pixels = { data: new Uint8ClampedArray(side * side * 4).fill(255), width: side, height: side };
  assert.ok(generator.generate(text, withImage({ pixels })).svg.includes("data:image/png;base64,"));
  assert.equal((await read(text, withImage({ pixels })))[0].text, text);

  const link = { url: "https://example.com/logo.png", width: side, height: side };
  assert.ok(generator.generate(text, withImage(link)).svg.includes(link.url));

  for (const image of [
    { svg: markup, alpha: { ...alpha, data: new Uint8Array(3) } },
    { svg: markup },
    { pixels: { ...pixels, width: 1 } },
    { ...link, alpha: new Uint8Array(3) },
    { svg: markup, margin: 2 },
  ]) {
    assert.throws(() => generator.generate(text, withImage(image)), Error);
  }
});

test("a canvas, an image or a video frame is read at its own size", async () => {
  const { data } = PNG.sync.read(Buffer.from(await generator.generate("drawn").toPng(300)));
  const sizes = [];
  // Node has no canvas, so this one only notes its size and returns the pixels
  globalThis.OffscreenCanvas = class {
    constructor(width, height) {
      Object.assign(this, { width, height });
    }
    getContext() {
      return {
        canvas: this,
        clearRect() {},
        drawImage(_source, _x, _y, width, height) {
          sizes.push([width, height]);
        },
        getImageData: (_x, _y, width, height) => ({ data, width, height }),
      };
    }
  };
  try {
    for (const source of [
      { width: 300, height: 300 },
      { width: 10, height: 10, naturalWidth: 300, naturalHeight: 300 },
      { width: 10, height: 10, videoWidth: 300, videoHeight: 300 },
      { codedWidth: 304, codedHeight: 304, displayWidth: 300, displayHeight: 300 },
      { width: { baseVal: { value: 300 } }, height: { baseVal: { value: 300 } } },
    ]) {
      assert.equal(scanner.scan(source)[0].text, "drawn");
      assert.deepEqual(sizes.pop(), [300, 300]);
    }
  } finally {
    delete globalThis.OffscreenCanvas;
  }
});

test("failures are errors with a message", async () => {
  assert.throws(() => generator.generate(new Uint8Array(3000)), {
    name: "Error",
    message: "Data too large to fit in a QR code",
  });
  assert.throws(() => generator.generate("a", { style: { modules: { color: "blue" } } }), Error);
  assert.throws(() => scanner.scan({ data: new Uint8Array(3), width: 10, height: 10 }), Error);
});

test("both halves are also on the package root", async () => {
  const { generate, scan } = await import("oqr");
  assert.equal(generate.Generator, Generator);
  assert.equal(scan.Scanner, Scanner);
});

test("a style names a base and only what it changes", async () => {
  function svg(style) {
    return generator.generate("Open QR", { style }).svg;
  }
  assert.equal(svg(undefined), svg({}));
  assert.equal(svg({ base: "rounded" }), svg({}));
  assert.notEqual(svg({ base: "square" }), svg({}));
  assert.ok(svg({ modules: { color: "#1d4ed8" } }).toLowerCase().includes("1d4ed8"));
  assert.equal(
    svg({ finderOuter: { radius: 1 } }),
    svg({ finderOuter: { topLeftRadius: 1, topRightRadius: 1, bottomRightRadius: 1, bottomLeftRadius: 1 } }),
  );
  assert.notEqual(svg({ finderOuter: { radius: 1, topLeftRadius: 2 } }), svg({ finderOuter: { radius: 1 } }));
  assert.notEqual(svg({ base: "square", finderOuter: { topLeftRadius: 2 } }), svg({ base: "square" }));
  assert.throws(() => svg({ base: "wavy" }), Error);
});

test("scanner accepts low, medium, and high effort and rejects invalid values", async () => {
  const png = await generator.generate("effort test").toPng(400);
  const image = PNG.sync.read(Buffer.from(png));
  const frame = { data: image.data, width: image.width, height: image.height };

  for (const effort of ["low", "medium", "high"]) {
    const [code] = scanner.scan(frame, { effort });
    assert.equal(code.text, "effort test");
  }
  assert.equal(scanner.scan(frame, {})[0].text, "effort test");
  assert.throws(() => scanner.scan(frame, { effort: "ultra" }), /Invalid scan effort/);
});
