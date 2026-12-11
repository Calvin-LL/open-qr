import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import jpeg from "jpeg-js";
import { PNG } from "pngjs";

export async function* fixtureCases(suite, selectedIds, range) {
  const directory = new URL(`./fixtures/${suite}/`, import.meta.url);
  const cases = JSON.parse(await readFile(new URL("cases.json", directory), "utf8"));
  if (range && range.last > cases.length) throw new Error(`${suite} has only ${cases.length} images`);
  const selected = range ? cases.slice(range.first - 1, range.last) : cases;
  for (const item of selected) {
    if (selectedIds && !selectedIds.has(item.id)) continue;
    const bytes = await readFile(new URL(item.id + ".png", directory));
    const { width, height, data } = PNG.sync.read(bytes);
    yield {
      ...item, suite,
      frame: { width, height, data: new Uint8ClampedArray(data.buffer, data.byteOffset, data.byteLength) },
    };
  }
}

export async function* photoCases() {
  const subjects = [
    {
      group: "printed packaging", expected: "https://burgerkingca.app.link/SzM1zoP8lXb",
      photos: ["burger-king-crown"],
    },
    {
      group: "digital signage", expected: "https://www.aberdeencentre.com/en/home.php",
      photos: ["aberdeen-centre-screen-1", "aberdeen-centre-screen-2", "aberdeen-centre-screen-3"],
    },
  ];
  for (const { group, expected, photos } of subjects) {
    for (const id of photos) {
      const bytes = await readFile(new URL(`./fixtures/photos/${id}.jpg`, import.meta.url));
      const { width, height, data } = jpeg.decode(bytes, { useTArray: true });
      yield {
        id, group, suite: "photos", expected,
        frame: { width, height, data: new Uint8ClampedArray(data.buffer, data.byteOffset, data.byteLength) },
      };
    }
  }
}

export async function* upstreamCases(directory = fileURLToPath(new URL("./fixtures/zxing/", import.meta.url))) {
  for (const [group, count] of [["qrcode-1", 20], ["qrcode-2", 35]]) {
    const base = join(directory, group);
    const names = (await readdir(base)).filter(name => name.endsWith(".png")).sort();
    if (names.length !== count) throw new Error(`Expected ${count} PNGs in ${base}`);
    for (const name of names) {
      const stem = name.slice(0, -4);
      const { data, width, height } = PNG.sync.read(await readFile(join(base, name)));
      // Composite transparent PNGs on white so every reader sees the same paper color.
      for (let i = 0; i < data.length; i += 4) {
        const alpha = data[i + 3] / 255;
        for (let c = 0; c < 3; c++) data[i + c] = Math.round(255 + alpha * (data[i + c] - 255));
        data[i + 3] = 255;
      }
      const id = group + "/" + stem;
      let expected = await readFile(join(base, stem + ".txt"), "utf8");
      // ZXing 3.5.3's qrcode-2/13.txt omits the "y" in "photography"; the
      // Reed-Solomon-verified QR payload in 13.png is "photography".
      if (id === "qrcode-2/13" && expected === "The 2005 USGS aerial photograph of the Washington Monument is censored.") {
        expected = "The 2005 USGS aerial photography of the Washington Monument is censored.";
      }
      yield { id, group, suite: "upstream", expected,
        frame: { width, height, data: new Uint8ClampedArray(data) } };
    }
  }
}

export const bundledSuites = ["synthetic", "large", "camera", "styled", "negative", "photos", "upstream"];
export const datasetSuites = ["eu-dcc", "opencv", "barcelona", "web-qr"];

export function datasetRange(value, suites) {
  if (value === undefined) return;
  if (suites.size !== 1 || !datasetSuites.includes([...suites][0])) {
    throw new Error("--range requires one public dataset suite");
  }
  const match = /^(\d+)-(\d+)$/.exec(value);
  const [first, last] = match ? match.slice(1).map(Number) : [];
  if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) || first < 1 || last < first) {
    throw new Error("--range expects inclusive image numbers, for example 1-1000");
  }
  return { first, last };
}

function* datasetCases(suite, range) {
  const path = fileURLToPath(new URL(`../datasets/cache/${suite}.sqlite`, import.meta.url));
  let database;
  try {
    database = new DatabaseSync(path, { readOnly: true });
  } catch (cause) {
    throw new Error(`Prepare this suite with python3 benchmarks/datasets/prepare.py ${suite}`, { cause });
  }
  try {
    const last = database.prepare("SELECT max(rowid) AS last FROM cases").get().last;
    if (range && range.last > last) throw new Error(`${suite} has only ${last} images`);
    const query = database.prepare("SELECT metadata, image FROM cases WHERE rowid BETWEEN ? AND ? ORDER BY rowid");
    for (const { metadata, image } of query.iterate(range?.first ?? 1, range?.last ?? last)) {
      const bytes = Buffer.from(image.buffer, image.byteOffset, image.byteLength);
      const { width, height, data } = bytes[0] === 0x89 ? PNG.sync.read(bytes) : jpeg.decode(bytes, { useTArray: true });
      yield { ...JSON.parse(metadata), suite,
        frame: { width, height, data: new Uint8ClampedArray(data.buffer, data.byteOffset, data.byteLength) } };
    }
  } finally {
    database.close();
  }
}

export async function* suiteCases(suites, zxingDirectory, range) {
  for (const suite of suites) {
    if (suite === "photos") yield* photoCases();
    else if (suite === "upstream") yield* upstreamCases(zxingDirectory);
    else if (suite === "web-qr" || bundledSuites.includes(suite)) yield* fixtureCases(suite, undefined, range);
    // The published comparison uses only the print/capture experiment (batch3/channel_2).
    else if (suite === "barcelona-print") yield* datasetCases("barcelona", { first: 360439, last: 362310 });
    else if (datasetSuites.includes(suite)) yield* datasetCases(suite, range);
    else throw new Error("Unknown suite: " + suite);
  }
}
