import QRCode from "qrcode";

const width = 480;
const height = 360;
const radians = Math.PI / 180;
const symbols = [
  { version: 1, level: "L", text: "314159265358979" },
  { version: 3, level: "M", text: "https://example.org/qr/73" },
  { version: 5, level: "Q", text: "Inventory bin 17: green, blue, and orange parts." },
  { version: 7, level: "H", text: "2026-12-04T12:34:56Z|serial=48920253|destination=west|count=17" },
];

function* scenarios() {
  yield { group: "clean", level: "baseline" };
  for (const axis of ["pitch", "yaw"]) {
    for (const angle of [30, 50, 60, 70, 75]) {
      yield { group: axis, level: String(angle), [axis]: angle };
    }
  }
  for (const arc of [60, 100, 140, 170]) {
    yield { group: "cylinder", level: String(arc), arc };
  }
  for (const wave of [0.03, 0.07, 0.12]) {
    yield { group: "ripple", level: String(wave), wave };
  }
  for (const modulePixels of [3, 2, 1.5, 1.15]) {
    yield { group: "small", level: String(modulePixels), modulePixels };
  }
  for (const blur of [0.8, 1.6, 2.5]) {
    yield { group: "blur", level: String(blur), blur };
  }
  for (const contrast of [64, 32, 16]) {
    yield { group: "low contrast", level: String(contrast), contrast };
  }
  yield { group: "combined", level: "moderate", pitch: 55, wave: 0.04, blur: 0.8 };
  yield { group: "combined", level: "severe", pitch: 65, wave: 0.07, blur: 1.1 };
}

// Return a normalized Gaussian kernel and convolve in two separable passes.
function gaussianBlur(input, sigma) {
  const radius = Math.ceil(sigma * 3);
  const kernel = Array.from({ length: radius * 2 + 1 }, (_, i) =>
    Math.exp(-0.5 * ((i - radius) / sigma) ** 2));
  const sum = kernel.reduce((a, b) => a + b);
  function pass(source, dx, dy) {
    const output = new Float32Array(source.length);
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        let value = 0;
        for (let k = -radius; k <= radius; k++) {
          const sx = Math.max(0, Math.min(width - 1, x + k * dx));
          const sy = Math.max(0, Math.min(height - 1, y + k * dy));
          value += source[sy * width + sx] * kernel[k + radius];
        }
        output[y * width + x] = value / sum;
      }
    }
    return output;
  }
  return pass(pass(input, 1, 0), 0, 1);
}

function rgba(luma) {
  const data = new Uint8ClampedArray(luma.length * 4);
  for (let i = 0; i < luma.length; i++) {
    data.fill(luma[i], 4 * i, 4 * i + 3);
    data[4 * i + 3] = 255;
  }
  return { width, height, data };
}

function render(matrix, scene, pose) {
  const span = scene.modulePixels ? scene.modulePixels * matrix.size : 174;
  const cx = width / 2 + (pose ? 22.3 : -28.2);
  const cy = height / 2 + (pose ? -9.1 : 8.7);
  const roll = (pose ? 19 : -7) * radians;
  const cosRoll = Math.cos(roll);
  const sinRoll = Math.sin(roll);
  const angle = (scene.pitch ?? scene.yaw ?? 0) * (pose ? -1 : 1) * radians;
  const cosTilt = Math.cos(angle);
  const depth = 0.65 * Math.sin(angle);
  const arc = (scene.arc ?? 0) * radians;
  const cylinderEdge = arc && Math.sin(arc / 2) / arc;

  function inkAt(x, y) {
    let u = (cosRoll * x + sinRoll * y) / span;
    let v = (-sinRoll * x + cosRoll * y) / span;
    // Invert the pinhole projection of a plane tilted about one axis.
    if (angle) {
      const along = scene.yaw ? u : v;
      const denom = cosTilt - depth * along;
      if (denom <= 0) return 0;
      const acrossScale = cosTilt / denom;
      if (scene.yaw) {
        u = along / denom;
        v *= acrossScale;
      } else {
        u *= acrossScale;
        v = along / denom;
      }
    }
    // Invert an orthographic view of a label wrapped around a vertical cylinder.
    if (arc) {
      if (Math.abs(u) >= cylinderEdge) return 0;
      u = Math.asin(u * arc) / arc;
    }
    if (Math.abs(u) >= 0.5) return 0;
    if (scene.wave) v -= scene.wave * Math.sin(2 * Math.PI * u);
    if (Math.abs(v) >= 0.5) return 0;
    return matrix.get(Math.floor((v + 0.5) * matrix.size), Math.floor((u + 0.5) * matrix.size));
  }

  const gray = new Float32Array(width * height);
  let seed = 173 + matrix.size + pose;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const left = x - cx + 0.25;
      const top = y - cy + 0.25;
      const coverage = (inkAt(left, top) + inkAt(left + 0.5, top) +
        inkAt(left, top + 0.5) + inkAt(left + 0.5, top + 0.5)) / 4;
      let value = 245 - coverage * 230;
      if (scene.contrast) {
        seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
        value = 140 + 45 * x / width + 18 * (seed / 2 ** 32 - 0.5) - scene.contrast * coverage;
      }
      gray[y * width + x] = value;
    }
  }
  return rgba(scene.blur ? gaussianBlur(gray, scene.blur) : gray);
}

export function* syntheticCases(selectedIds) {
  const codes = symbols.map(({ text, version, level }) =>
    QRCode.create(text, { version, errorCorrectionLevel: level }).modules);
  for (const scene of scenarios()) {
    for (const [i, symbol] of symbols.entries()) {
      for (const pose of [0, 1]) {
        const id = [scene.group.replaceAll(" ", "-"), scene.level, "v" + symbol.version, pose].join("_");
        if (selectedIds && !selectedIds.has(id)) continue;
        yield { id, group: scene.group, level: scene.level, expected: symbol.text,
          suite: "synthetic", frame: render(codes[i], scene, pose) };
      }
    }
  }
}

export function* negativeCases() {
  for (const pattern of ["blank", "stripes", "checker", "noise"]) {
    const gray = new Uint8Array(width * height);
    let seed = 55;
    for (let i = 0; i < gray.length; i++) {
      const x = i % width;
      const y = Math.floor(i / width);
      seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
      if (pattern === "blank") gray[i] = 244;
      if (pattern === "stripes") gray[i] = (Math.floor(x / 7) % 2) * 255;
      if (pattern === "checker") gray[i] = ((Math.floor(x / 9) + Math.floor(y / 9)) % 2) * 255;
      if (pattern === "noise") gray[i] = seed >>> 24;
    }
    yield { id: pattern, group: "negative", suite: "negative", frame: rgba(gray) };
  }
}
