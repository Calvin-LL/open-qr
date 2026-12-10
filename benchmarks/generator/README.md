# QR generator benchmark

Compares the symbols `oqr` generates with those of other QR code generators
for the same text and the same minimum error correction level. The question
is which generator makes the smallest symbol. Speed is measured too, as a
secondary result.

The last published run is in [RESULTS.md](RESULTS.md), with every number in
[results.json](results.json).

## What "smaller" means

A QR code comes in 40 versions. Version 1 is 21 modules along each side and
every version adds 4, up to 177 for version 40. A symbol with a lower version
has fewer modules, so each module is larger and easier to scan when it is
printed or shown at the same physical size. A generator is smaller for a
payload when it reaches a lower version at the same requested level. At the
same version, the symbol with the higher error correction level is the better
one.

Each payload is encoded four times, once with each of L, M, Q and H as the
minimum level. Several generators (oqr, qrcodegen, lean-qr, segno) raise the
level when the chosen version has room to spare. That never changes the
version, so the size comparison is fair, and the level each symbol really has
is reported next to it.

## Why oqr is reported twice

oqr has two ways to save space, and the two columns show how much comes from
each:

- **oqr** uses the defaults. It splits the text into Numeric, Alphanumeric,
  Kanji and Byte segments with a shortest-path search, and it writes the
  host of an `http` or `https` URL in upper case so it fits
  Alphanumeric mode. The host is case insensitive, so the URL leads to
  the same place, but the text in the symbol is not byte for byte what was
  passed in. oqr only does this when it makes the symbol a version smaller or
  gains an error correction level at the same version, and it never touches
  the path, query or fragment.
- **oqr, text as given** sets `auto_capitalize_domain: false`, the opt-out. The
  symbol holds exactly the text passed in, and only the segmentation search is
  left.

Compare other generators with the second column to see segmentation alone.
`qr-image` has a similar URL option (`parse_url`), which is measured as its
own column.

## What is measured

- `corpus.json`: the payloads. URLs, a Wi-Fi configuration, contact cards,
  `mailto:`, `tel:`, `SMSTO:` and `geo:` actions, numbers, serials, mixed
  text, Japanese text and one payload of about 1 KB. Every domain, name and
  number in the original examples is made up. The corpus also contains the distinct
  texts from the [public QR datasets](../datasets/README.md). All runners use the
  expanded corpus. Published results record the payload count at the time of the run.
- Every library is called through its automatic entry point,
  with only the level set. The exact call for each is
  in the last table of RESULTS.md. Where a library has a documented switch for
  a smarter encoder (ZXing's `QR_COMPACT`, lean-qr's Shift JIS mode,
  qr-image's `parse_url`), that is a second column.
- A library that cannot encode a payload at all gets `n/a` and is left out of
  the totals for that case.

## How oqr's symbols are checked

A smaller symbol is worth nothing if it does not read back. Every symbol oqr
makes in the benchmark is drawn at 8 pixels a module with a 4 module quiet
zone and read by three decoders: oqr's own scanner, and `rxing` and `rqrr`,
which share no code with oqr. The text must come back exactly as given. The
only exception is the default column, where the host of a URL may
come back in upper case. The benchmark works out that expected text with its
own few lines of code, not with oqr's.

`rqrr` returns text as a UTF-8 string and gives up on symbols that use Kanji
mode, so it fails on the two Japanese payloads. That is a limit of that
decoder: the other two read those symbols.

The symbols of the other generators are not decoded. For them the benchmark
only records the version they report.

## What is timed

The median wall time of one call on one thread, from at least 25 calls after a
warm-up, with as many more calls as fit in 20 ms.

- Other libraries: text to module matrix, with no rendering.
- oqr: text to SVG string, because `QrCode::new` always draws. For a like for
  like number the Rust crates that can write SVG (`qrcode`, `fast_qr`) are
  also timed from text to SVG string.
- `zxing-wasm` always returns an SVG, the text form and an image along with
  the matrix, through a promise, so its time includes those.

Times across languages are not comparable with each other. Run the benchmark
on an idle machine: the numbers are medians, but a busy machine still shifts
them.

## Rerun it

From this directory:

```sh
npm ci                # the JavaScript libraries, pinned in package.json
npm run bench:rust    # writes out/rust.json (builds the workspace in release mode)
npm run bench:js      # writes out/js.json
npm run report        # writes results.json and RESULTS.md
```

`npm run bench` runs those three steps in order.

The Python libraries are optional. The report includes `out/python.json` when
it covers the current corpus at all four levels. To refresh it:

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
mkdir -p out && .venv/bin/python run.py > out/python.json
npm run report
```

Pass `--no-timing` to any runner (`run.mjs`, `run.py`, or the Rust binary
after `--`) to collect sizes without the speed measurements.

## Files

- `corpus.json`: the payloads.
- `rust/`: the workspace member `oqr-generator-bench`. It runs oqr and the
  Rust crates, and verifies oqr's symbols. Crate versions are pinned in its
  `Cargo.toml`.
- `run.mjs`: the npm libraries.
- `run.py`, `requirements.txt`: the Python libraries.
- `report.mjs`: merges `out/*.json` into `results.json` and `RESULTS.md`.
- `out/`: raw runner output, not committed.

## Adding a library

Add an entry to the `LIBRARIES` list of the runner for its language with a
function that takes the text and a level and returns the version and the level
the symbol ended with. Pin the exact version (`npm install --save-exact`, an
`=` requirement in `rust/Cargo.toml`, or `requirements.txt`). The report picks
the new column up by itself.
