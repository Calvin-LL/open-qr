import { describeSymbol, makeSymbol, renderLight, toFrame } from "./printed-symbol.mjs";

function* layouts() {
  for (const version of [10, 20, 30, 40]) {
    for (const span of [354, 637.2]) {
      yield { group: "density", level: String(span), version, width: 1280, height: 720, span };
    }
  }
  for (const [mode, ecc, length] of [
    ["numeric", "L", 7089], ["alphanumeric", "L", 4296], ["byte", "L", 2953],
    ["byte", "M", 2331], ["byte", "Q", 1663], ["byte", "H", 1273],
  ]) {
    yield { group: "capacity", level: mode + "-" + ecc, version: 40, mode, ecc, length,
      width: 1280, height: 720, span: 531 };
  }
  for (const version of [3, 40]) {
    const modules = 17 + 4 * version;
    for (const fill of [0.50, 0.90, 0.98]) {
      // Reserve the standard four-module quiet zone on all four sides.
      const span = 1080 * fill * modules / (modules + 8);
      yield { group: "frame fill", level: String(fill), version, width: 1920, height: 1080, span };
    }
  }
}

export function* largeCases() {
  for (const layout of layouts()) {
    for (const seed of [73, 109]) {
      const symbol = makeSymbol(layout.version, seed, layout);
      const geometry = { ...layout, offsetX: seed === 73 ? -0.3 : 0.4, offsetY: 0.25 };
      yield {
        id: ["large", layout.group.replaceAll(" ", "-"), layout.level, "v" + layout.version, seed].join("_"),
        suite: "large", group: layout.group, level: layout.level, expected: symbol.text,
        ...describeSymbol(symbol, layout.span), frame: toFrame(renderLight(symbol.modules, geometry), geometry),
      };
    }
  }
}
