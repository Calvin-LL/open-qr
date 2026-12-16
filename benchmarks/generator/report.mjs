// Merges the runner outputs in out/ into results.json and RESULTS.md.
//
// Usage: node report.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import os from "node:os";

const LEVELS = ["L", "M", "Q", "H"];
const OPEN_QR = "open-qr";
const OPEN_QR_PRESERVE = "open-qr-preserve";
const TABLE_LEVEL = "M";
const SPEED_PAYLOADS = ["url-path", "vcard", "text-long-1kb"];

function here(path) {
  return new URL(path, import.meta.url);
}

function readJson(path) {
  return JSON.parse(readFileSync(here(path), "utf8"));
}

function readOptionalJson(path) {
  return existsSync(here(path)) ? readJson(path) : undefined;
}

// Output of a command, or undefined when it is missing or fails.
function commandOutput(command, args) {
  try {
    return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return undefined;
  }
}

function openQrCommit() {
  const commit = commandOutput("git", ["rev-parse", "--short", "HEAD"]);
  if (commit === undefined) {
    return undefined;
  }
  const dirty = commandOutput("git", ["status", "--porcelain", "--", "crates"]);
  return dirty ? `${commit} plus uncommitted changes under crates/` : commit;
}

function sideLength(version) {
  return version * 4 + 17;
}

function caseKey(payload, level) {
  return `${payload} ${level}`;
}

// library id -> "payload level" -> result row
function indexResults(rows) {
  const index = new Map();
  for (const row of rows) {
    if (!index.has(row.library)) {
      index.set(row.library, new Map());
    }
    index.get(row.library).set(caseKey(row.payload, row.level), row);
  }
  return index;
}

function levelRank(level) {
  return LEVELS.indexOf(level);
}

function table(header, rows) {
  const lines = [`| ${header.join(" | ")} |`, `| ${header.map(() => "---").join(" | ")} |`];
  for (const row of rows) {
    lines.push(`| ${row.join(" | ")} |`);
  }
  return lines.join("\n");
}

function percent(ratio) {
  const value = (ratio - 1) * 100;
  if (Math.abs(value) < 0.05) {
    return "same";
  }
  return `${value > 0 ? "+" : "-"}${Math.abs(value).toFixed(1)}%`;
}

function microseconds(ns) {
  if (ns === undefined) {
    return "";
  }
  const value = ns / 1000;
  return value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2);
}

function geometricMean(values) {
  if (values.length === 0) {
    return undefined;
  }
  return Math.exp(values.reduce((sum, value) => sum + Math.log(value), 0) / values.length);
}

// How one library compares with a baseline column over every payload and level.
function compare(index, library, baseline, cases) {
  const summary = {
    library: library.id,
    baseline,
    compared: 0,
    same: 0,
    larger: 0,
    smaller: 0,
    notEncoded: 0,
    sameSizeLowerLevel: 0,
    sameSizeHigherLevel: 0,
    area: 0,
    baselineArea: 0,
    smallerCases: [],
  };
  for (const { payload, level } of cases) {
    const key = caseKey(payload.id, level);
    const theirs = index.get(library.id).get(key);
    const ours = index.get(baseline).get(key);
    if (ours?.version === undefined) {
      continue;
    }
    if (theirs?.version === undefined) {
      summary.notEncoded += 1;
      continue;
    }
    summary.compared += 1;
    summary.area += sideLength(theirs.version) ** 2;
    summary.baselineArea += sideLength(ours.version) ** 2;
    if (theirs.version > ours.version) {
      summary.larger += 1;
    } else if (theirs.version < ours.version) {
      summary.smaller += 1;
      summary.smallerCases.push({
        payload: payload.id,
        level,
        version: theirs.version,
        baselineVersion: ours.version,
      });
    } else {
      summary.same += 1;
      if (levelRank(theirs.ecLevel) < levelRank(ours.ecLevel)) {
        summary.sameSizeLowerLevel += 1;
      } else if (levelRank(theirs.ecLevel) > levelRank(ours.ecLevel)) {
        summary.sameSizeHigherLevel += 1;
      }
    }
  }
  summary.relativeArea = summary.compared > 0 ? summary.area / summary.baselineArea : undefined;
  return summary;
}

function summaryTable(summaries, libraries, baselineName) {
  const names = new Map(libraries.map((library) => [library.id, library.name]));
  return table(
    [
      "Library",
      "Cases compared",
      `Same size as ${baselineName}`,
      `Larger than ${baselineName}`,
      `Smaller than ${baselineName}`,
      "Same size, lower level",
      "Same size, higher level",
      "Could not encode",
      `Total area vs ${baselineName}`,
    ],
    summaries.map((summary) => [
      names.get(summary.library),
      summary.compared,
      summary.same,
      summary.larger,
      summary.smaller,
      summary.sameSizeLowerLevel,
      summary.sameSizeHigherLevel,
      summary.notEncoded,
      summary.relativeArea === undefined ? "" : percent(summary.relativeArea),
    ]),
  );
}

// One row per payload at `level`: the side length each library produced, in
// modules, with the smallest of the whole row (over every library) in bold.
function sizeTable(index, payloads, columns, allLibraries, level) {
  const header = ["Payload", "Characters", ...columns.map((library) => library.name)];
  const rows = payloads.map((payload) => {
    const key = caseKey(payload.id, level);
    const versions = allLibraries
      .map((library) => index.get(library.id).get(key)?.version)
      .filter((version) => version !== undefined);
    const smallest = Math.min(...versions);
    const cells = columns.map((library) => {
      const row = index.get(library.id).get(key);
      if (row?.version === undefined) {
        return row?.error?.startsWith("cannot encode") ? "n/a" : "does not fit";
      }
      const side = String(sideLength(row.version));
      const raised = row.ecLevel !== level ? ` (${row.ecLevel})` : "";
      return (row.version === smallest ? `**${side}**` : side) + raised;
    });
    return [`\`${payload.id}\``, [...payload.text].length, ...cells];
  });
  return table(header, rows);
}

function finalLevelTable(index, payloads) {
  const header = ["Payload", ...LEVELS.flatMap((level) => [`Open QR at ${level}`, `as given at ${level}`])];
  const rows = payloads.map((payload) => [
    `\`${payload.id}\``,
    ...LEVELS.flatMap((level) =>
      [OPEN_QR, OPEN_QR_PRESERVE].map((library) => {
        const row = index.get(library).get(caseKey(payload.id, level));
        return row?.version === undefined ? "does not fit" : `v${row.version} ${row.ecLevel}`;
      }),
    ),
  ]);
  return table(header, rows);
}

function speedRows(index, libraries, field) {
  const rows = [];
  for (const library of libraries) {
    const results = [...index.get(library.id).values()];
    const times = results.map((row) => row[field]).filter((time) => time !== undefined);
    if (times.length === 0) {
      continue;
    }
    rows.push([
      library.name,
      library.language,
      ...SPEED_PAYLOADS.map((payload) =>
        microseconds(index.get(library.id).get(caseKey(payload, TABLE_LEVEL))?.[field]),
      ),
      microseconds(geometricMean(times)),
    ]);
  }
  return rows;
}

function speedTable(rows) {
  return table(
    [
      "Library",
      "Language",
      ...SPEED_PAYLOADS.map((payload) => `\`${payload}\` at ${TABLE_LEVEL}`),
      "Geometric mean, all cases",
    ],
    rows,
  );
}

function verificationSection(verification) {
  const decoders = [
    ["openQrScanner", "open_qr::scan::Scanner"],
    ["rxing", "rxing"],
    ["rqrr", "rqrr"],
  ];
  const lines = [
    table(
      ["Decoder", "Symbols read back as the expected text", "Failed"],
      decoders.map(([field, name]) => {
        const passed = verification.filter((row) => row[field].ok).length;
        return [name, `${passed} of ${verification.length}`, verification.length - passed];
      }),
    ),
  ];
  for (const [field, name] of decoders) {
    const failures = verification.filter((row) => !row[field].ok);
    if (failures.length === 0) {
      continue;
    }
    // group by payload and by what came back, so 16 equal failures are one line
    const groups = new Map();
    for (const failure of failures) {
      const key = `${failure.payload}\u0000${failure[field].got}`;
      if (!groups.has(key)) {
        groups.set(key, { payload: failure.payload, got: failure[field].got, cases: [] });
      }
      groups.get(key).cases.push(`${failure.library} at ${failure.level}`);
    }
    lines.push("", `${name} failures:`, "");
    for (const group of groups.values()) {
      lines.push(`- \`${group.payload}\` (${group.cases.join(", ")}): got \`${group.got}\``);
    }
  }
  return lines.join("\n");
}

function uppercaseSection(verification, payloads) {
  const rows = [];
  for (const payload of payloads) {
    const levels = verification
      .filter((row) => row.library === OPEN_QR && row.payload === payload.id && row.urlUppercased)
      .map((row) => row.level);
    if (levels.length > 0) {
      const sample = verification.find(
        (row) => row.library === OPEN_QR && row.payload === payload.id && row.urlUppercased,
      );
      rows.push([`\`${payload.id}\``, levels.join(", "), `\`${sample.expected}\``]);
    }
  }
  if (rows.length === 0) {
    return "Open QR did not change the case of any payload.";
  }
  return table(["Payload", "Levels where Open QR used upper case", "Text in the symbol"], rows);
}

// One line per library that beat the baseline, with every case it won.
function lossesSection(summaries, libraries) {
  const names = new Map(libraries.map((library) => [library.id, library.name]));
  return summaries
    .filter((summary) => summary.smallerCases.length > 0)
    .map((summary) => {
      const cases = summary.smallerCases.map(
        (loss) =>
          `\`${loss.payload}\` at ${loss.level} (version ${loss.version} against ${loss.baselineVersion})`,
      );
      return `- ${names.get(summary.library)}, ${cases.length} of ${summary.compared} cases: ${cases.join(", ")}`;
    });
}

function countLosses(summaries) {
  return summaries.reduce((sum, summary) => sum + summary.smallerCases.length, 0);
}

function main() {
  const corpus = readJson("./corpus.json");
  const payloads = corpus.payloads;
  const cases = payloads.flatMap((payload) => LEVELS.map((level) => ({ payload, level })));
  const keys = cases.map(({ payload, level }) => caseKey(payload.id, level));
  const runs = [];
  for (const name of ["rust", "js", "python"]) {
    const path = `./out/${name}.json`;
    const run = name === "python" ? readOptionalJson(path) : readJson(path);
    if (!run) continue;
    const measurements = indexResults(run.results);
    const complete = run.libraries.every(({ id }) => {
      const entries = measurements.get(id);
      return entries?.size === keys.length && keys.every((key) => entries.has(key));
    });
    if (complete) {
      runs.push(run);
    } else if (name === "python") {
      console.warn("Skipping Python results from a different corpus. Rerun run.py to include Python.");
    } else {
      throw new Error(`Results in ${path} do not cover the current corpus. Rerun npm run bench:${name}.`);
    }
  }
  const rust = runs[0];
  const libraries = runs.flatMap((run) => run.libraries);
  const results = runs.flatMap((run) => run.results);
  const index = indexResults(results);
  // Open QR with options changed is not another generator: it gets rows in the
  // summary and stays out of the headline counts
  const others = libraries.filter((library) => !library.id.startsWith(OPEN_QR));
  const variants = libraries.filter(
    (library) => library.id.startsWith(`${OPEN_QR}-`) && library.id !== OPEN_QR_PRESERVE,
  );
  const variantsVersusOpenQr = variants.map((library) => compare(index, library, OPEN_QR, cases));
  const openQrColumns = libraries.filter((library) => library.id === OPEN_QR || library.id === OPEN_QR_PRESERVE);

  const versusOpenQr = others.map((library) => compare(index, library, OPEN_QR, cases));
  const versusPreserve = others.map((library) => compare(index, library, OPEN_QR_PRESERVE, cases));
  const preserveVersusOpenQr = compare(index, openQrColumns[1], OPEN_QR, cases);

  // per case: is Open QR the smallest, and is it strictly smaller than every other library
  let smallestOrTied = 0;
  let strictlySmallest = 0;
  let preserveSmallestOrTied = 0;
  for (const { payload, level } of cases) {
    const key = caseKey(payload.id, level);
    const otherVersions = others
      .map((library) => index.get(library.id).get(key)?.version)
      .filter((version) => version !== undefined);
    const best = Math.min(...otherVersions);
    const ours = index.get(OPEN_QR).get(key)?.version;
    const preserved = index.get(OPEN_QR_PRESERVE).get(key)?.version;
    if (ours !== undefined && ours <= best) {
      smallestOrTied += 1;
    }
    if (ours !== undefined && ours < best) {
      strictlySmallest += 1;
    }
    if (preserved !== undefined && preserved <= best) {
      preserveSmallestOrTied += 1;
    }
  }

  const machine = {
    cpu: os.cpus()[0]?.model,
    cores: os.cpus().length,
    memoryGb: Math.round(os.totalmem() / 2 ** 30),
    os: `${os.type()} ${os.release()} ${os.arch()}`,
    rustc: commandOutput("rustc", ["--version"]),
    runtimes: runs.map((run) => run.runtime).filter((runtime) => runtime !== undefined),
  };
  const generatedAt = new Date().toISOString();
  const commit = openQrCommit();
  const summary = {
    payloads: payloads.length,
    levels: LEVELS,
    cases: cases.length,
    openQrSmallestOrTied: smallestOrTied,
    openQrStrictlySmallest: strictlySmallest,
    openQrPreserveSmallestOrTied: preserveSmallestOrTied,
    versusOpenQr,
    versusOpenQrPreserve: versusPreserve,
    openQrPreserveVersusOpenQr: preserveVersusOpenQr,
  };

  writeFileSync(
    here("./results.json"),
    `${JSON.stringify(
      {
        generatedAt,
        machine,
        openQrCommit: commit,
        timing: runs.map((run) => ({ runner: run.runner, note: run.timing })),
        libraries,
        decoders: rust.decoders,
        summary,
        results,
        verification: rust.verification,
      },
      undefined,
      2,
    )}\n`,
  );

  const openQrLosses = lossesSection(versusOpenQr, libraries);
  const preserveLosses = lossesSection(versusPreserve, libraries);
  const areas = versusOpenQr.map((entry) => entry.relativeArea);
  const otherTimings = libraries.filter(
    (library) => library.timed !== undefined && library.timed !== "text to module matrix",
  );
  const byLanguage = ["Rust", "JavaScript", "Python"]
    .map((language) => ({
      language,
      columns: others.filter((library) => library.language === language),
    }))
    .filter((group) => group.columns.length > 0);
  const largerSomewhere = versusOpenQr.filter((entry) => entry.larger > 0).length;
  const rustOnly = libraries.filter((library) => library.language === "Rust");

  const markdown = [
    "# QR generator benchmark results",
    "",
    "Generated by `report.mjs`. Do not edit by hand: rerun the benchmark instead (see [README.md](README.md)).",
    "",
    "## Headline",
    "",
    `${payloads.length} payloads at ${LEVELS.length} error correction levels make ${cases.length} cases, each encoded by Open QR and by ${others.length} configurations of other generators. A symbol is smaller when it has a lower version, which means fewer modules along each side.`,
    "",
    `- Open QR with its defaults made the smallest symbol, alone or tied, in **${smallestOrTied} of ${cases.length}** cases, and was smaller than every other generator in ${strictlySmallest} of them.`,
    `- Open QR with the text encoded exactly as given (\`autoCapitalizeDomain\` off) was the smallest or tied in ${preserveSmallestOrTied} of ${cases.length} cases.`,
    `- ${largerSomewhere} of the ${others.length} other configurations made a larger symbol than Open QR in at least one case.`,
    openQrLosses.length === 0
      ? "- No other generator made a smaller symbol than Open QR in any case."
      : `- Open QR was **not** the smallest everywhere: ${openQrLosses.length} other configurations made a smaller symbol than Open QR, in ${countLosses(versusOpenQr)} library and case pairs. They are listed under [Where Open QR is not the smallest](#where-open-qr-is-not-the-smallest).`,
    `- Summed over all cases, the other configurations' total module area is between ${percent(Math.min(...areas))} and ${percent(Math.max(...areas))} compared with Open QR's.`,
    "",
    `## Symbol size at level ${TABLE_LEVEL}`,
    "",
    `Side length in modules (version 1 is 21, version 2 is 25, and so on) when level ${TABLE_LEVEL} is the minimum asked for. Bold marks the smallest size any generator reached for that payload, counting every table below. A level in brackets is the one the symbol really has, when the generator raised it above ${TABLE_LEVEL} because the version had room. \`n/a\` means the library cannot encode the text at all.`,
    "",
    ...byLanguage.flatMap((group) => [
      `### ${group.language} generators`,
      "",
      sizeTable(index, payloads, [...openQrColumns, ...group.columns], libraries, TABLE_LEVEL),
      "",
    ]),
    "## Summary over all four levels",
    "",
    `Each row compares one generator with Open QR over the ${cases.length} cases. Total area is the sum of side length squared over the cases both encoded, so +10% means that generator's symbols cover 10% more modules than Open QR's. "Same size, lower level" counts cases where the two symbols have the same version but Open QR's has the higher error correction level.`,
    "",
    "### Against Open QR (defaults)",
    "",
    summaryTable([preserveVersusOpenQr, ...variantsVersusOpenQr, ...versusOpenQr], libraries, "Open QR"),
    "",
    "### Against Open QR, text as given",
    "",
    "The same comparison with Open QR's URL upper-casing turned off, so only the segmentation differs.",
    "",
    summaryTable(versusPreserve, libraries, "Open QR as given"),
    "",
    "## Where Open QR is not the smallest",
    "",
    "Generators that made a smaller symbol than Open QR with its defaults:",
    "",
    ...(openQrLosses.length === 0 ? ["None, in any case."] : openQrLosses),
    "",
    "Generators that made a smaller symbol than Open QR with the text as given. A generator that changes the case of a URL itself is expected here, because this column turns that off for Open QR:",
    "",
    ...(preserveLosses.length === 0 ? ["None, in any case."] : preserveLosses),
    "",
    "## Version and level Open QR ended with",
    "",
    "Open QR ran with `auto_upgrade_error_correction_level` on, so the level in a cell can be above the one asked for. The size comparison above is always at the same minimum level.",
    "",
    finalLevelTable(index, payloads),
    "",
    "## Where Open QR changed the case of a URL",
    "",
    "With its defaults Open QR writes the host of an http or https URL in upper case when that makes the symbol a version smaller or gains an error correction level at the same version. The path, query and fragment are never changed.",
    "",
    uppercaseSection(rust.verification, payloads),
    "",
    "## Verification",
    "",
    `Every symbol Open QR made in this benchmark (${rust.verification.length}: both columns, every payload and level) was drawn at ${rust.decodeScale} pixels a module and read back. The expected text is the payload, or the payload with the scheme and host in upper case for the rows in the table above.`,
    "",
    verificationSection(rust.verification),
    "",
    "## Speed",
    "",
    "Median time of one call in microseconds, lower is better. Times across languages are not like for like: the Rust numbers are native code, the JavaScript and Python ones include their runtimes. Speed is secondary here and the numbers move by a few percent between runs.",
    "",
    "### Text to module matrix",
    "",
    "Open QR is absent because it has no public call that stops at the module matrix.",
    "",
    speedTable(speedRows(index, libraries, "encodeNs")),
    ...otherTimings.flatMap((library) => ["", `${library.name} is timed differently: ${library.timed}.`]),
    "",
    "### Text to SVG string (Rust)",
    "",
    "Open QR's `QrCode::new` always draws the SVG, so this is the like for like comparison for it. It also runs the URL case search and the optimal segmentation search.",
    "",
    speedTable(speedRows(index, rustOnly, "svgNs")),
    "",
    "## Setup",
    "",
    `- Date: ${generatedAt}`,
    `- Machine: ${machine.cpu}, ${machine.cores} cores, ${machine.memoryGb} GB, ${machine.os}`,
    `- Toolchains: ${[machine.rustc, ...machine.runtimes].filter((entry) => entry !== undefined).join(", ")}`,
    `- Open QR: ${libraries.find((library) => library.id === OPEN_QR).version}${commit === undefined ? "" : `, commit ${commit}`}`,
    "",
    table(
      ["Configuration", "Language", "Version", "How it is called"],
      libraries.map((library) => [library.name, library.language, library.version, library.mode]),
    ),
    "",
    table(
      ["Decoder", "Version", "How it is called"],
      rust.decoders.map((decoder) => [decoder.name, decoder.version, decoder.mode]),
    ),
    "",
  ].join("\n");
  writeFileSync(here("./RESULTS.md"), markdown);
  console.log(
    `${cases.length} cases: Open QR smallest or tied in ${smallestOrTied}, strictly smallest in ${strictlySmallest}, beaten in ${countLosses(versusOpenQr)} library and case pairs`,
  );
}

main();
