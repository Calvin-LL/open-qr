import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { PNG } from "pngjs";
import { randomSource } from "./printed-symbol.mjs";
import { atlasFile, logoTypes, seeds, styles, tileSize, tiles, version } from "./styled.mjs";

const directory = process.argv[2];
assert.ok(directory, "Pass the extracted @calvin-ll/qr-rs 1.0.67 package directory");
const root = pathToFileURL(resolve(directory) + "/");
const pkg = JSON.parse(await readFile(new URL("package.json", root), "utf8"));
assert.equal(pkg.name, "@calvin-ll/qr-rs");
assert.equal(pkg.version, "1.0.67");
const qr = await import(new URL(pkg.main, root));
qr.initSync({ module: await readFile(new URL("qr_rs_bg.wasm", root)) });

function shape(radius, color = "#171717", diagonal = false) {
  return { color, topLeftRadius: radius, bottomRightRadius: radius,
    topRightRadius: diagonal ? 0 : radius, bottomLeftRadius: diagonal ? 0 : radius, rotate: diagonal };
}

function generateLogo(seed, monochrome) {
  const random = randomSource(Math.imul(seed, 0x9e3779b1));
  const motif = Math.floor(random() * 3);
  const rotation = (random() - 0.5) * 0.8;
  const palette = [
    [[30, 112, 140], [255, 209, 85]],
    [[170, 53, 91], [255, 232, 166]],
    [[52, 68, 165], [92, 230, 187]],
  ];
  const [base, mark] = monochrome ? [[0, 0, 0], [255, 255, 255]] : palette[motif];
  const size = 80;
  const png = new PNG({ width: size, height: size });
  const alpha = new Uint8Array(size * size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = 2 * (x + 0.5) / size - 1;
      const dy = 2 * (y + 0.5) / size - 1;
      const u = dx * Math.cos(rotation) + dy * Math.sin(rotation);
      const v = dy * Math.cos(rotation) - dx * Math.sin(rotation);
      const r = Math.hypot(u, v);
      let inside;
      if (motif === 0) inside = r < 0.42 + 0.15 * Math.cos(6 * Math.atan2(v, u));
      if (motif === 1) inside = Math.abs(r - 0.42) < 0.095 || Math.hypot(u - 0.36, v + 0.3) < 0.16;
      if (motif === 2) inside = v < 0.36 && v > Math.min(1.4 * Math.abs(u + 0.22) - 0.38, 1.6 * Math.abs(u - 0.25) - 0.17);
      const i = y * size + x;
      png.data.set(inside ? mark : base, 4 * i);
      alpha[i] = png.data[4 * i + 3] = r <= 0.98 ? 255 : 0;
    }
  }
  qr.set_image("data:image/png;base64," + PNG.sync.write(png).toString("base64"), alpha, size, size);
}

const presets = {
  square: { radius: 0, eye: 0, neighbors: "individual" },
  dots: { radius: 0.5, eye: 3.5, neighbors: "individual" },
  joined: { radius: 0.48, eye: 2.1, neighbors: "combined-curved" },
  leaf: { radius: 0.85, eye: 3.2, neighbors: "combined-flat", diagonal: true },
};
const atlas = new PNG({ width: styles.length * tileSize, height: logoTypes.length * seeds.length * tileSize });
for (const tile of tiles()) {
  const { radius, eye, neighbors, diagonal } = presets[tile.style];
  qr.remove_image();
  if (tile.logo !== "none") generateLogo(tile.seed, tile.logo === "bw");
  const options = {
    data: { string: tile.expected }, minVersion: version, errorCorrectionLevel: "high",
    autoUpgradeErrorCorrectionLevel: false, maskPattern: tile.mask, mixEncoding: false,
    finderOuterStyling: shape(eye, undefined, diagonal), finderInnerStyling: shape(eye * 0.4, undefined, diagonal),
    alignmentOuterStyling: shape(eye * 0.65, undefined, diagonal), alignmentInnerStyling: shape(radius),
    alignmentCenterOuterStyling: shape(eye * 0.65), alignmentCenterInnerStyling: shape(radius),
    modulesStyling: shape(radius, undefined, diagonal), modulesNeighborStyle: neighbors,
    backgroundStyling: shape(0, "#ffffff"), backgroundPadding: 0, roundBottomRight: false,
    svgWithOverlay: false, svgMinify: false, svgAssumeDefaultColors: false,
    imageConfig: tile.logo === "none" ? undefined : {
      maxImageSize: tile.logoFraction, fixedImageWidth: tile.logoFraction, imageMargin: 0.025,
    },
  };
  const { png, qrCode } = qr.generate_qr_code_with_png(options, tileSize);
  assert.equal(qrCode.version, version);
  assert.equal(qrCode.maskPattern, tile.mask);
  if (tile.logo !== "none") {
    const image = qrCode.rects.image;
    assert.ok(Math.abs(image.width / qrCode.qrSize - tile.logoFraction) < 0.001);
    assert.ok(Math.abs(image.x + image.width / 2 - qrCode.qrSize / 2) < 0.001);
    assert.ok(Math.abs(image.y + image.height / 2 - qrCode.qrSize / 2) < 0.001);
  }
  const symbol = PNG.sync.read(Buffer.from(png));
  PNG.bitblt(symbol, atlas, 0, 0, tileSize, tileSize, tile.tileX, tile.tileY);
}
await writeFile(atlasFile, PNG.sync.write(atlas, { colorType: 2, deflateStrategy: 0 }));
