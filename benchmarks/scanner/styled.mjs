import { readFile } from "node:fs/promises";
import { PNG } from "pngjs";
import { defocusRGBA } from "./camera.mjs";
import { randomSource } from "./printed-symbol.mjs";

export const styles = ["square", "dots", "joined", "leaf"];
export const logoTypes = ["none", "color", "bw"];
export const seeds = [73, 109, 137];
export const version = 5;
export const pitch = 5;
export const tileSize = (17 + version * 4) * pitch;
export const atlasFile = new URL("./fixtures/qr-rs-1.0.67.png", import.meta.url);

export function* tiles() {
  for (const [column, style] of styles.entries()) {
    for (const [i, seed] of seeds.entries()) {
      for (const [j, logo] of logoTypes.entries()) {
        yield { style, seed, logo, expected: "https://example.org/ticket/" + seed,
          mask: seed % 8, logoFraction: logo === "none" ? 0 : [0.18, 0.24, 0.30][i],
          tileX: column * tileSize, tileY: (logoTypes.length * i + j) * tileSize };
      }
    }
  }
}

function background(seed) {
  const width = 360;
  const height = 280;
  const data = new Uint8ClampedArray(width * height * 4);
  const random = randomSource(seed);
  // A printed halftone surround remains fixed when white padding is removed.
  for (let y = 0; y < height; y += pitch) {
    for (let x = 0; x < width; x += pitch) {
      const tone = random() < 0.48 ? 65 : 202;
      for (let dy = 0; dy < pitch; dy++) {
        for (let dx = 0; dx < pitch; dx++) {
          const at = 4 * ((y + dy) * width + x + dx);
          data[at] = tone + 10;
          data[at + 1] = tone + 7;
          data[at + 2] = tone;
          data[at + 3] = 255;
        }
      }
    }
  }
  return { width, height, data };
}

function compose(atlas, tile, base, quietModules) {
  const { width, height } = base;
  const data = base.data.slice();
  const left = Math.floor((width - tileSize) / 2);
  const top = Math.floor((height - tileSize) / 2);
  const pad = quietModules * pitch;
  for (let y = top - pad; y < top + tileSize + pad; y++) {
    data.fill(255, 4 * (y * width + left - pad), 4 * (y * width + left + tileSize + pad));
  }
  for (let y = 0; y < tileSize; y++) {
    const at = 4 * ((tile.tileY + y) * atlas.width + tile.tileX);
    data.set(atlas.data.subarray(at, at + tileSize * 4), 4 * ((top + y) * width + left));
  }
  return { width, height, data };
}

export async function* styledCases() {
  const atlas = PNG.sync.read(await readFile(atlasFile));
  if (atlas.width !== styles.length * tileSize || atlas.height !== seeds.length * logoTypes.length * tileSize) {
    throw new Error("Unexpected qr.rs fixture atlas dimensions");
  }
  const backgrounds = new Map(seeds.map(seed => [seed, background(seed)]));
  for (const tile of tiles()) {
    const { seed, style, logo, mask, logoFraction, expected } = tile;
    for (const quietModules of [4, 0]) {
      const sharp = compose(atlas, tile, backgrounds.get(seed), quietModules);
      for (const focusRadius of [0, 3]) {
        yield {
          id: ["styled", style, seed, logo, "q" + quietModules, "r" + focusRadius].join("_"),
          suite: "styled", group: style, level: logo, style, seed, logo, logoFraction, quietModules, focusRadius,
          version, ecc: "H", mask, pixelsPerModule: pitch, expected,
          frame: focusRadius ? defocusRGBA(sharp, focusRadius) : sharp,
        };
      }
    }
  }
}
