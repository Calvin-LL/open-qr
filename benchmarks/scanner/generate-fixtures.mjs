import { mkdir, writeFile } from "node:fs/promises";
import { PNG } from "pngjs";
import { cameraCases } from "./camera.mjs";
import { largeCases } from "./large-codes.mjs";
import { styledCases } from "./styled.mjs";
import { negativeCases, syntheticCases } from "./synthetic.mjs";

function isOpaqueGrayscale(data) {
  for (let i = 0; i < data.length; i += 4) {
    if (data[i] !== data[i + 1] || data[i] !== data[i + 2] || data[i + 3] !== 255) return false;
  }
  return true;
}

const generators = {
  synthetic: syntheticCases,
  large: largeCases,
  camera: cameraCases,
  styled: styledCases,
  negative: negativeCases,
};
for (const [suite, generate] of Object.entries(generators)) {
  const directory = new URL(`./fixtures/${suite}/`, import.meta.url);
  await mkdir(directory, { recursive: true });
  const metadata = [];
  for await (const { frame, ...item } of generate()) {
    const colorType = isOpaqueGrayscale(frame.data) ? 0 : 6;
    const png = PNG.sync.write(frame, { colorType, deflateStrategy: 0 });
    await writeFile(new URL(item.id + ".png", directory), png);
    metadata.push(item);
  }
  await writeFile(new URL("cases.json", directory), JSON.stringify(metadata, undefined, 2) + "\n");
  console.log(`Wrote ${metadata.length} ${suite} fixtures`);
}
