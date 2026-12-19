# <img src="docs/images/logo.svg" width="40" height="40" align="absmiddle" alt=""> Open QR

Open QR is an open-source QR code generator and scanner for Rust, JavaScript, TypeScript, Python, Kotlin and Swift.

See it in action in [Control Freak’s QR Code Generator](https://calvin.sh/tools/qr/).

<p align="center">
  <img src="docs/images/star.svg" width="23%" alt="Purple QR code with a star">
  <img src="docs/images/center-logo.svg" width="23%" alt="QR code wrapped around a Wi-Fi symbol">
  <img src="docs/images/outer-points.svg" width="23%" alt="Dotted QR code with outward-pointing corners">
  <img src="docs/images/inner-points.svg" width="23%" alt="Dotted QR code with inward-pointing corners">
  <img src="docs/images/joined-leaves.svg" width="23%" alt="QR code with joined modules and leaf-shaped corners">
  <img src="docs/images/joined.svg" width="23%" alt="QR code with joined modules and rounded corners">
  <img src="docs/images/dots.svg" width="23%" alt="QR code with dots and circular corners">
  <img src="docs/images/classic.svg" width="23%" alt="Classic square QR code">
</p>

## Features

- **[Scan QR codes](#scanning-qr-codes)** in photos and camera frames, including small, blurred, curved and partially damaged codes. [Scanner benchmark](#scanner-benchmark)
- **[Generate QR codes](#generating-qr-codes)** as SVG, PNG or a bit matrix. Open QR mixes Numeric, Alphanumeric, Byte and Kanji segments to fit the message in fewer modules. [Generator benchmark](#generator-benchmark)
- **[Style the output](#styling)** with custom colors and per-corner rounding for modules, finder patterns, alignment patterns and the background. Open QR wraps modules around your logo’s outline and automatically sizes the logo to keep the code scannable.
- **Encode structured data** with ECI and FNC1 (GS1 and AIM). Use Structured Append to split a message across up to 16 symbols.

## Installation

| Language                   | Package                                                 | Install                                                                |
| -------------------------- | ------------------------------------------------------- | ---------------------------------------------------------------------- |
| Rust                       | [`open-qr`](crates/open-qr/)                            | `cargo add open-qr`                                                    |
| JavaScript and TypeScript  | [`oqr`](packages/js/)                                   | [Install from GitHub Releases](packages/js/README.md#installation)     |
| Python 3.9+                | [`oqr`](packages/python/README.md)                      | `pip install oqr`                                                      |
| Kotlin (Android 7.0+)      | [`sh.calvin.openqr:open-qr`](packages/kotlin/README.md) | `implementation("sh.calvin.openqr:open-qr:0.0.1")`                     |
| Swift (iOS 13+, macOS 11+) | [`OpenQR`](Package.swift)                               | `.package(url: "https://github.com/Calvin-LL/open-qr", from: "0.0.1")` |

## Scanning QR codes

## Scanner benchmark

We tested 21 scanners on 3,059 labeled images. At High effort, Open QR recovered **2,485 of 3,059 labeled images (81.2%)**.
![Accuracy versus mean scan time. The Pareto frontier connects rxing, ZXing-C++, qr and the Low, Medium and High effort settings of Open QR.](benchmarks/scanner/frontier.svg)
| Decoder | Total (3,059) | Accuracy | Mean ms | Distortions (240) | Large codes (40) | Camera artifacts (78) | Styled (144) | Photos (4) | ZXing set (55) | EU COVID certificates (488) | OpenCV (70) | Barcelona (1,872) | Web QR (68) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Open QR (High)** | **2,485** | 81.2% | 41.12 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,368** | **67** |
| **Open QR (Medium)** | **2,469** | 80.7% | 18.32 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,355** | **64** |
| **Open QR (Low)** | **2,354** | 77.0% | 6.18 | **105** | **37** | **57** | **144** | **2** | **55** | **488** | **62** | **1,354** | **50** |
| Apple Vision (iOS 27.2 Simulator, rev. 2, Swift) | 1,976 | 64.6% | N/A | 88 | 23 | 44 | 137 | 0 | 54 | 488 | 65 | 1,023 | 54 |
| qr 0.7.2 (JavaScript) | 1,900 | 62.1% | 1.14 | 77 | 36 | 56 | 78 | 0 | 39 | 488 | 30 | 1,050 | 46 |
| ZXing-C++ 3.2.2 (Python) | 1,867 | 61.0% | 0.36 | 103 | 40 | 53 | 84 | 2 | 52 | 488 | 63 | 951 | 31 |
| zxing-wasm 3.1.8 (JavaScript) | 1,863 | 60.9% | 0.75 | 101 | 40 | 53 | 84 | 1 | 52 | 488 | 63 | 951 | 30 |
| qr-scanner-wechat 0.1.3 (JavaScript) | 1,828 | 59.8% | 49.17 | 98 | 38 | 52 | 144 | 1 | 41 | 488 | 46 | 873 | 47 |
| qr-scanner 1.4.2 (JavaScript) | 1,781 | 58.2% | 9.92 | 65 | 16 | 33 | 74 | 1 | 40 | 488 | 43 | 999 | 22 |
| @nuintun/qrcode 5.1.0 (JavaScript) | 1,778 | 58.1% | 2.74 | 73 | 33 | 29 | 90 | 0 | 40 | 488 | 48 | 951 | 26 |
| jsqr 1.4.0 (JavaScript) | 1,763 | 57.6% | 16.17 | 63 | 16 | 29 | 69 | 1 | 40 | 488 | 42 | 995 | 20 |
| @zxing/library 0.23.0 (JavaScript) | 1,722 | 56.3% | 2.20 | 61 | 15 | 21 | 66 | 0 | 49 | 456 | 35 | 992 | 27 |
| ML Kit barcode-scanning 17.3.0 (Android 17, Kotlin) | 867 | 28.3% | N/A | 107 | 37 | 53 | 78 | 2 | 37 | 478 | 45 | 0 | 30 |
| ZBar 0.23.95 (Python) | 842 | 27.5% | 1.76 | 63 | 40 | 43 | 93 | 1 | 41 | 488 | 45 | 0 | 28 |
| @undecaf/zbar-wasm 0.11.0 (JavaScript) | 840 | 27.5% | 3.17 | 63 | 40 | 43 | 91 | 1 | 42 | 488 | 45 | 0 | 27 |
| ZXing 3.5.4 (Java) | 761 | 24.9% | 0.39 | 58 | 32 | 33 | 60 | 0 | 49 | 488 | 23 | 0 | 18 |
| rqrr 0.11.0 (Rust) | 750 | 24.5% | 1.89 | 70 | 32 | 28 | 11 | 0 | 30 | 488 | 54 | 27 | 10 |
| rxing 0.9.4 (Rust) | 741 | 24.2% | 0.25 | 58 | 16 | 26 | 60 | 0 | 51 | 488 | 23 | 0 | 19 |
| quircs-wasm 0.1.1 (JavaScript) | 740 | 24.2% | 5.80 | 89 | 35 | 38 | 12 | 0 | 31 | 484 | 39 | 0 | 12 |
| qrcode-reader 1.0.4 (JavaScript) | 510 | 16.7% | 2.19 | 56 | 12 | 23 | 38 | 0 | 28 | 314 | 21 | 0 | 18 |
| OpenCV 5.1.0 (Python) | 483 | 15.8% | 7.19 | 56 | 12 | 26 | 15 | 0 | 21 | 303 | 47 | 0 | 3 |

- **Distortions:** pitch and yaw up to 75 degrees, labels wrapped around a cylinder, ripples, symbols down to 1.15 pixels a module, blur and low contrast.
- **Large codes:** versions 10 to 40 with full payloads, and labels filling the frame.
- **Camera artifacts:** simulated defocus, motion blur, sensor noise and JPEG compression.
- **Styled:** codes drawn by Open QR's generator, with and without center logos and quiet zones.
- **Photos** and the **ZXing set:** real photographs, including the 55 images of ZXing's own test suite.
- **EU COVID certificates** are 488 distinct public test vectors. **OpenCV** includes curved, close-up and multi-code images. On a multi-code frame, every labeled occurrence must match.
- **Barcelona** All encode `color-sensing.com/#000` under different conditions, including 72 reference controls. The full Barcelona suite contains 1,087,310 images.
- **Web QR** covers artwork, dithered portraits and damaged codes from [Crafting QR Codes](https://kylezhe.ng/writes/crafting-qr-codes), [Making your own dithered QR codes](https://www.andrewt.net/dithered-qr-codes/wtf/), [QR Code Not Scanning? We'll Try to Help!](https://www.humanqr.com/news/qr-code-not-scanning-well-try-to-help/) and the [HumanQR editor’s example gallery](https://app.humanqr.com/qr-editor/embed/?ref=humanqr.com).

### Scan effort

You can change the effort on each call without reloading the scanner.

| Effort           | When to use it                                                                                                                                                                                        |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `High` (default) | Maximum recall across all recovery passes, including empty-frame full-frame sweeps and per-channel RGB re-scans.                                                                                      |
| `Medium`         | Near-maximum recall at roughly half the mean latency, skipping empty-frame full-frame sweeps and per-channel RGB re-scans.                                                                            |
| `Low`            | Fast mode for live camera streams and bulk scanning: runs the neural detector with a single fast binarizer and subpixel grayscale resampling, skipping super-resolution and heavy geometric recovery. |

## How the scanner works

A neural detector locates candidate regions, and a super-resolution network can enlarge small codes. If the detector misses a code, the decoder can retry on the full frame. It handles perspective, curved surfaces and mirrored codes. The scanner removes duplicate detections.

The scanner ships with both models (about 1 MB combined). Inference runs in Rust with SIMD on WebAssembly and 64-bit ARM. It needs no separate model download or machine learning runtime.

## Generating QR codes

By default, Open QR may [uppercase a URL host](#why-the-codes-are-smaller) to reduce the symbol size or improve error correction. Try to [make your path uppercase](https://shkspr.mobi/blog/2025/02/why-are-qr-codes-with-capital-letters-smaller-than-qr-codes-with-lower-case-letters/) as well if the server handles uppercase paths correctly. Keep the URL scheme (`https://`) lowercase because [Android matches URI schemes case-sensitively](https://developer.android.com/guide/topics/manifest/data-element#scheme).

### Rust

```rust
use open_qr::generate::QrCode;

let qr = QrCode::new("https://calvin.sh/tools/qr/")?;
```

### JavaScript and TypeScript

```js
import { Generator } from "oqr/generate";

const generator = await Generator.load();
const qr = generator.generate("https://calvin.sh/tools/qr/");
```

The message is a string, a `Uint8Array` or an array of segments. `matrix.data` has one byte per module, row by row, 1 for dark. You can also import both namespaces with `import { scan, generate } from "oqr"`.

The default loader resolves each binary relative to its JavaScript module in Node and in bundlers that handle `new URL(..., import.meta.url)`. To host `oqr/generate.wasm` yourself, pass its URL or bytes to `Generator.load`.

### Python

```python
import oqr

qr = oqr.QrCode("https://calvin.sh/tools/qr/")
```

### Kotlin

```kotlin
import sh.calvin.openqr.QrCode

val qr = QrCode("https://calvin.sh/tools/qr/")
```

### Swift

```swift
import OpenQR

let qr = try QRCode("https://calvin.sh/tools/qr/")
```

### Outputs

| Language   | SVG        | PNG               | Matrix        |
| ---------- | ---------- | ----------------- | ------------- |
| Rust       | `qr.svg()` | `qr.to_png(512)?` | `qr.matrix()` |
| JavaScript | `qr.svg`   | `qr.toPng()`      | `qr.matrix`   |
| Python     | `qr.svg`   | `qr.png()`        | `qr.matrix`   |
| Kotlin     | `qr.svg`   | `qr.png()`        | `qr.matrix`   |
| Swift      | `qr.svg`   | `try qr.png()`    | `qr.matrix`   |

| Language | Output   | Call                |
| -------- | -------- | ------------------- |
| Rust     | RGBA     | `qr.to_rgba(512)?`  |
| Python   | SVG file | `qr.save("qr.svg")` |
| Python   | PNG file | `qr.save("qr.png")` |

### Other inputs

| Language   | Bytes                                                | Segments                                              |
| ---------- | ---------------------------------------------------- | ----------------------------------------------------- |
| Rust       | `QrCode::new(text.as_bytes())?`                      | `QrCode::new(vec![InputSegment::Auto(text.into())])?` |
| JavaScript | `generator.generate(new TextEncoder().encode(text))` | `generator.generate([{ mode: "auto", text }])`        |
| Python     | `oqr.QrCode(text.encode())`                          | `oqr.QrCode([oqr.InputSegment.auto(text)])`           |
| Kotlin     | `QrCode(text.encodeToByteArray())`                   | `QrCode(listOf(InputSegment.Auto(text)))`             |
| Swift      | `try QRCode(Data(text.utf8))`                        | `try QRCode([.auto(text)])`                           |

```rust
use open_qr::generate::QrCode;

let parts = QrCode::builder("https://calvin.sh/tools/qr/").build_sequence(3)?;
```

### Outputs and details

Every generated code comes as an SVG, a PNG or a bit matrix: the plain modules, dark or light, for drawing the code your own way. It also reports its version, error correction level and mask pattern.

In Rust, Python, Kotlin and Swift, a code also has the `segments` its message was encoded as and the size of its SVG. In JavaScript, pass `details: true` in the options, and each code has `details` with its `segments`, `svgSize`, `statistics` and `rects` (where every finder, module and image sits in the SVG).

### Splitting a message over several codes

Structured Append spreads one message over up to 16 codes of the same version. Each scanned code reports its `index`, the `total` and a shared `parity` byte, so a reader can put the parts back in order.

| Language   | Three codes for one message                             |
| ---------- | ------------------------------------------------------- |
| Rust       | `QrCodeSequence::new(text, 3)?.codes()`                 |
| JavaScript | `generator.generateSequence(text, 3)`                   |
| Python     | `oqr.QrCodeSequence(text, 3)`                           |
| Kotlin     | `QrCodeSequence(text, 3)`                               |
| Swift      | `try QRCodeSequence(text, count: 3)`                    |

Text is only cut between characters. In JavaScript, Python, Kotlin and Swift the sequence is itself the collection of its codes, and it also takes bytes or segments in place of text.

To read the message back, add every scanned code to a `ScannedSequence`. The parts can come in any order and from any number of scans, and codes that are not part of the message are refused. Once every part has arrived it has the whole message as text and as bytes.

```js
import { ScannedSequence, Scanner } from "oqr/scan";

const scanner = await Scanner.load();
const sequence = new ScannedSequence();

function onFrame(videoElement) {
  for (const code of scanner.scan(videoElement)) {
    sequence.add(code);
  }
  if (sequence.isComplete) {
    console.log(sequence.text);
  } else {
    console.log("Still to scan:", sequence.missing);
  }
}
```

| Language   | Collect and join                                                                                     |
| ---------- | ---------------------------------------------------------------------------------------------------- |
| Rust       | `sequence.add(&code)`, then `sequence.text()` or `sequence.bytes()`, which are `None` until complete |
| JavaScript | `sequence.add(code)`, then `sequence.text` or `sequence.bytes`                                       |
| Python     | `sequence.add(code)`, then `sequence.text` or `sequence.bytes`                                       |
| Kotlin     | `sequence.add(code)`, then `sequence.text` or `sequence.bytes`                                       |
| Swift      | `sequence.add(code)` on a `var`, then `sequence.text` or `sequence.bytes`                            |

### Putting an image in the middle

A center image hides the modules under its opaque pixels. Open QR draws it only as large as the code can take and still scan, so raise the error correction level to leave it more room. A small code at a low level may have no room, and then the image is left out.

| Language   | Image from SVG markup                                                             | Image from pixels                                                  |
| ---------- | --------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Rust       | `QrCode::builder(text).image(CenterImage::from_svg(svg)?).build()`                | `CenterImage::from_rgba(&rgba, width, height)?`                    |
| JavaScript | `generator.generate(text, { image: { svg } })`                                    | `{ pixels: imageData }`                                            |
| Python     | `oqr.QrCode(text, image=oqr.CenterImage.from_svg(svg))`                           | `oqr.QrCode(text, image=image)` with a Pillow image or NumPy array |
| Kotlin     | `QrCode(text) { image = CenterImage.fromSvg(svg) }`                               | `CenterImage.fromBitmap(bitmap)`                                   |
| Swift      | `try QRCode(text, options: QRCode.Options(image: CenterImage(svg: svg)))`         | `try CenterImage(cgImage)`                                         |

The SVG is rendered once to find its opaque parts. That rendering has no fonts, so convert text to paths, or pass the alpha channel yourself. Every language can also link the image by URL instead of inlining it. A maximum size and a margin, both fractions of the code's width, belong to the image: `maxSize` and `margin`, or `max_size` in Rust and Python.

### Styling

The default style uses rounded finders and modules on a white background with 1.5 modules of padding. The square style uses black square modules and a four-module quiet zone.

| Language   | Square style                                                    |
| ---------- | --------------------------------------------------------------- |
| Rust       | `QrCode::builder(text).style(Style::square()).build()`          |
| JavaScript | `generator.generate(text, { style: { base: "square" } })`       |
| Python     | `oqr.QrCode(text, style="square")`                              |
| Kotlin     | `QrCode(text) { style(StyleBase.SQUARE) }`                      |
| Swift      | `try QRCode(text, options: QRCode.Options(style: .square))`     |

A style names a base and only what it changes: omitted colors and corner radii inherit from the base style. `radius` rounds every corner, and `topLeftRadius` and its siblings set one.

```js
// the default rounded style, with blue modules
generator.generate("hello", { style: { modules: { color: "#1d4ed8" } } });
// a plain square code with rounded finders
generator.generate("hello", { style: { base: "square", finderOuter: { radius: 2.8 } } });
```

The other languages take the same shape.

| Language | Default style with blue modules                              |
| -------- | ------------------------------------------------------------ |
| Python   | `oqr.Style(modules=oqr.ShapeStyle(color="#1d4ed8"))`         |
| Kotlin   | `Style { modules { color = "#1d4ed8" } }`                    |
| Swift    | `QRCode.Style(modules: QRCode.ShapeStyle(color: "#1d4ed8"))` |

In Rust, change a `Style` directly, or use `StyleOverrides` to name only the differences.

```rust
use open_qr::generate::{Color, QrCode, ShapeStyleOverrides, StyleOverrides};

let blue = StyleOverrides {
    modules: Some(ShapeStyleOverrides {
        color: Some(Color::from_hex("#1d4ed8")?),
        ..Default::default()
    }),
    ..Default::default()
};
let qr_code = QrCode::builder("hello").style(blue).build()?;
```

## Why the codes are smaller

A QR code grows in steps called versions, from 21 modules a side (version 1) to 177 (version 40). At a fixed print size, a lower version means larger modules, which a camera reads from further away and through more blur. Open QR gets to a lower version in two ways.

**Mixed encoding.** Numeric mode uses about 3.3 bits per digit, Alphanumeric about 5.5 per character, Kanji 13 per character and Byte 8 per byte. Open QR uses a shortest-path search to choose segment boundaries, including the cost of switching modes.

**Upper case domains, only when it helps.** The host of a web address means the same in either case, and in upper case it fits the 5.5 bit mode. So for an `http` or `https` URL Open QR tries an uppercase host, with the scheme, path, query and fragment untouched, and keeps it only if the code drops a version or gains an error correction level at the same size. Otherwise your text is encoded exactly as given. `https://calvin.sh/tools/qr/` goes from level L to M at 25 modules a side this way. See [how to preserve the original case](#generating-qr-codes).

By default, Open QR starts at error correction level L and raises it as far as the selected version allows. Set `autoUpgradeErrorCorrectionLevel` (`autoUpgradesErrorCorrectionLevel` in Swift, `auto_upgrade_error_correction_level` in Rust and Python) to `false` to keep the requested level.

## Generator benchmark

At the same minimum error correction level, Open QR (revision `89bfd18`) tied for the smallest symbol in **6,214 of 6,252 cases (99.4%)**. The benchmark compares 21 configurations of 18 other generators on 1,563 distinct texts at levels L, M, Q and H. Size is the number of modules along one side.

| Payload source              | Distinct texts | Cases | Open QR smallest or tied |
| --------------------------- | -------------: | ----: | -----------------------: |
| Original examples           |             33 |   132 |                      122 |
| EU certificate test vectors |            488 | 1,952 |                    1,952 |
| OpenCV fixtures             |             42 |   168 |                      140 |
| Barcelona messages          |          1,000 | 4,000 |                    4,000 |

Another generator produced a smaller code in **38 cases**. Each case pairs a text with an error correction level.

- **23 cases with non-ASCII text.** Open QR uses UTF-8 for Byte segments by default. With `autoEci: true`, it matched the smallest code in all 23 cases by choosing a more compact character set. For the Cyrillic sentence below, the width fell from 41 to 33 modules at level M.
- **15 cases with URLs.** `qr-image` with `parse_url` uppercases both the scheme and the host, so the scheme and host of `https://calvin.sh/tools/qr/` fit in Alphanumeric mode. Open QR preserves the scheme as written. Passing an uppercase scheme to Open QR matched the smallest code in all 15 cases.

The 1,000 Barcelona messages differ only in the three digits after `color-sensing.com/#`.

**Symbol width in modules at level M**

| Payload                                                | **Open QR** | qrcode (npm) | qr (npm) | qrcode-generator | fast_qr | qrcode (Rust) | qrcode (Python) | segno | rxing compact |
| ------------------------------------------------------ | ----------: | -----------: | -------: | ---------------: | ------: | ------------: | --------------: | ----: | ------------: |
| `tel:+15555550100`                                     |      **21** |           21 |       25 |               25 |      25 |            21 |              25 |    25 |            21 |
| `SMSTO:+15555550100:Reply STOP to unsubscribe`         |      **29** |           29 |       33 |               33 |      33 |            29 |              29 |    33 |            29 |
| `0109506000134352172712311012345ABC2112345678`         |      **25** |           25 |       29 |               33 |      29 |            25 |              29 |    29 |            25 |
| `otpauth://totp/Example:demo@example.com?s...`         |      **41** |           41 |       45 |               45 |      45 |            45 |              41 |    45 |            41 |
| `東京都千代田区丸の内一丁目九番一号`                   |      **29** |           33 |       33 |               33 |      33 |            33 |              33 |    29 |            29 |
| `本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024` |      **33** |           37 |       37 |               37 |      37 |            37 |              37 |    33 |            33 |
| EU certificate (1,017 characters)                      |     **101** |          101 |      101 |              121 |     101 |           101 |             101 |   101 |           101 |
| OpenCV Cyrillic sentence (55 characters)               |      **41** |           41 |       41 |               41 |      41 |            41 |              41 |    41 |            33 |
| `color-sensing.com/#000` (Barcelona)                   |      **25** |           25 |       25 |               25 |      25 |            25 |              25 |    25 |            25 |

Keeping URL hosts exactly as written increased the symbol width in 13 cases. Keeping the text as written and requiring a single encoding mode increased it in 41. Enabling ECIs let Open QR produce a smaller symbol in 23 cases.

The expanded run measured size and readback. In the earlier 33-payload timing run on an Apple M2 Pro, encoding a 48-character URL to SVG took a median of 39.2 microseconds for Open QR, 104 for fast_qr and 503 for the Rust qrcode crate.

For each case, the benchmark rendered both the default and the text-as-given encodings with square modules and a four-module quiet zone. The Open QR scanner and the independent rxing decoder each recovered the expected text from all **12,504** symbols. The independent rqrr decoder recovered it from 12,432. [Benchmark method and commands](benchmarks/generator/README.md)

## Code examples

### Scanning

Reuse the scanner across frames to avoid reloading the models.

#### Rust

```rust
use open_qr::scan::*;

let scanner = Scanner::load()?;
let codes = scanner.scan(RgbaImage::new(&rgba, width, height)?)?;
```

All four features below are enabled by default. Remove `generate` for a scanner-only build, or keep only `generate` for a generator-only build.

```toml
[dependencies.open-qr]
version = "0.0.1"
default-features = false
features = [
    "generate",    # Generate QR codes as SVG, PNG or a BitMatrix
    "scan",        # Detect and decode QR codes
    "metadata",    # Include segments and module grids in scan results
    "charsets",    # Decode text in Shift JIS, GB18030 and other encodings
]
```

#### JavaScript and TypeScript

The scanner and generator have separate WebAssembly binaries. `Scanner.load()` loads only the scanner.

```js
import { Scanner } from "oqr/scan";

const scanner = await Scanner.load();
const codes = scanner.scan(image);
```

In browsers and Node.js 20 or later, pass raw pixels as a `Uint8Array` or `Uint8ClampedArray`. To host `oqr/scan.wasm` yourself, pass its URL or bytes to `Scanner.load`.

#### Python

```python
import oqr

scanner = oqr.Scanner()
codes = scanner.scan(pil_image)
```

#### Kotlin

```kotlin
import sh.calvin.openqr.Scanner

val scanner = Scanner()
val codes = scanner.scan(bitmap)
```

#### Swift

```swift
import OpenQR

let scanner = try QRScanner()
let codes = try scanner.scan(cgImage)
```

#### Other scan inputs

| Language   | Input               | Call                                                                           |
| ---------- | ------------------- | ------------------------------------------------------------------------------ |
| Rust       | Low effort          | `scanner.scan_with(image, &ScanOptions { effort: Effort::Low })?`              |
| Rust       | Grayscale           | `scanner.scan(GrayImage::new(&gray, width, height)?)?`                         |
| Rust       | Padded rows         | `scanner.scan(GrayImage::with_stride(&y, width, height, stride)?)?`            |
| JavaScript | Canvas              | `scanner.scan(canvas)`                                                         |
| JavaScript | Video               | `scanner.scan(video)`                                                          |
| JavaScript | `VideoFrame`        | `scanner.scan(frame)`                                                          |
| JavaScript | `ImageData`         | `scanner.scan(imageData)`                                                      |
| JavaScript | RGBA                | `scanner.scan({ data: rgba, width, height })`                                  |
| JavaScript | Grayscale           | `scanner.scanGray({ data: gray, width, height })`                              |
| JavaScript | Padded rows         | `scanner.scanGray({ data: y, width, height, rowStride })`                      |
| Python     | NumPy `uint8` array | `scanner.scan(array)`                                                          |
| Python     | RGBA                | `scanner.scan_rgba(rgba, width, height)`                                       |
| Python     | Grayscale           | `scanner.scan_gray(gray, width, height)`                                       |
| Python     | Padded rows         | `scanner.scan_gray(y, width, height, row_stride=stride)`                       |
| Kotlin     | RGBA                | `scanner.scanRgba(rgba, width, height)`                                        |
| Kotlin     | Grayscale           | `scanner.scanGray(gray, width, height)`                                        |
| Kotlin     | Camera Y plane      | `scanner.scanGray(plane.buffer, width, height, plane.rowStride)`               |
| Swift      | `CVPixelBuffer`     | `try scanner.scan(pixelBuffer)`                                                |
| Swift      | RGBA                | `try scanner.scan(rgba: rgba, width: width, height: height)`                   |
| Swift      | Grayscale           | `try scanner.scan(gray: gray, width: width, height: height)`                   |
| Swift      | Padded rows         | `try scanner.scan(gray: y, width: width, height: height, bytesPerRow: stride)` |

Stride includes row padding. Convert OpenCV color arrays from BGR to RGB before scanning.

#### Scan results

| Language   | Text                            | Bytes                            |
| ---------- | ------------------------------- | -------------------------------- |
| Rust       | `codes.iter().map(Code::text)`  | `codes.iter().map(Code::bytes)`  |
| JavaScript | `codes.map(code => code.text)`  | `codes.map(code => code.bytes)`  |
| Python     | `[code.text for code in codes]` | `[code.bytes for code in codes]` |
| Kotlin     | `codes.map { it.text }`         | `codes.map { it.bytes }`         |
| Swift      | `codes.map(\.text)`             | `codes.map(\.bytes)`             |

## Building from source

Use rustup with the toolchain pinned in `rust-toolchain.toml`. Run these commands from the repository root.

```sh
# Rust library and native bindings
cargo test --locked --release -p open-qr -p open-qr-uniffi

# JavaScript and WebAssembly (Node.js 20 or later)
npm ci --prefix packages/js
npm run build --prefix packages/js
npm test --prefix packages/js
```

For [Android](packages/kotlin/README.md#development) and [Python](packages/python/README.md#development), follow the package build instructions. For Swift on macOS with Xcode, build the local XCFramework before running the tests.

```sh
packages/swift/build-xcframework.sh macos
OPEN_QR_LOCAL_XCFRAMEWORK=1 swift test
```

## Repository layout

| Path                                                   | What                                                                    |
| ------------------------------------------------------ | ----------------------------------------------------------------------- |
| `crates/open-qr`                                       | The library: `open_qr::scan` and `open_qr::generate`                    |
| `crates/open-qr/src/scan/wxing`                        | The decoder, a patched copy of [wxing](https://github.com/wilinz/wxing) |
| `bindings/wasm`, `packages/js`                         | The WebAssembly bindings and the npm package                            |
| `bindings/uniffi`                                      | The UniFFI facade behind Kotlin, Swift and Python                       |
| `packages/kotlin`, `packages/swift`, `packages/python` | The packages for each                                                   |
| `benchmarks`                                           | Both benchmarks and their fixtures                                      |

## License

Apache License 2.0. The detector and super-resolution models are from WeChatCV and the decoder derives from wxing and ZXing, all under the same license. See [NOTICE](NOTICE).
