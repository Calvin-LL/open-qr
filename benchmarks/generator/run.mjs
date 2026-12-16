// Encodes every payload of the corpus with the JavaScript QR code generators
// and prints what each one produced as JSON on stdout.
//
// Usage: node run.mjs [--no-timing] > out/js.json
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { performance } from "node:perf_hooks";
import { Charset, Byte as NuintunByte, Encoder as NuintunEncoder } from "@nuintun/qrcode";
import { QRCodeDecoderErrorCorrectionLevel, QRCodeEncoder } from "@zxing/library";
import { correction, generate, mode } from "lean-qr";
import encodeQR from "qr";
import qrImage from "qr-image";
import QrJsCode from "qr.js/lib/QRCode.js";
import QrJsLevel from "qr.js/lib/ErrorCorrectLevel.js";
import nodeQrcode from "qrcode";
import qrcodeGenerator from "qrcode-generator";
import QrcodeSvg from "qrcode-svg";
import { encode as uqrEncode } from "uqr";
import { prepareZXingModule, writeBarcode } from "zxing-wasm/writer";

const LEVELS = ["L", "M", "Q", "H"];
const LEVEL_NAMES = { L: "low", M: "medium", Q: "quartile", H: "high" };
const TEXT_ENCODER = new TextEncoder();
const require = createRequire(import.meta.url);
const timing = !process.argv.includes("--no-timing");

function packageVersion(name) {
  const manifest = new URL(`./node_modules/${name}/package.json`, import.meta.url);
  return JSON.parse(readFileSync(manifest, "utf8")).version;
}

function versionOfSize(size) {
  const version = (size - 17) / 4;
  if (!Number.isInteger(version) || version < 1 || version > 40) {
    throw new Error(`${size} modules is not a QR code size`);
  }
  return version;
}

// The error correction level a symbol really has, read from the two top bits
// of its format information (row 8, columns 0 and 1), for libraries that may
// raise the level without saying so. `isDark(row, column)` reads a module.
function levelOfMatrix(isDark) {
  const bits = (isDark(8, 0) ? 2 : 0) + (isDark(8, 1) ? 1 : 0);
  // The stored bits are the level indicator XOR 0b10, the top of the format mask.
  return ["H", "Q", "M", "L"][bits];
}

function qrcodeEncode(text, level) {
  const code = nodeQrcode.create(text, { errorCorrectionLevel: level });
  return { version: code.version, ecLevel: level };
}

function isLatin1(text) {
  return !/[^\u0000-\u00ff]/.test(text);
}

function utf8Bytes(text) {
  return Array.from(TEXT_ENCODER.encode(text));
}

function qrcodeGeneratorEncode(text, level) {
  const code = qrcodeGenerator(0, level);
  code.addData(text);
  code.make();
  return { version: versionOfSize(code.getModuleCount()), ecLevel: level };
}

function paulmillrEncode(text, level) {
  // a border of 1 is the least it takes; the ring is skipped when reading
  const rows = encodeQR(text, "raw", { ecc: LEVEL_NAMES[level], border: 1 });
  return {
    version: versionOfSize(rows.length - 2),
    ecLevel: levelOfMatrix((row, column) => rows[row + 1][column + 1]),
  };
}

function leanQrSymbol(code) {
  return {
    version: versionOfSize(code.size),
    ecLevel: levelOfMatrix((row, column) => code.get(column, row)),
  };
}

function leanQrEncode(text, level) {
  return leanQrSymbol(generate(text, { minCorrectionLevel: correction[level] }));
}

const LEAN_QR_MODES_WITH_KANJI = [
  mode.numeric,
  mode.alphaNumeric,
  mode.ascii,
  mode.iso8859_1,
  mode.shift_jis,
  mode.utf8,
];

function leanQrKanjiEncode(text, level) {
  return leanQrSymbol(
    generate(text, { minCorrectionLevel: correction[level], modes: LEAN_QR_MODES_WITH_KANJI }),
  );
}

function nuintunEncode(text, level) {
  const charset = isLatin1(text) ? Charset.ISO_8859_1 : Charset.UTF_8;
  const code = new NuintunEncoder({ level }).encode(new NuintunByte(text, charset));
  return { version: versionOfSize(code.size), ecLevel: level };
}

function uqrEncodeSymbol(text, level) {
  const code = uqrEncode(text, { ecc: level, border: 0 });
  return { version: code.version, ecLevel: level };
}

function qrcodeSvgEncode(text, level) {
  const code = new QrcodeSvg({ content: text, ecl: level });
  return { version: versionOfSize(code.qrcode.modules.length), ecLevel: level };
}

function zxingJsEncode(text, level) {
  const code = QRCodeEncoder.encode(text, QRCodeDecoderErrorCorrectionLevel[level]);
  return { version: code.getVersion().getVersionNumber(), ecLevel: level };
}

function qrImageEncode(text, level) {
  return { version: versionOfSize(qrImage.matrix(text, level).length), ecLevel: level };
}

function qrImageUrlEncode(text, level) {
  return { version: versionOfSize(qrImage.matrix(text, level, true).length), ecLevel: level };
}

function qrJsEncode(text, level) {
  if (!isLatin1(text)) {
    // it writes the low byte of each UTF-16 unit, so the symbol would hold other text
    throw new Error("cannot encode characters outside ISO-8859-1");
  }
  const code = new QrJsCode(-1, QrJsLevel[level]);
  code.addData(text);
  code.make();
  return { version: versionOfSize(code.getModuleCount()), ecLevel: level };
}

async function zxingWasmEncode(text, level) {
  const result = await writeBarcode(text, {
    format: "QRCode",
    options: `ecLevel=${level}`,
    withQuietZones: false,
    scale: 1,
  });
  if (result.error) {
    throw new Error(result.error);
  }
  const { data, width } = result.symbol;
  return {
    version: versionOfSize(width),
    // the symbol is one byte per module, 0 for a dark one
    ecLevel: levelOfMatrix((row, column) => data[row * width + column] === 0),
  };
}

const LIBRARIES = [
  {
    id: "js-qrcode",
    name: "qrcode (npm)",
    package: "qrcode",
    mode: "QRCode.create, which splits the text into mixed-mode segments itself. Kanji mode needs a caller-supplied Shift JIS table and is off",
    timed: "text to module matrix",
    encode: qrcodeEncode,
  },
  {
    id: "js-qrcode-generator",
    name: "qrcode-generator (npm)",
    package: "qrcode-generator",
    mode: "qrcode(0, level) with automatic type number and UTF-8 bytes. It has no automatic mode choice: addData defaults to Byte",
    timed: "text to module matrix",
    encode: qrcodeGeneratorEncode,
  },
  {
    id: "js-qr",
    name: "qr (npm, paulmillr)",
    package: "qr",
    mode: "encodeQR(text, 'raw') with automatic encoding and version",
    timed: "text to module matrix",
    encode: paulmillrEncode,
  },
  {
    id: "js-lean-qr",
    name: "lean-qr (npm)",
    package: "lean-qr",
    mode: "generate with automatic mixed modes; it raises the level when the version has room",
    timed: "text to module matrix",
    encode: leanQrEncode,
  },
  {
    id: "js-lean-qr-kanji",
    name: "lean-qr, Shift JIS on",
    package: "lean-qr",
    mode: "as lean-qr, with mode.shift_jis added to the modes the automatic choice may use",
    timed: "text to module matrix",
    encode: leanQrKanjiEncode,
  },
  {
    id: "js-nuintun",
    name: "@nuintun/qrcode (npm)",
    package: "@nuintun/qrcode",
    mode: "Encoder.encode(new Byte(text)), with Charset.UTF_8 when the text has characters outside ISO-8859-1. Segments are chosen by the caller, there is no automatic mode",
    timed: "text to module matrix",
    encode: nuintunEncode,
  },
  {
    id: "js-uqr",
    name: "uqr (npm)",
    package: "uqr",
    mode: "encode with automatic segments and version",
    timed: "text to module matrix",
    encode: uqrEncodeSymbol,
  },
  {
    id: "js-qrcode-svg",
    name: "qrcode-svg (npm)",
    package: "qrcode-svg",
    mode: "new QRCode({ content, ecl }) with automatic type number",
    timed: "text to module matrix",
    encode: qrcodeSvgEncode,
  },
  {
    id: "js-zxing-library",
    name: "@zxing/library (npm)",
    package: "@zxing/library",
    mode: "QRCodeEncoder.encode with default hints (one segment)",
    timed: "text to module matrix",
    encode: zxingJsEncode,
  },
  {
    id: "js-qr-image",
    name: "qr-image (npm)",
    package: "qr-image",
    mode: "matrix(text, level) with automatic mode and version",
    timed: "text to module matrix",
    encode: qrImageEncode,
  },
  {
    id: "js-qr-image-url",
    name: "qr-image, parse_url",
    package: "qr-image",
    mode: "matrix(text, level, true): its parse_url option writes a URL in upper case up to the first slash after the scheme, much like Open QR does",
    timed: "text to module matrix",
    encode: qrImageUrlEncode,
  },
  {
    id: "js-qr.js",
    name: "qr.js (npm)",
    package: "qr.js",
    mode: "QRCode(-1, level) with automatic type number, Byte mode only",
    timed: "text to module matrix",
    encode: qrJsEncode,
  },
  {
    id: "js-zxing-wasm",
    name: "zxing-wasm (npm, zxing-cpp)",
    package: "zxing-wasm",
    mode: "writeBarcode with format QRCode and the ecLevel option",
    timed: "text to module matrix plus the SVG, text and image that writeBarcode always returns, through a promise",
    async: true,
    encode: zxingWasmEncode,
  },
];

function median(samples) {
  samples.sort((a, b) => a - b);
  return samples[Math.floor(samples.length / 2)];
}

// Median run time of `run` in nanoseconds: at least 25 calls after a warm-up,
// and as many more as fit in the time budget.
function medianNs(run) {
  const warmUp = 30;
  const minSamples = 25;
  const maxSamples = 2000;
  const budgetMs = 20;
  for (let i = 0; i < warmUp; i++) {
    run();
  }
  const samples = [];
  const started = performance.now();
  while (
    samples.length < minSamples ||
    (samples.length < maxSamples && performance.now() - started < budgetMs)
  ) {
    const sampleStarted = performance.now();
    run();
    samples.push(performance.now() - sampleStarted);
  }
  return Math.round(median(samples) * 1e6);
}

async function medianNsAsync(run) {
  for (let i = 0; i < 30; i++) {
    await run();
  }
  const samples = [];
  const started = performance.now();
  while (samples.length < 25 || (samples.length < 2000 && performance.now() - started < 20)) {
    const sampleStarted = performance.now();
    await run();
    samples.push(performance.now() - sampleStarted);
  }
  return Math.round(median(samples) * 1e6);
}

function checkSymbol(library, payload, level, symbol) {
  if (LEVELS.indexOf(symbol.ecLevel) < LEVELS.indexOf(level)) {
    throw new Error(
      `${library.id} made a level ${symbol.ecLevel} symbol for ${payload.id} when asked for ${level}`,
    );
  }
}

async function measure(library, payload, level) {
  const row = { payload: payload.id, level, library: library.id };
  function run() {
    return library.encode(payload.text, level);
  }
  let symbol;
  try {
    symbol = await run();
  } catch (error) {
    // every library reports a payload that does not fit by throwing
    row.error = String(error?.message ?? error);
    return row;
  }
  checkSymbol(library, payload, level, symbol);
  row.version = symbol.version;
  row.ecLevel = symbol.ecLevel;
  if (timing) {
    row.encodeNs = library.async ? await medianNsAsync(run) : medianNs(run);
  }
  return row;
}

async function main() {
  // qrcode-generator keeps only the low byte of each character unless it is
  // handed another function, which is how its README says to get UTF-8
  qrcodeGenerator.stringToBytes = utf8Bytes;
  // zxing-wasm downloads its WebAssembly from a CDN unless it is handed the local copy
  await prepareZXingModule({
    overrides: { wasmBinary: readFileSync(require.resolve("zxing-wasm/writer/zxing_writer.wasm")) },
    fireImmediately: true,
  });

  const corpus = JSON.parse(readFileSync(new URL("./corpus.json", import.meta.url), "utf8"));
  const results = [];
  for (const payload of corpus.payloads) {
    for (const level of LEVELS) {
      for (const library of LIBRARIES) {
        results.push(await measure(library, payload, level));
      }
    }
    console.error(`encoded ${payload.id}`);
  }

  const output = {
    runner: "js",
    runtime: `Node.js ${process.version}`,
    timing:
      "Median wall time of one call, at least 25 calls after 30 warm-up calls, single thread. encodeNs covers what each library's `timed` says.",
    libraries: LIBRARIES.map((library) => ({
      id: library.id,
      name: library.name,
      language: "JavaScript",
      version: packageVersion(library.package),
      mode: library.mode,
      timed: library.timed,
    })),
    results,
  };
  console.log(JSON.stringify(output, undefined, 2));
}

await main();
