# QR generator benchmark

Compares the symbols Open QR generates with those of other QR code generators
for the same text and the same minimum error correction level. The question
is which generator makes the smallest symbol. Speed is measured too, as a
secondary result.

The [generator comparison](../../README.md#generator-benchmark) covers 1,563
texts at four error correction levels, or 6,252 cases. That run measured
size and checked that the codes decoded correctly. [results.json](results.json)
contains the earlier timing run on the 33 original texts (132 cases).

## What "smaller" means

A QR code comes in 40 versions. Version 1 is 21 modules along each side and
every version adds 4, up to 177 for version 40. A symbol with a lower version
has fewer modules, so each module is larger and easier to scan when it is
printed or shown at the same physical size. A generator is smaller for a
payload when it reaches a lower version at the same requested level. At the
same version, the symbol with the higher error correction level is the better
one.

Each payload is encoded four times, once with each of L, M, Q and H as the
minimum level. Several generators (Open QR, qrcodegen, lean-qr, segno) raise the
level when the chosen version has room to spare. That never changes the
version, so the size comparison is fair, and the level each symbol really has
is reported next to it.

## Which Open QR settings are compared

The report compares other generators against two baselines.

- **Open QR** uses the defaults. It splits the text into Numeric, Alphanumeric,
  Kanji and Byte segments with a shortest-path search, and it writes the
  host of an `http` or `https` URL in upper case so it fits
  Alphanumeric mode. The host is case insensitive, so the URL leads to
  the same place, but the text in the symbol is not byte for byte what was
  passed in. Open QR only does this when it makes the symbol a version smaller or
  gains an error correction level at the same version, and it never touches
  the path, query or fragment.
- **Open QR, text as given** sets `auto_capitalize_domain: false`, the opt-out. The
  symbol holds exactly the text passed in, and only the segmentation search is
  left.

The summary also measures two settings against the default. **Single mode**
preserves the input text and uses one encoding mode. **ECIs on** allows
the encoder to try other character sets for Byte segments. These two
variants are excluded from the headline comparison with other generators.

## What is measured

- `corpus.json`: the payloads. URLs, a Wi-Fi configuration, contact cards,
  `mailto:`, `tel:`, `SMSTO:` and `geo:` actions, numbers, serials, mixed
  text, Japanese text and one payload of about 1 KB. Every domain, name and
  number in the original examples is made up. The corpus also contains the distinct
  texts from the [public QR datasets](../datasets/README.md). All runners use the
  expanded corpus. Published results record the payload count at the time of the run.
- Every library is called through its automatic entry point,
  with only the level set. The exact call for each is
  in the generated report. Where a library has a documented switch for
  a smarter encoder (ZXing's `QR_COMPACT`, lean-qr's Shift JIS mode,
  qr-image's `parse_url`), that is a second column.
- A library that cannot encode a payload at all gets `n/a` and is left out of
  the totals for that case.

## How Open QR's symbols are checked

The Rust runner draws both baselines as square codes at eight pixels per
module with a four-module quiet zone. It decodes each image with Open QR,
`rxing` and `rqrr`. The text must match the input exactly, except that the
default encoding may uppercase a URL host. The runner derives that allowed
spelling independently of the generator.

In the expanded run, Open QR and `rxing` each recovered the expected text from
all 12,504 symbols. `rqrr` missed 72 symbols across the two original Japanese
examples and seven OpenCV texts.

For the other generators and the two additional Open QR settings, the runner
compares symbol sizes without decoding the output.

## What is timed

The median wall time of one call on one thread, from at least 25 calls after a
warm-up, with as many more calls as fit in 20 ms.

- Other libraries: text to module matrix, with no rendering.
- Open QR: text to SVG string, because `QrCode::new` always draws. For a like for
  like number the Rust crates that can write SVG (`qrcode`, `fast_qr`) are
  also timed from text to SVG string.
- `zxing-wasm` always returns an SVG, the text form and an image along with
  the matrix, through a promise, so its time includes those.

Times across languages are not comparable with each other. Run the benchmark
on an idle machine: the numbers are medians, but a busy machine still shifts
them.

## Rerun it

To reproduce the expanded size and readback comparison, run all three
runners from `benchmarks/generator`. The report command overwrites
the Markdown report and `results.json` in this directory.

```sh
npm ci
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
mkdir -p out
cargo run --locked --release -p open-qr-generator-bench -- corpus.json --no-timing > out/rust.json
node run.mjs --no-timing > out/js.json
.venv/bin/python run.py --no-timing > out/python.json
npm run report
```

### Include timings

To measure speed on the current corpus, run the following commands from the
same directory.

```sh
npm ci                # the JavaScript libraries, pinned in package.json
npm run bench:rust    # writes out/rust.json (builds the workspace in release mode)
npm run bench:js      # writes out/js.json
npm run report        # writes the JSON and Markdown reports
```

`npm run bench` runs those three steps in order.

The Python libraries are optional. The report includes `out/python.json` when
it covers the current corpus at all four levels. Refresh it to include Python
timings, even if the previous run used the same corpus.

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
mkdir -p out && .venv/bin/python run.py > out/python.json
npm run report
```

## Files

- `corpus.json`: the payloads.
- `rust/`: the workspace member `open-qr-generator-bench`. It runs Open QR and the
  Rust crates, and verifies Open QR's symbols. Crate versions are pinned in its
  `Cargo.toml`.
- `run.mjs`: the npm libraries.
- `run.py`, `requirements.txt`: the Python libraries.
- `report.mjs`: merges `out/*.json` into the JSON and Markdown reports.
- `out/`: raw runner output, not committed.

## Adding a library

Add an entry to the `LIBRARIES` list of the runner for its language with a
function that takes the text and a level and returns the version and the level
the symbol ended with. Pin the exact version (`npm install --save-exact`, an
`=` requirement in `rust/Cargo.toml`, or `requirements.txt`). The report picks
the new column up by itself.
