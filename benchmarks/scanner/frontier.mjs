import { readFileSync } from "node:fs";

// Both axes use the same labeled positive images. Count time spent on misses too.
export function meanScanTimes(rows, names) {
  const labeled = rows.filter(row => row.suite !== "negative" && !row.unlabeled);
  if (!labeled.length) return;
  const times = new Map();
  for (const name of names) {
    const samples = labeled.flatMap(row => row.scans[name].ms);
    times.set(name, samples.reduce((sum, ms) => sum + ms, 0) / samples.length);
  }
  return times;
}

export function paretoFrontier(points) {
  return points.filter(point => !points.some(other =>
    other.ms <= point.ms && other.total >= point.total &&
    (other.ms < point.ms || other.total > point.total)
  )).sort((a, b) => a.ms - b.ms);
}

function escapeText(text) {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

// Devicon v2.17.0 original marks, https://github.com/devicons/devicon (see icons/LICENSE).
const logos = new Map([
  ["open-qr", { file: "../../docs/images/logo.svg", size: 24 }],
  ["JavaScript", { file: "icons/javascript.svg", size: 18 }],
  ["Python", { file: "icons/python.svg", size: 22 }],
  ["Rust", { file: "icons/rust.svg", size: 18 }],
  ["Java", { file: "icons/java.svg", size: 22 }],
]);

// Embed each mark once so the chart works outside this repository too.
function logoSymbol(logo) {
  const { file } = logos.get(logo);
  return readFileSync(new URL(file, import.meta.url), "utf8").trim()
    .replace("<svg ", `<symbol id="logo-${logo}" `).replace("</svg>", "</symbol>");
}

// Approximate Arial widths for spacing. Anchor the text at the icon so the
// gap stays fixed even when the reader's browser substitutes another font.
function labelWidth(name, featured) {
  let width = 0;
  for (const char of name) {
    if ("iljrtf().- ".includes(char)) width += 0.31;
    else if ("MWmw@".includes(char)) width += 0.84;
    else if (/[A-Z]/.test(char)) width += 0.68;
    else width += 0.54;
  }
  return Math.round(width * (featured ? 19 : 16));
}

export function frontierSvg(points, positives) {
  if (!points.length || points.some(point => !Number.isFinite(point.ms) || point.ms <= 0)) {
    throw new Error("The logarithmic time axis requires positive, finite scan times");
  }
  const frontier = paretoFrontier(points);
  const left = 72, right = 1068, bottom = 604;
  const height = bottom + 90;
  const top = points.some(point => point.total / positives > 0.9) ? 144 : 100;
  const logs = points.map(point => Math.log10(point.ms));
  const min = Math.min(...logs) - 0.14;
  const max = Math.max(...logs) + 0.14;
  function x(ms) {
    return Math.round(left + (Math.log10(ms) - min) / (max - min) * (right - left));
  }
  function y(percent) {
    return Math.round(bottom - percent / 100 * (bottom - top));
  }
  function accuracy(point) {
    return 100 * point.total / positives;
  }

  const usedLogos = new Set(points.map(point => point.logo).filter(logo => logos.has(logo)));
  const svg = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="${height}" viewBox="0 0 1100 ${height}" role="img" aria-labelledby="title description">`,
    '  <title id="title">QR scanner accuracy vs. mean scan time</title>',
    '  <desc id="description">Higher and farther left is better. The Pareto frontier connects ' +
      frontier.map(point => escapeText(point.name)).join(", ") + ', from fastest to most accurate.</desc>',
    "  <defs>", ...Array.from(usedLogos, logoSymbol), "  </defs>",
    `  <style>
    text { font: 16px Arial, sans-serif; fill: #435467; text-anchor: middle }
    .axis { font-weight: bold; fill: #1c3345 }
    .label, .best, .value { paint-order: stroke; stroke: white; stroke-width: 5px; stroke-linejoin: round }
    .value { font-size: 14px; fill: #506678 }
    .open-qr .best { font-weight: bold; font-size: 18px; fill: #00685b }
    .open-qr .value { font-size: 16px; fill: #00685b }
    .axes { fill: none; stroke: #8799aa; stroke-width: 1.5 }
    .line { stroke: #008674; fill: none; stroke-width: 3 }
    .dot { stroke: white; stroke-width: 2; fill: #607589 }
    .frontier { fill: white; stroke: #008674; stroke-width: 2.5 }
    .open-qr .dot { fill: #008674; stroke: white; stroke-width: 2.5 }
    .leader { stroke: #99aaba; fill: none; stroke-width: 1.5 }
  </style>`,
    '  <rect width="100%" height="100%" fill="white"/>',
    '  <text class="axis" style="text-anchor:start" x="72" y="48">Accuracy (exact matches)</text>',
    '  <path class="line" d="M696 43h42"/><circle class="dot frontier" cx="717" cy="43" r="7"/>',
    '  <text x="809" y="48">Pareto frontier</text>',
    '  <circle class="dot" cx="924" cy="43" r="6"/><text x="999" y="48">Other decoders</text>',
  ];
  svg.push(`  <path class="axes" d="M${left} ${top}V${bottom}H${right}"/>`);
  for (let percent = 0; percent <= 100; percent += 20) {
    svg.push(`  <path class="axes" d="M${left} ${y(percent)}h-6"/>`,
      `  <text x="38" y="${y(percent) + 5}">${percent}%</text>`);
  }
  for (let power = Math.floor(min); power <= max; power++) {
    for (const factor of [1, 2, 5]) {
      const ms = factor * 10 ** power;
      if (x(ms) < left || x(ms) > right) continue;
      svg.push(`  <path class="axes" d="M${x(ms)} ${bottom}v6"/>`,
        `  <text x="${x(ms)}" y="${bottom + 30}">${Number(ms.toPrecision(2))}</text>`);
    }
  }
  svg.push(`  <text class="axis" x="${(left + right) / 2}" y="${bottom + 64}">Mean time per image (ms, log scale)</text>`,
    `  <polyline class="line" points="${frontier.map(p => x(p.ms) + "," + y(accuracy(p))).join(" ")}"/>`);

  // Keep nearby names in scan-time order and spread them horizontally.
  const labels = points.toSorted((a, b) => a.ms - b.ms).map(point => {
    const best = frontier.includes(point);
    const cx = x(point.ms), cy = y(accuracy(point));
    const featured = point.logo === "open-qr";
    const size = logos.get(point.logo)?.size ?? 0;
    const nameWidth = labelWidth(point.name, featured);
    const width = nameWidth + (size ? size + 6 : 0);
    const half = best ? Math.max(width / 2, featured ? 65 : 58) : width / 2;
    // A steep first segment needs its label below. Move names above points
    // near the lower axis when another point would block the leader.
    const blocked = points.some(other => {
      const dy = y(accuracy(other)) - cy;
      return dy > 10 && dy < 70 && Math.abs(x(other.ms) - cx) < half + 15;
    });
    const steepStart = point === frontier[0] && frontier.length > 1 &&
      cy - y(accuracy(frontier[1])) > x(frontier[1].ms) - cx;
    const above = cy > bottom - 50 || (best ? !steepStart : blocked);
    return { point, best, cx, cy, half, above, nameWidth, size, featured };
  });
  const bands = [];
  for (const label of labels) {
    const band = bands.find(group => group[0].above === label.above && Math.abs(group[0].cy - label.cy) < 55);
    if (band) band.push(label);
    else bands.push([label]);
  }
  for (const band of bands) {
    const positions = band.map(label => label.cy);
    const above = band[0].above;
    const offset = band.some(label => label.best) ? 56 : 36;
    const baseline = above ? Math.min(...positions) - offset : Math.max(...positions) + 36;
    const spacing = 18;
    let edge = left;
    for (const [i, label] of band.entries()) {
      // Split the overlap between neighboring labels so leaders stay short.
      let center = label.cx;
      let distance = 0;
      for (let j = i + 1; j < band.length; j++) {
        distance += band[j - 1].half + spacing + band[j].half;
        center = Math.min(center, (label.cx + band[j].cx - distance) / 2);
      }
      label.ty = baseline;
      label.tx = Math.max(center, edge + label.half);
      edge = label.tx + label.half + spacing;
    }
    edge = right;
    for (const label of band.toReversed()) {
      label.tx = Math.round(Math.min(label.tx, edge - label.half));
      edge = label.tx - label.half - spacing;
    }
  }
  // Draw leaders behind the markers and stop inside the label's width.
  for (const { cx, cy, tx, ty, half, above, best } of labels) {
    const end = Math.round(Math.max(tx - half + 8, Math.min(cx, tx + half - 8)));
    const gap = best ? 24 : 14;
    svg.push(`  <path class="leader" d="M${cx} ${cy}L${end} ${ty + (above ? gap : -gap)}"/>`);
  }
  for (const { point, best, cx, cy, tx, ty, nameWidth, size, featured } of labels) {
    const { name, logo } = point;
    const nameY = ty + (best ? -5 : 5);
    const value = `${accuracy(point).toFixed(1)}% · ${point.ms.toFixed(2)} ms`;
    const language = logo && !featured ? ` (${logo})` : "";
    const type = best ? "best" : "label";
    const radius = featured ? 9 : 6;
    svg.push(`  <g${featured ? ' class="open-qr"' : ""}>`,
      `    <title>${escapeText(name + language)} · ${value}</title>`,
      `    <circle class="dot${best ? " frontier" : ""}" cx="${cx}" cy="${cy}" r="${radius}"/>`);
    if (size) {
      const start = Math.round(tx - (nameWidth + size + 6) / 2);
      const iconX = featured ? start : start + nameWidth + 6;
      const textX = featured ? start + size + 6 : start + nameWidth;
      const iconY = nameY - Math.round(size / 2) - (featured ? 7 : 6);
      svg.push(`    <use href="#logo-${logo}" x="${iconX}" y="${iconY}" width="${size}" height="${size}"/>`,
        `    <text class="${type}" style="text-anchor:${featured ? "start" : "end"}" x="${textX}" y="${nameY}">${escapeText(name)}</text>`);
    } else {
      svg.push(`    <text class="${type}" x="${tx}" y="${nameY}">${escapeText(name)}</text>`);
    }
    if (best) svg.push(`    <text class="value" x="${tx}" y="${nameY + (featured ? 23 : 20)}">${value}</text>`);
    svg.push("  </g>");
  }
  return svg.join("\n") + "\n</svg>\n";
}
