import jpeg from "jpeg-js";
import { describeSymbol, encodeLight, makeSymbol, randomSource, renderLight, toFrame } from "./printed-symbol.mjs";

function diskKernel(radius) {
  const taps = [];
  const limit = Math.ceil(radius);
  for (let y = -limit; y <= limit; y++) {
    for (let x = -limit; x <= limit; x++) {
      let weight = 0;
      for (const dy of [-0.375, -0.125, 0.125, 0.375]) {
        for (const dx of [-0.375, -0.125, 0.125, 0.375]) {
          if ((x + dx) ** 2 + (y + dy) ** 2 <= radius ** 2) weight++;
        }
      }
      if (weight) taps.push({ x, y, weight });
    }
  }
  return taps;
}

function motionKernel(length) {
  // Uniform exposure along a straight path, bilinearly sampled at quarter pixels.
  const angle = 23 * Math.PI / 180;
  const weights = new Map();
  const count = Math.ceil(4 * length);
  for (let step = 0; step < count; step++) {
    const distance = length * ((step + 0.5) / count - 0.5);
    const sx = distance * Math.cos(angle);
    const sy = distance * Math.sin(angle);
    for (const y of [Math.floor(sy), Math.floor(sy) + 1]) {
      for (const x of [Math.floor(sx), Math.floor(sx) + 1]) {
        const key = x + "," + y;
        const tap = weights.get(key) ?? { x, y, weight: 0 };
        tap.weight += (1 - Math.abs(sx - x)) * (1 - Math.abs(sy - y));
        weights.set(key, tap);
      }
    }
  }
  return [...weights.values()];
}

function convolve(light, { width, height }, kernel) {
  const output = new Float32Array(light.length);
  const sum = kernel.reduce((total, tap) => total + tap.weight, 0);
  for (const { x, y, weight } of kernel) {
    const normalized = weight / sum;
    const left = Math.max(0, -x);
    const right = Math.min(width, width - x);
    for (let row = 0; row < height; row++) {
      const source = Math.max(0, Math.min(height - 1, row + y)) * width;
      const dest = row * width;
      for (let i = 0; i < left; i++) output[dest + i] += normalized * light[source];
      for (let i = left; i < right; i++) output[dest + i] += normalized * light[source + i + x];
      for (let i = right; i < width; i++) output[dest + i] += normalized * light[source + width - 1];
    }
  }
  return output;
}

const linear = Float32Array.from({ length: 256 }, (_, i) => {
  const v = i / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
});

export function defocusRGBA(frame, radius) {
  const data = frame.data.slice();
  const light = new Float32Array(frame.width * frame.height);
  const kernel = diskKernel(radius);
  for (let channel = 0; channel < 3; channel++) {
    for (let i = 0; i < light.length; i++) light[i] = linear[frame.data[4 * i + channel]];
    const blurred = convolve(light, frame, kernel);
    for (let i = 0; i < light.length; i++) data[4 * i + channel] = encodeLight(blurred[i]);
  }
  return { width: frame.width, height: frame.height, data };
}

function sensorNoise(light, peakElectrons, seed) {
  const output = new Float32Array(light.length);
  const random = randomSource(seed);
  // Gaussian approximation to photon shot noise plus 2 electrons RMS of read noise.
  for (let i = 0; i < light.length; i += 2) {
    const amplitude = Math.sqrt(-2 * Math.log(random()));
    const angle = 2 * Math.PI * random();
    output[i] = light[i] + amplitude * Math.cos(angle) * Math.sqrt(light[i] * peakElectrons + 4) / peakElectrons;
    if (i + 1 < light.length) {
      output[i + 1] = light[i + 1] + amplitude * Math.sin(angle) * Math.sqrt(light[i + 1] * peakElectrons + 4) / peakElectrons;
    }
  }
  return output;
}

export function cameraFrame(light, geometry, settings, seed) {
  if (settings.focusRadius) light = convolve(light, geometry, diskKernel(settings.focusRadius));
  if (settings.motionLength) light = convolve(light, geometry, motionKernel(settings.motionLength));
  if (settings.peakElectrons) light = sensorNoise(light, settings.peakElectrons, seed);
  const frame = toFrame(light, geometry);
  if (!settings.jpegQuality) return frame;
  const compressed = jpeg.encode(frame, settings.jpegQuality).data;
  const { data } = jpeg.decode(compressed, { useTArray: true });
  return { ...frame, data: new Uint8ClampedArray(data.buffer, data.byteOffset, data.byteLength) };
}

function* settings() {
  yield { group: "sharp", level: "control" };
  for (const focusRadius of [1, 2, 3, 4, 7]) yield { group: "defocus", level: String(focusRadius), focusRadius };
  for (const motionLength of [5, 11]) yield { group: "motion", level: String(motionLength), motionLength };
  for (const peakElectrons of [80, 20]) yield { group: "low light", level: String(peakElectrons), peakElectrons };
  for (const jpegQuality of [55, 18]) yield { group: "JPEG", level: String(jpegQuality), jpegQuality };
  yield { group: "handheld", level: "combined", focusRadius: 2, motionLength: 5, peakElectrons: 35, jpegQuality: 35 };
}

export function* cameraCases() {
  const targets = [];
  for (const version of [3, 20, 40]) {
    for (const seed of [73, 109]) {
      const geometry = { width: 1280, height: 720, span: 486, roll: seed === 73 ? -4 : 5,
        offsetX: seed === 73 ? -37.4 : 38.1, offsetY: 9.2 };
      const symbol = makeSymbol(version, seed);
      targets.push({ symbol, geometry, light: renderLight(symbol.modules, geometry) });
    }
  }
  for (const scenario of settings()) {
    for (const { symbol, geometry, light } of targets) {
      const { version, seed, text } = symbol;
      yield {
        id: ["camera", scenario.group.replaceAll(" ", "-"), scenario.level, "v" + version, seed].join("_"),
        suite: "camera", ...scenario, expected: text, ...describeSymbol(symbol, geometry.span),
        frame: cameraFrame(light, geometry, scenario, seed),
      };
    }
  }
}
