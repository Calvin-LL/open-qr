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

  const svg = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="${height}" viewBox="0 0 1100 ${height}" role="img" aria-labelledby="title description">`,
    '  <title id="title">QR scanner accuracy vs. mean scan time</title>',
    '  <desc id="description">Higher and farther left is better. The Pareto frontier connects ' +
      frontier.map(point => escapeText(point.name)).join(", ") + ', from fastest to most accurate.</desc>',
    `  <style>
    text { font: 16px Arial, sans-serif; fill: #435467; text-anchor: middle }
    .axis, .best { font-weight: bold; fill: #1c3345 }
    .label, .best, .value, .language { paint-order: stroke; stroke: white; stroke-width: 5px; stroke-linejoin: round }
    .best, .value { fill: #006d62 }
    .language { font-size: 14px; fill: #506678 }
    .grid { stroke: #dbe3eb }
    .line { stroke: #008674; fill: none; stroke-width: 3 }
    .dot { stroke: white; stroke-width: 2; fill: #607589 }
    .frontier { fill: #008674 }
    .leader { stroke: #99aaba; fill: none; stroke-width: 1.5 }
  </style>`,
    '  <rect width="100%" height="100%" fill="white"/>',
    '  <text class="axis" style="text-anchor:start" x="72" y="48">Accuracy (exact matches)</text>',
    '  <path class="line" d="M696 43h42"/><circle class="dot frontier" cx="717" cy="43" r="7"/>',
    '  <text x="809" y="48">Pareto frontier</text>',
    '  <circle class="dot" cx="924" cy="43" r="6"/><text x="999" y="48">Other decoders</text>',
  ];
  for (let percent = 0; percent <= 100; percent += 20) {
    svg.push(`  <path class="grid" d="M${left} ${y(percent)}H${right}"/>`,
      `  <text x="38" y="${y(percent) + 5}">${percent}%</text>`);
  }
  for (let power = Math.floor(min); power <= max; power++) {
    for (const factor of [1, 2, 5]) {
      const ms = factor * 10 ** power;
      if (x(ms) < left || x(ms) > right) continue;
      svg.push(`  <path class="grid" d="M${x(ms)} ${top}V${bottom}"/>`,
        `  <text x="${x(ms)}" y="${bottom + 30}">${Number(ms.toPrecision(2))}</text>`);
    }
  }
  svg.push(`  <text class="axis" x="${(left + right) / 2}" y="${bottom + 64}">Mean time per image (ms, log scale)</text>`,
    `  <polyline class="line" points="${frontier.map(p => x(p.ms) + "," + y(accuracy(p))).join(" ")}"/>`);

  // Keep nearby names in scan-time order and spread them horizontally.
  const labels = points.toSorted((a, b) => a.ms - b.ms).map(point => {
    const best = frontier.includes(point);
    const cx = x(point.ms), cy = y(accuracy(point));
    const half = Math.max(best ? 66 : 0, 4.4 * point.name.length, 3.8 * (point.language?.length ?? 0));
    const tx = Math.max(left + half, Math.min(cx, right - half));
    // A steep first segment needs its label below. Move names above points
    // near the lower axis when another point would block the leader.
    const blocked = points.some(other => {
      const dy = y(accuracy(other)) - cy;
      return dy > 10 && dy < 70 && Math.abs(x(other.ms) - cx) < half + 15;
    });
    const steepStart = point === frontier[0] && frontier.length > 1 &&
      cy - y(accuracy(frontier[1])) > x(frontier[1].ms) - cx;
    const above = cy > bottom - 50 || (best ? !steepStart : blocked);
    return { point, best, cx, cy, half, tx, above };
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
    const offset = band.some(label => label.best) ? 56 : 34;
    const baseline = above ? Math.min(...positions) - offset : Math.max(...positions) + 36;
    let edge = left;
    for (const label of band) {
      label.ty = baseline;
      label.tx = Math.max(label.tx, edge + label.half);
      edge = label.tx + label.half + 16;
    }
    edge = right;
    for (const label of band.toReversed()) {
      label.tx = Math.round(Math.min(label.tx, edge - label.half));
      edge = label.tx - label.half - 16;
    }
  }
  for (const { point, best, cx, cy, tx, ty, above } of labels) {
    const end = Math.round((cx + 4 * tx) / 5);
    const gap = (best ? 24 : 13) + (point.language ? 9 : 0);
    const nameY = ty + (best ? -6 : 6) - (point.language ? 9 : 0);
    svg.push(`  <path class="leader" d="M${cx} ${cy}L${end} ${ty + (above ? gap : -gap)}"/>`,
      `  <circle class="dot${best ? " frontier" : ""}" cx="${cx}" cy="${cy}" r="${best ? 8 : 6}"/>`,
      `  <text class="${best ? "best" : "label"}" x="${tx}" y="${nameY}">${escapeText(point.name)}</text>`);
    if (point.language) {
      svg.push(`  <text class="language" x="${tx}" y="${nameY + 18}">${escapeText(point.language)}</text>`);
    }
    if (best) svg.push(`  <text class="value" x="${tx}" y="${nameY + (point.language ? 38 : 20)}">${accuracy(point).toFixed(1)}% · ${point.ms.toFixed(2)} ms</text>`);
  }
  return svg.join("\n") + "\n</svg>\n";
}
