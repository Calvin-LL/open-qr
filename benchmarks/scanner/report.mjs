// Writes RESULTS.md and its Pareto frontier from a results file of run.mjs, with any decoders
// add-native.mjs added to it.
//
//   node report.mjs <results.json>
import { readFile, writeFile } from "node:fs/promises";
import { dirname, join, parse } from "node:path";
import { fileURLToPath } from "node:url";
import { frontierSvg, meanScanTimes, paretoFrontier } from "./frontier.mjs";
import { accumulateTotals } from "./score.mjs";

const [resultsFile, outputFile] = process.argv.slice(2);
if (!resultsFile) throw new Error("usage: node report.mjs <results.json>");
const { metadata, rows, totals = {} } = JSON.parse(await readFile(resultsFile, "utf8"));

if (rows) accumulateTotals(totals, rows);
const suites = [
  ["synthetic", "Distortions"],
  ["large", "Large codes"],
  ["camera", "Camera artifacts"],
  ["styled", "Styled"],
  ["photos", "Photos"],
  ["upstream", "ZXing set"],
  ["eu-dcc", "EU certificates"],
  ["opencv", "OpenCV"],
  ["barcelona", "Barcelona"],
  ["web-qr", "Web QR examples"],
].filter(([suite]) => totals[suite]);
const native = metadata.native ?? {};

function median(samples) {
  const sorted = samples.toSorted((a, b) => a - b);
  return sorted[Math.ceil(0.5 * sorted.length) - 1];
}

// Name the decoder and the binding used to call it. For mobile SDKs, the
// language identifies the client that made the platform request.
const languages = {
  rxing: "Rust",
  rqrr: "Rust",
  java: "Java",
  "zxing-cpp": "C++ via Python",
  zbar: "C via Python",
  opencv: "C++ via Python",
  "apple-vision": "Swift",
  "ml-kit": "Kotlin",
  "qr-scanner-wechat": "C++ via Wasm",
  "zxing-wasm": "C++ via Wasm",
  "@undecaf/zbar-wasm": "C via Wasm",
  "quircs-wasm": "Rust via Wasm",
};

function isOqr(name) {
  return name === "oqr" || name.startsWith("oqr-rust");
}

function language(name) {
  if (isOqr(name)) return;
  return languages[name] ?? (native[name] ? undefined : "JavaScript");
}

// Older result files included the binding in the saved display names.
function readerName(name, short = false) {
  if (name === "oqr") return "oqr";
  if (!native[name]) return short ? name : name + " " + metadata.versions[name];
  const title = short ? native[name].chartLabel : native[name].label;
  if (!isOqr(name) && !languages[name]) return title;
  return title.replace("oqr (Rust, ", "oqr (").replace(/ \((Rust|Java|Python)\)$/, "");
}

function label(name) {
  const title = readerName(name);
  if (isOqr(name)) return "**" + title + "**";
  const lang = language(name);
  if (!lang) return title;
  if (title.endsWith(")")) return title.slice(0, -1) + ", " + lang + ")";
  return title + " (" + lang + ")";
}

const negatives = totals.negative;
function labeledImages(suite) {
  return totals[suite].images - (totals[suite].unlabeled ?? 0);
}

const positives = suites.reduce((sum, [suite]) => sum + labeledImages(suite), 0);
const unlabeled = suites.reduce((sum, [suite]) => sum + (totals[suite].unlabeled ?? 0), 0);
// Keep the Wasm result for Node-only reports. Use native oqr in a combined run.
const hasRust = Object.keys(native).some(name => name.startsWith("oqr-rust"));
const decoders = Object.keys(Object.values(totals)[0].hits)
  .filter(name => name !== "oqr" || !hasRust)
  .map(name => ({ name, total: suites.reduce((sum, [suite]) => sum + totals[suite].hits[name], 0) }))
  .sort((a, b) => b.total - a.total);

const timingRows = rows && (totals.synthetic ? rows.filter(row => row.suite === "synthetic") : rows);
const reportPath = outputFile ?? fileURLToPath(new URL("RESULTS.md", import.meta.url));
const means = rows && meanScanTimes(rows, decoders.map(decoder => decoder.name));

function comparable(name) {
  return !native[name] || Boolean(native[name].chartLabel);
}

function timing(name, ms, digits) {
  if (!Number.isFinite(ms)) return "n/a";
  return ms.toFixed(digits) + (comparable(name) ? "" : " \\*");
}

const chart = [];
if (means) {
  // Only compare readers timed from in-memory color pixels on the same host.
  const points = decoders.filter(({ name }) => comparable(name))
    .map(({ name, total }) => ({
      name: readerName(name, true),
      language: language(name),
      ms: means.get(name), total,
    }));
  const file = outputFile ? parse(reportPath).name + "-frontier.svg" : "frontier.svg";
  await writeFile(join(dirname(reportPath), file), frontierSvg(points, positives));
  const names = paretoFrontier(points).map(point => point.name).join(", ");
  chart.push(
    `![Accuracy vs. mean scan time. The Pareto frontier includes ${names} in order of increasing time.](${encodeURI(file)})`,
    "",
    `Moving from left to right, the Pareto frontier connects each reader that improves on the accuracy of every faster reader. Both axes use the same ${positives.toLocaleString("en-US")} labeled positive images, including misses. The time axis is logarithmic.`,
    "",
  );
}
const header = [
  "Decoder",
  "Total (" + positives + ")",
  ...(positives ? ["Accuracy"] : []),
  ...(means ? ["Mean ms"] : []),
  ...suites.map(([suite, title]) => title + " (" + labeledImages(suite) + ")"),
  "False positives",
  ...(timingRows ? [totals.synthetic ? "Distortion median ms" : "Median ms"] : []),
];
const lines = decoders.map(({ name, total }) => [
  label(name),
  isOqr(name) ? "**" + total + "**" : total,
  ...(positives ? [(100 * total / positives).toFixed(1) + "%"] : []),
  ...(means ? [timing(name, means.get(name), 2)] : []),
  ...suites.map(([suite]) => totals[suite].hits[name]),
  negatives ? negatives.images - negatives.hits[name] : 0,
  ...(timingRows ? [timing(name, median(timingRows.flatMap(row => row.scans[name].ms)), 1)] : []),
]);
const table = [header, ["---", ...header.slice(1).map(() => "---:")], ...lines]
  .map(cells => "| " + cells.join(" | ") + " |")
  .join("\n");

const markdown = [
  "# Scanner benchmark results",
  "",
  "Generated by `report.mjs`. [Reproduce this benchmark](README.md#reproduce-the-published-comparison)",
  "",
  `Each score counts images that match the [expected text](README.md#scoring-and-timing). The benchmark ran on ${metadata.cpu} (${metadata.platform} ${metadata.arch}) with Node ${metadata.node}, ${metadata.repeats} timed call${metadata.repeats === 1 ? "" : "s"} per image and oqr at revision \`${metadata.revision.slice(0, 7)}\`.`,
  "",
  ...(metadata.baselineRevision ? [`The oqr and iOS Vision measurements use the same frames as the other readers, whose results come from the run at \`${metadata.baselineRevision.slice(0, 7)}\`.`, ""] : []),
  ...(metadata.range ? [`Selected dataset images ${metadata.range.first} through ${metadata.range.last}, inclusive.`, ""] : []),
  ...chart,
  table,
  "",
  ...(unlabeled ? [`The run also includes ${unlabeled} images with unverified payloads. Their decoder outputs are in the JSON and excluded from the accuracy totals.`] : []),
  ...(negatives ? [`The false positives column counts reads on the ${negatives.images} negative controls.`] : []),
  timingRows
    ? `The median time covers ${timingRows.length} ${totals.synthetic ? "distortion images (480 by 360 pixels)" : "images in this run"} and includes misses.`
    : "Individual timings and per-part percentiles are in the JSON files listed in the results index.",
  ...(Object.keys(native).length === 0 ? [] : [
    "",
    ...(Object.values(native).some(decoder => !decoder.chartLabel) ? [
      "\\* The chart excludes starred entries because their inputs or execution environments differ from the desktop benchmark.",
      "",
    ] : []),
    "### Readers outside Node",
    "",
    ...decoders.filter(({ name }) => native[name])
      .map(({ name }) => `- **${readerName(name)}** ${native[name].note}`),
  ]),
  "",
].join("\n");
await writeFile(reportPath, markdown);
