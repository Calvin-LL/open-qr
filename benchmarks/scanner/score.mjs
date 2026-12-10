export function score(texts, { expected, suite }) {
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
