import { createHash } from "node:crypto";

export function score(texts, { expected, expectedSHA384, unlabeled, suite }) {
  if (unlabeled) return "unlabeled";
  if (expectedSHA384 !== undefined) {
    expected = expectedSHA384;
    texts = texts.map(text => createHash("sha384").update(text, "utf8").digest("hex"));
  }
  if (expected === undefined) return texts.length ? "false positive" : "clear";
  if (Array.isArray(expected)) {
    const unmatched = texts.slice();
    let matches = 0;
    for (const label of expected) {
      const index = unmatched.indexOf(label);
      if (index >= 0) {
        unmatched.splice(index, 1);
        matches++;
      }
    }
    if (matches === expected.length) return unmatched.length ? "extra text" : "hit";
    if (matches) return "partial";
  } else if (texts.includes(expected)) {
    return suite !== "upstream" && texts.length > 1 ? "extra text" : "hit";
  }
  return texts.length ? "other text" : "miss";
}

export function accumulateTotals(totals, rows) {
  for (const { suite, scans, unlabeled } of rows) {
    const total = totals[suite] ??= { images: 0, hits: {} };
    total.images++;
    if (unlabeled) total.unlabeled = (total.unlabeled ?? 0) + 1;
    for (const [name, { status }] of Object.entries(scans)) {
      total.hits[name] = (total.hits[name] ?? 0) + Number(status === "hit" || status === "clear");
    }
  }
}
