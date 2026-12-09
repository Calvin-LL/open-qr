// Writes every benchmark image as a PNG with a manifest, for the decoders
// that cannot run in Node (see native/).
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { PNG } from "pngjs";
import { fixtureCases, photoCases, upstreamCases } from "./corpus.mjs";

const { positionals } = parseArgs({ allowPositionals: true });
const [directory] = positionals;
if (!directory) throw new Error("usage: node export-frames.mjs <directory>");

async function* cases() {
  for (const suite of ["synthetic", "large", "camera", "styled", "negative"]) yield* fixtureCases(suite);
  yield* photoCases();
  yield* upstreamCases();
}

await mkdir(directory, { recursive: true });
const manifest = [];
for await (const { frame, ...item } of cases()) {
  const file = String(manifest.length).padStart(4, "0") + ".png";
  await writeFile(join(directory, file), PNG.sync.write(frame));
  manifest.push({ file, id: item.id, suite: item.suite, width: frame.width, height: frame.height });
}
await writeFile(join(directory, "manifest.json"), JSON.stringify(manifest, undefined, 1) + "\n");
console.log(manifest.length + " images in " + directory);
