import QRCode from "qrcode";

const alphabets = {
  numeric: "0123456789",
  alphanumeric: "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:",
  byte: "abcdefghijklmnopqrstuvwxyz0123456789",
};

// Maximum single-segment byte payloads at error correction level M.
const mediumCapacity = { 3: 42, 10: 213, 20: 666, 30: 1370, 40: 2331 };

export function randomSource(seed) {
  return function next() {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    return (seed + 0.5) / 2 ** 32;
  };
}

export function makeSymbol(version, seed, { mode = "byte", ecc = "M", length = mediumCapacity[version] } = {}) {
  const random = randomSource(seed);
  const alphabet = alphabets[mode];
  const text = Array.from({ length }, () => alphabet[Math.floor(random() * alphabet.length)]).join("");
  const { modules } = QRCode.create([{ mode, data: text }], { version, errorCorrectionLevel: ecc });
  return { modules, text, version, seed, mode, ecc };
}

export function renderLight(modules, { width, height, span, roll = 0, offsetX = 0, offsetY = 0 }) {
  // Inverse-map four subpixel samples onto the printed modules in linear light.
  const scale = modules.size / span;
  const cos = scale * Math.cos(roll * Math.PI / 180);
  const sin = scale * Math.sin(roll * Math.PI / 180);
  const light = new Float32Array(width * height).fill(0.84);
  const cx = width / 2 + offsetX;
  const cy = height / 2 + offsetY;
  const extent = Math.ceil(span * (Math.abs(cos) + Math.abs(sin)) / (2 * scale)) + 1;
  const left = Math.max(0, Math.floor(cx - extent));
  const right = Math.min(width, Math.ceil(cx + extent));
  function ink(u, v) {
    if (u < 0 || v < 0 || u >= modules.size || v >= modules.size) return 0;
    return modules.get(Math.floor(v), Math.floor(u));
  }
  for (let y = Math.max(0, Math.floor(cy - extent)); y < Math.min(height, cy + extent); y++) {
    for (let x = left; x < right; x++) {
      const u = (x + 0.25 - cx) * cos + (y + 0.25 - cy) * sin + modules.size / 2;
      const v = (y + 0.25 - cy) * cos - (x + 0.25 - cx) * sin + modules.size / 2;
      const dark = ink(u, v) + ink(u + 0.5 * cos, v - 0.5 * sin) +
        ink(u + 0.5 * sin, v + 0.5 * cos) + ink(u + 0.5 * (cos + sin), v + 0.5 * (cos - sin));
      light[y * width + x] = 0.84 - 0.81 * dark / 4;
    }
  }
  return light;
}

const srgb = Uint8ClampedArray.from({ length: 4097 }, (_, i) => {
  const v = i / 4096;
  return 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
});

export function encodeLight(value) {
  return srgb[Math.round(4096 * Math.max(0, Math.min(1, value)))];
}

export function toFrame(light, { width, height }) {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < light.length; i++) {
    const value = encodeLight(light[i]);
    data[4 * i] = data[4 * i + 1] = data[4 * i + 2] = value;
    data[4 * i + 3] = 255;
  }
  return { width, height, data };
}

export function describeSymbol({ text, version, seed, mode, ecc, modules }, span) {
  return { version, seed, mode, ecc, characters: text.length, modules: modules.size, pixelsPerModule: span / modules.size };
}
