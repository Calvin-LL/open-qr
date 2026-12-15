# <img src="docs/images/logo.svg" width="40" height="40" align="absmiddle" alt=""> oqr

The best QR code library for Rust, JavaScript, Python, Kotlin and Swift.

See in it action in [Control Freak’s QR Code Generator](https://calvin.sh/tools/qr/).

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
- **[Generate QR codes](#generating-qr-codes)** as SVG, PNG or a bit matrix. oqr mixes Numeric, Alphanumeric, Byte and Kanji segments to fit the message in fewer modules. [Generator benchmark](#generator-benchmark)
- **[Style the output](#styling)** with custom colors and per-corner rounding for modules, finder patterns, alignment patterns and the background. oqr wraps modules around your logo’s outline and automatically sizes the logo to keep the code scannable.
- **Encode structured data** with ECI and FNC1 (GS1 and AIM). Use Structured Append to split a message across up to 16 symbols.

## Installation

[Build from source](#building-from-source) to try oqr before the first release. The install commands below require a published package or Swift release tag.

| Language | Package | Install |
| --- | --- | --- |
| Rust | [`oqr`](crates/oqr/) | `cargo add oqr` |
| JavaScript and TypeScript | [`oqr`](packages/js/) | `npm install oqr` |
| Python 3.9+ | [`oqr`](packages/python/README.md) | `pip install oqr` |
| Kotlin (Android 7.0+) | [`sh.calvin.oqr:oqr`](packages/kotlin/README.md) | `implementation("sh.calvin.oqr:oqr:0.1.0")` |
| Swift (iOS 13+, macOS 11+) | [`Oqr`](Package.swift) | `.package(url: "https://github.com/Calvin-LL/oqr", from: "0.1.0")` |

## Scanning QR codes

Create a scanner once and reuse it across frames. Each example scans RGBA pixels. Swap in one of the commented calls for other inputs. If no code is readable, the scanner returns an empty list.

RGBA uses four bytes per pixel and grayscale uses one. For a camera frame’s Y plane, the row stride is the number of bytes between the starts of consecutive rows, including any padding.

The examples use [low scan effort](#scan-effort) for speed. The default is `High`.

### Rust

```rust
use oqr::scan::{Effort, ScanOptions, Scanner};

let scanner = Scanner::load()?;
let options = ScanOptions { effort: Effort::Low };

let codes = scanner.scan_rgba_with(&rgba, width, height, &options)?;
// let codes = scanner.scan_gray_with(&gray, width, height, &options)?;
// let codes = scanner.scan_gray_strided_with(&y_plane, width, height, row_stride, &options)?;

// Default effort
// let codes = scanner.scan_rgba(&rgba, width, height)?;
// let codes = scanner.scan_gray(&gray, width, height)?;
// let codes = scanner.scan_gray_strided(&y_plane, width, height, row_stride)?;

for code in codes {
    println!("{} at {:?}", code.text(), code.corners);
}
```

All four features below are enabled by default. Remove `generate` for a scanner-only build, or keep only `generate` for a generator-only build.

```toml
[dependencies.oqr]
version = "0.1"
default-features = false
features = [
    "generate",    # Generate QR codes as SVG, PNG or a BitMatrix
    "scan",        # Detect and decode QR codes
    "metadata",    # Include segments and module grids in scan results
    "charsets",    # Decode text in Shift JIS, GB18030 and other encodings
]
```

### JavaScript

The scanner and generator have separate WebAssembly binaries. `Scanner.load()` loads only the scanner.

```js
import { Scanner } from "oqr/scan";

const scanner = await Scanner.load();
const options = { effort: "low" };

const codes = scanner.scan({ data: rgba, width, height }, options);
// const codes = scanner.scanGray({ data: gray, width, height }, options);
// const codes = scanner.scanGray({ data: yPlane, width, height, rowStride }, options);

// In a browser, pass a video, image, canvas or ImageData.
// const codes = scanner.scan(videoElement, options);

for (const code of codes) {
  console.log(code.text, code.corners);
}
```

In browsers and Node.js 20 or later, pass raw pixels as a `Uint8Array` or `Uint8ClampedArray`. To host `oqr/scan.wasm` yourself, pass its URL or bytes to `Scanner.load`.

### Python

```python
import oqr

scanner = oqr.Scanner()
effort = oqr.Effort.LOW

codes = scanner.scan_rgba(rgba, width, height, effort=effort)
# codes = scanner.scan_gray(gray, width, height, effort=effort)
# codes = scanner.scan_gray(y_plane, width, height, row_stride=row_stride, effort=effort)

# Pass a Pillow image or a NumPy uint8 array.
# codes = scanner.scan(image, effort=effort)

for code in codes:
    print(code.text, code.corners)
```

### Kotlin

```kotlin
import sh.calvin.oqr.*

val scanner = Scanner()
val options = ScanOptions(effort = Effort.LOW)

// Pass pixels as a ByteArray.
val codes = scanner.scanRgba(rgba, width, height, options)
// val codes = scanner.scanGray(gray, width, height, options = options)
// val codes = scanner.scanGray(yPlane, width, height, rowStride, options)

for (code in codes) {
    println("${code.text} at ${code.corners}")
}
```

### Swift

```swift
import Oqr

let scanner = try QRScanner()
let options = QRScanner.Options(effort: .low)

// Pass raw pixels as Data or scan a CGImage directly.
let codes = try scanner.scan(rgba: rgba, width: width, height: height, options: options)
// let codes = try scanner.scan(gray: gray, width: width, height: height, options: options)
// let codes = try scanner.scan(gray: yPlane, width: width, height: height, bytesPerRow: rowStride, options: options)
// let codes = try scanner.scan(cgImage, options: options)

for code in codes {
    print(code.text, code.corners)
}
```

### Scan effort

You can change the effort on each call without reloading the scanner.

| Effort | When to use it |
| --- | --- |
| `High` (default) | Maximum recall across all recovery passes, including empty-frame full-frame sweeps and per-channel RGB re-scans. |
| `Medium` | Near-maximum recall at roughly half the mean latency, skipping empty-frame full-frame sweeps and per-channel RGB re-scans. |
| `Low` | Fast mode for live camera streams and bulk scanning: runs the neural detector with a single fast binarizer and subpixel grayscale resampling, skipping super-resolution and heavy geometric recovery. |

## How the scanner works

A neural detector locates candidate regions, and a super-resolution network can enlarge small codes. If the detector misses a code, the decoder can retry on the full frame. It handles perspective, curved surfaces and mirrored codes. The scanner removes duplicate detections.

The scanner ships with both models (about 1 MB combined). Inference runs in Rust with SIMD on WebAssembly and 64-bit ARM. It needs no separate model download or machine learning runtime.

## Scanner benchmark

We tested 21 scanner configurations on 3,059 labeled images, four negative controls and 94 web examples with unverified payloads. At High effort, oqr (revision `08957d3`) recovered **2,485 of 3,059 labeled images (81.2%)**, including 67 of 68 labeled web examples.

The Barcelona print set accounts for 1,872 of the 3,059 images, all with the same payload. At High effort, oqr decoded 1,368 of those images (73.1%) and 1,117 of the other 1,187 (94.1%).

![Accuracy versus mean scan time. The Pareto frontier connects rxing, ZXing-C++, qr and the Low, Medium and High effort settings of oqr.](benchmarks/scanner/frontier.svg)

Each point on the **Pareto frontier** recovered more images than every faster configuration. oqr averaged **6.18 ms** at Low effort (77.0% accuracy), **18.32 ms** at Medium (80.7%) and **41.12 ms** at High (81.2%). High recovered 16 images that Medium missed, including 13 Barcelona captures and three web examples.

Both axes use the same 3,059 labeled images, including misses. The logarithmic time axis shows the mean of one timed call per image on an Apple M2 Pro, starting from decoded color pixels. We reran oqr and Apple Vision on the same frames used for the other readers at revision `e4a80be`.

We called Apple Vision from Swift in the iOS 27.2 Simulator and ML Kit from Kotlin in an Android 17 emulator. The tables include their accuracy scores. The chart omits both because their timings are not comparable to the desktop runs. Vision used revision 2 of `VNDetectBarcodesRequest` on the CPU because the default request failed to initialize in the simulator.

| Decoder | Total (3,059) | Accuracy | Mean ms | Distortions (240) | Large codes (40) | Camera artifacts (78) | Styled (144) | Photos (4) | ZXing set (55) | EU certificates (488) | OpenCV (70) | Barcelona print/capture (1,872) | Web QR (68) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **oqr (High)** | **2,485** | 81.2% | 41.12 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,368** | **67** |
| **oqr (Medium)** | **2,469** | 80.7% | 18.32 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,355** | **64** |
| **oqr (Low)** | **2,354** | 77.0% | 6.18 | **105** | **37** | **57** | **144** | **2** | **55** | **488** | **62** | **1,354** | **50** |
| Apple Vision (iOS 27.2 Simulator, rev. 2, Swift) | 1,976 | 64.6% | N/A | 88 | 23 | 44 | 137 | 0 | 54 | 488 | 65 | 1,023 | 54 |
| qr 0.7.2 (JavaScript) | 1,900 | 62.1% | 1.14 | 77 | 36 | 56 | 78 | 0 | 39 | 488 | 30 | 1,050 | 46 |
| ZXing-C++ 3.2.2 (C++ via Python) | 1,867 | 61.0% | 0.36 | 103 | 40 | 53 | 84 | 2 | 52 | 488 | 63 | 951 | 31 |
| zxing-wasm 3.1.8 (C++ via Wasm) | 1,863 | 60.9% | 0.75 | 101 | 40 | 53 | 84 | 1 | 52 | 488 | 63 | 951 | 30 |
| qr-scanner-wechat 0.1.3 (C++ via Wasm) | 1,828 | 59.8% | 49.17 | 98 | 38 | 52 | 144 | 1 | 41 | 488 | 46 | 873 | 47 |
| qr-scanner 1.4.2 (JavaScript) | 1,781 | 58.2% | 9.92 | 65 | 16 | 33 | 74 | 1 | 40 | 488 | 43 | 999 | 22 |
| @nuintun/qrcode 5.1.0 (JavaScript) | 1,778 | 58.1% | 2.74 | 73 | 33 | 29 | 90 | 0 | 40 | 488 | 48 | 951 | 26 |
| jsqr 1.4.0 (JavaScript) | 1,763 | 57.6% | 16.17 | 63 | 16 | 29 | 69 | 1 | 40 | 488 | 42 | 995 | 20 |
| @zxing/library 0.23.0 (JavaScript) | 1,722 | 56.3% | 2.20 | 61 | 15 | 21 | 66 | 0 | 49 | 456 | 35 | 992 | 27 |
| ML Kit barcode-scanning 17.3.0 (Android 17, Kotlin) | 867 | 28.3% | N/A | 107 | 37 | 53 | 78 | 2 | 37 | 478 | 45 | 0 | 30 |
| ZBar 0.23.95 (C via Python) | 842 | 27.5% | 1.76 | 63 | 40 | 43 | 93 | 1 | 41 | 488 | 45 | 0 | 28 |
| @undecaf/zbar-wasm 0.11.0 (C via Wasm) | 840 | 27.5% | 3.17 | 63 | 40 | 43 | 91 | 1 | 42 | 488 | 45 | 0 | 27 |
| ZXing 3.5.4 (Java) | 761 | 24.9% | 0.39 | 58 | 32 | 33 | 60 | 0 | 49 | 488 | 23 | 0 | 18 |
| rqrr 0.11.0 (Rust) | 750 | 24.5% | 1.89 | 70 | 32 | 28 | 11 | 0 | 30 | 488 | 54 | 27 | 10 |
| rxing 0.9.4 (Rust) | 741 | 24.2% | 0.25 | 58 | 16 | 26 | 60 | 0 | 51 | 488 | 23 | 0 | 19 |
| quircs-wasm 0.1.1 (Rust via Wasm) | 740 | 24.2% | 5.80 | 89 | 35 | 38 | 12 | 0 | 31 | 484 | 39 | 0 | 12 |
| qrcode-reader 1.0.4 (JavaScript) | 510 | 16.7% | 2.19 | 56 | 12 | 23 | 38 | 0 | 28 | 314 | 21 | 0 | 18 |
| OpenCV 5.1.0 (C++ via Python) | 483 | 15.8% | 7.19 | 56 | 12 | 26 | 15 | 0 | 21 | 303 | 47 | 0 | 3 |

- **Distortions:** pitch and yaw up to 75 degrees, labels wrapped around a cylinder, ripples, symbols down to 1.15 pixels a module, blur and low contrast.
- **Large codes:** versions 10 to 40 with full payloads, and labels filling the frame.
- **Camera artifacts:** simulated defocus, motion blur, sensor noise and JPEG compression.
- **Styled:** codes drawn by qr.rs 1.0.67, the predecessor of oqr's generator, with and without center logos and quiet zones. This suite favors scanners that tolerate those styles.
- **Photos** and the **ZXing set:** real photographs, including the 55 images of ZXing's own test suite.
- **EU certificates** are 488 distinct public test vectors. **OpenCV** includes curved, close-up and multi-code images. On a multi-code frame, every labeled occurrence must match.
- **Barcelona** covers all 1,872 published print/capture frames, at their original 37 by 37 pixels. All encode `color-sensing.com/#000` under different conditions, including 72 reference controls. The full Barcelona suite contains 1,087,310 images. [Dataset selection and reproduction commands](benchmarks/datasets/README.md)
- **Web QR** covers artwork, dithered portraits and damaged codes. All 162 images run through every scanner. The accuracy column counts the 68 images with verified payloads. [Source pages, labels and reproduction command](benchmarks/datasets/README.md#artistic-and-damaged-qr-codes-from-the-web)

All 21 configurations cleared the four negative controls. Errors count as misses on labeled images. ML Kit rejected eight OpenCV inputs and one web image below its 32-pixel minimum. quircs-wasm returned errors on one simulated camera frame and six web images. The Python OpenCV binding raised a text decoding error on one ZXing image.

### Scanner accuracy by web source

Each column counts images whose complete payload the scanner recovered. The four sources contributed 162 images, including 68 with verified payloads.

| Scanner | Total (68) | Crafting QR Codes (41) | Dithered QR Codes (5) | HumanQR repair article (4) | HumanQR editor (18) |
| --- | ---: | ---: | ---: | ---: | ---: |
| **oqr (High)** | **67** | **41** | **5** | **3** | **18** |
| **oqr (Medium)** | **64** | **39** | **5** | **3** | **17** |
| Apple Vision (iOS 27.2 Simulator, rev. 2, Swift) | 54 | 38 | 2 | 1 | 13 |
| **oqr (Low)** | **50** | **32** | **5** | **0** | **13** |
| qr-scanner-wechat 0.1.3 (C++ via Wasm) | 47 | 30 | 5 | 0 | 12 |
| qr 0.7.2 (JavaScript) | 46 | 38 | 2 | 0 | 6 |
| ZXing-C++ 3.2.2 (C++ via Python) | 31 | 24 | 1 | 0 | 6 |
| zxing-wasm 3.1.8 (C++ via Wasm) | 30 | 24 | 1 | 0 | 5 |
| ML Kit barcode-scanning 17.3.0 (Android 17, Kotlin) | 30 | 27 | 1 | 0 | 2 |
| ZBar 0.23.95 (C via Python) | 28 | 24 | 1 | 0 | 3 |
| @undecaf/zbar-wasm 0.11.0 (C via Wasm) | 27 | 24 | 1 | 0 | 2 |
| @zxing/library 0.23.0 (JavaScript) | 27 | 22 | 2 | 0 | 3 |
| @nuintun/qrcode 5.1.0 (JavaScript) | 26 | 19 | 4 | 0 | 3 |
| qr-scanner 1.4.2 (JavaScript) | 22 | 21 | 0 | 0 | 1 |
| jsqr 1.4.0 (JavaScript) | 20 | 18 | 0 | 0 | 2 |
| rxing 0.9.4 (Rust) | 19 | 18 | 0 | 0 | 1 |
| qrcode-reader 1.0.4 (JavaScript) | 18 | 16 | 1 | 0 | 1 |
| ZXing 3.5.4 (Java) | 18 | 17 | 0 | 0 | 1 |
| quircs-wasm 0.1.1 (Rust via Wasm) | 12 | 9 | 0 | 0 | 3 |
| rqrr 0.11.0 (Rust) | 10 | 9 | 0 | 0 | 1 |
| OpenCV 5.1.0 (C++ via Python) | 3 | 2 | 0 | 0 | 1 |

On the 240 distortion frames, the median scan time for oqr was 3.8 ms at Low effort, 11.7 ms at Medium and 11.4 ms at High. [Scanner benchmark method](benchmarks/scanner/README.md)

## Generating QR codes

By default, oqr may [uppercase a URL host](#why-the-codes-are-smaller) to reduce the symbol size or improve error correction. To preserve the exact input text, set `input.encoding.auto_capitalize_domain = false` in Rust or pass `encoding: { autoCapitalizeDomain: false }` in JavaScript. Pass `auto_capitalize_domain=False` to `QrCode` in Python, `autoCapitalizeDomain = false` in `QrOptions` in Kotlin or `autoCapitalizesDomain: false` in `QRCode.Options` in Swift.

### Rust

```rust
use oqr::generate::{GenerateQrCodeInput, InputData, QrCode};

let input = GenerateQrCodeInput::new(InputData::text("https://example.com/menu"));
let qr_code = QrCode::new(&input, None)?;
std::fs::write("menu.svg", qr_code.svg())?;
std::fs::write("menu.png", qr_code.to_png(Some(512)))?;
let dark = qr_code.modules().get(0, 0);
```

### JavaScript

```js
import { init, generateQrCode, qrCodeToPng } from "oqr/generate";

await init();
const qrCode = generateQrCode({ data: { text: "https://example.com/menu" } });
const { svg, bitMatrix, version } = qrCode;
const png = qrCodeToPng(qrCode, 512); // a Uint8Array
```

`isDark(bitMatrix, x, y)` reads one module. `generateQrCodeWithPng(input, 512)` returns `{ qrCode, png }` in one call. You can also import both namespaces with `import { scan, generate } from "oqr"`.

The default loader resolves each binary relative to its JavaScript module in Node and in bundlers that handle `new URL(..., import.meta.url)`. To host `oqr/generate.wasm` yourself, pass a URL or bytes to `init`.

### Python

```python
from pathlib import Path
import oqr

qr = oqr.QrCode("https://example.com/menu")
Path("menu.svg").write_text(qr.svg, encoding="utf-8")
Path("menu.png").write_bytes(qr.png(512))
dark = qr.matrix.is_dark(0, 0)
```

### Kotlin

```kotlin
import sh.calvin.oqr.*

val qr = QrCode("https://example.com/menu")
val svg = qr.svg
val png = qr.png(512)
val dark = qr.matrix[0, 0]
```

### Swift

```swift
import Oqr

let qr = try QRCode("https://example.com/menu")
let svg = qr.svg
let png = try qr.png(size: 512)
let dark = qr.matrix[0, 0]
```

### Outputs and details

Every generated code comes as an SVG, a PNG or a bit matrix: the plain modules, dark or light, for drawing the code your own way. It also reports its version, error correction level and mask pattern.

How the message was encoded is on request. In Python, Kotlin and Swift, `details` on the code has its segments and the size of the SVG. In JavaScript, pass `{ details: true }` as the last argument of `generateQrCode`, `generateQrCodeSequence` or `generateQrCodeWithPng`, and each code has `details` with its `segments`, `svgSize`, `statistics` and `rects` (where every finder, module and image sits in the SVG).

### Splitting a message over several codes

Structured Append spreads one message over up to 16 codes of the same version. Each scanned code reports its `index`, the `total` and a shared `parity` byte, so a reader can put the parts back in order.

| Language | Three codes for one message |
| --- | --- |
| Rust | `QrCodeSequence::new(&input, 3, None)?.symbols()` |
| JavaScript | `generateQrCodeSequence({ data: { text } }, 3).symbols` |
| Python | `oqr.QrCodeSequence(text, 3)` |
| Kotlin | `QrCodeSequence(text, 3)` |
| Swift | `try QRCodeSequence(text, count: 3)` |

Text is only cut between characters. In Python, Kotlin and Swift the sequence is itself the collection of its codes, and it also takes bytes or the JSON input in place of text.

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

| Language | Collect and join |
| --- | --- |
| Rust | `sequence.add(&code)`, then `sequence.text()` or `sequence.bytes()`, which are `None` until complete |
| JavaScript | `sequence.add(code)`, then `sequence.text` or `sequence.bytes` |
| Python | `sequence.add(code)`, then `sequence.text` or `sequence.bytes` |
| Kotlin | `sequence.add(code)`, then `sequence.text` or `sequence.bytes` |
| Swift | `sequence.add(code)` on a `var`, then `sequence.text` or `sequence.bytes` |

### Putting an image in the middle

A center image hides the modules under its opaque pixels. oqr draws it only as large as the code can take and still scan, so raise the error correction level to leave it more room. Along with the image, pass its alpha channel at the stated width and height, one byte per pixel.

| Language | Image from SVG markup |
| --- | --- |
| Rust | `QrCode::new(&input, Some(&ImageData::new_svg(svg, &alpha, width, height)))` with `input.image` set |
| JavaScript | `setImageSvg(svg, alpha, width, height)`, then generate with `image: { maxImageSize: 1, imageMargin: 0.05 }` |
| Python | `oqr.QrCode(text, image=oqr.CenterImage.from_svg(svg, alpha, width, height))` |
| Kotlin | `QrCode(text, QrOptions(image = CenterImage.fromSvg(svg, alpha, width, height)))` |
| Swift | `try QRCode(text, options: QRCode.Options(image: CenterImage(svg: svg, alpha: alpha, width: width, height: height)))` |

Every language can also link the image by URL instead of inlining SVG, and can ask how large an image fits a given version before generating (`QrCode::probe_max_image_fraction` in Rust, `probeImageSize` in JavaScript and Kotlin, `probe_image_size` in Python, `largestFraction(inCodeFromJSON:version:)` on the image in Swift).

### PNGs for low resolution printers

`square_png` (`squarePng` in JavaScript and Kotlin, `QRCode.squarePNG` in Swift) renders black square modules with a four-module quiet zone, each module an exact number of pixels wide, so no module edge falls between two printer dots. In Rust it is `oqr::generate::presets::square_png`.

### Styling

The default style uses rounded finders and modules on a white background with 1.5 modules of padding. The square style uses black square modules and a four-module quiet zone.

| Language | Square style |
| --- | --- |
| Rust | `input.style = Style::square();` on a mutable input |
| JavaScript | `style: { base: "square" }` |
| Python | `oqr.QrCode(text, style=oqr.Style.SQUARE)` |
| Kotlin | `QrOptions(style = Style.SQUARE)` |
| Swift | `QRCode.Options(style: .square)` |

In JavaScript and JSON, omitted colors and corner radii inherit from the base style.

```js
// the default rounded style, with blue modules
generateQrCode({ data: { text: "hello" }, style: { modules: { color: "#1d4ed8" } } });
// a plain square code with rounded finders
const radius = { topLeftRadius: 2.8, topRightRadius: 2.8, bottomRightRadius: 2.8, bottomLeftRadius: 2.8 };
generateQrCode({ data: { text: "hello" }, style: { base: "square", finderOuter: radius } });
```

In Rust, use `with` to change the module color while keeping the default radii.

```rust
use oqr::generate::{Color, GenerateQrCodeInput, InputData, ShapeStylingOverrides};

let mut input = GenerateQrCodeInput::new(InputData::text("hello"));
input.style.modules = input.style.modules.with(&ShapeStylingOverrides {
    color: Some(Color::from_hex("#1d4ed8")?),
    ..Default::default()
});
```

For custom styles in other bindings, pass the full JSON input to `QrCode.fromJson(json)` in [Kotlin](packages/kotlin/README.md), `oqr.QrCode.from_json(json)` in [Python](packages/python/README.md) or `QRCode(json: json)` in Swift.

## Why the codes are smaller

A QR code grows in steps called versions, from 21 modules a side (version 1) to 177 (version 40). At a fixed print size, a lower version means larger modules, which a camera reads from further away and through more blur. oqr gets to a lower version in two ways.

**Mixed encoding.** Numeric mode uses about 3.3 bits per digit, Alphanumeric about 5.5 per character, Kanji 13 per character and Byte 8 per byte. oqr uses a shortest-path search to choose segment boundaries, including the cost of switching modes.

**Upper case domains, only when it helps.** The host of a web address means the same in either case, and in upper case it fits the 5.5 bit mode. So for an `http` or `https` URL oqr tries `https://EXAMPLE.COM/your/Path`, with the scheme, path, query and fragment untouched, and keeps it only if the code drops a version or gains an error correction level at the same size. Otherwise your text is encoded exactly as given. `https://example.com` goes from 25 modules a side to 21 this way. See [how to preserve the original case](#generating-qr-codes).

By default, oqr starts at error correction level L and raises it as far as the selected version allows. In JavaScript, set `encoding.autoUpgradeErrorCorrectionLevel` to `false` to keep the requested level.

## Generator benchmark

At the same minimum error correction level, oqr (revision `89bfd18`) tied for the smallest symbol in **6,214 of 6,252 cases (99.4%)**. The benchmark compares 21 configurations of 18 other generators on 1,563 distinct texts at levels L, M, Q and H. Size is the number of modules along one side.

| Payload source | Distinct texts | Cases | oqr smallest or tied |
| --- | ---: | ---: | ---: |
| Original examples | 33 | 132 | 122 |
| EU certificate test vectors | 488 | 1,952 | 1,952 |
| OpenCV fixtures | 42 | 168 | 140 |
| Barcelona messages | 1,000 | 4,000 | 4,000 |

Another generator produced a smaller code in **38 cases**. Each case pairs a text with an error correction level.

- **23 cases with non-ASCII text.** oqr uses UTF-8 for Byte segments by default. With `encoding: { autoEci: true }`, it matched the smallest code in all 23 cases by choosing a more compact character set. For the Cyrillic sentence below, the width fell from 41 to 33 modules at level M.
- **15 cases with URLs.** `qr-image` with `parse_url` uppercases both the scheme and the host, so `HTTPS://EXAMPLE.COM` fits in Alphanumeric mode. oqr preserves the scheme as written. Passing an uppercase scheme to oqr matched the smallest code in all 15 cases.

The 1,000 Barcelona messages differ only in the three digits after `color-sensing.com/#`.

**Symbol width in modules at level M**

| Payload | **oqr** | qrcode (npm) | qr (npm) | qrcode-generator | fast_qr | qrcode (Rust) | qrcode (Python) | segno | rxing compact |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `tel:+15555550100` | **21** | 21 | 25 | 25 | 25 | 21 | 25 | 25 | 21 |
| `SMSTO:+15555550100:Reply STOP to unsubscribe` | **29** | 29 | 33 | 33 | 33 | 29 | 29 | 33 | 29 |
| `0109506000134352172712311012345ABC2112345678` | **25** | 25 | 29 | 33 | 29 | 25 | 29 | 29 | 25 |
| `otpauth://totp/Example:demo@example.com?s...` | **41** | 41 | 45 | 45 | 45 | 45 | 41 | 45 | 41 |
| `東京都千代田区丸の内一丁目九番一号` | **29** | 33 | 33 | 33 | 33 | 33 | 33 | 29 | 29 |
| `本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024` | **33** | 37 | 37 | 37 | 37 | 37 | 37 | 33 | 33 |
| EU certificate (1,017 characters) | **101** | 101 | 101 | 121 | 101 | 101 | 101 | 101 | 101 |
| OpenCV Cyrillic sentence (55 characters) | **41** | 41 | 41 | 41 | 41 | 41 | 41 | 41 | 33 |
| `color-sensing.com/#000` (Barcelona) | **25** | 25 | 25 | 25 | 25 | 25 | 25 | 25 | 25 |

Keeping URL hosts exactly as written increased the symbol width in 13 cases. Keeping the text as written and requiring a single encoding mode increased it in 41. Enabling ECIs let oqr produce a smaller symbol in 23 cases.

The expanded run measured size and readback. In the earlier 33-payload timing run on an Apple M2 Pro, encoding a 48-character URL to SVG took a median of 39.2 microseconds for oqr, 104 for fast_qr and 503 for the Rust qrcode crate.

For each case, the benchmark rendered both the default and the text-as-given encodings with square modules and a four-module quiet zone. The oqr scanner and the independent rxing decoder each recovered the expected text from all **12,504** symbols. The independent rqrr decoder recovered it from 12,432. [Benchmark method and commands](benchmarks/generator/README.md)

## Building from source

Use rustup with the toolchain pinned in `rust-toolchain.toml`. Run these commands from the repository root.

```sh
# Rust library and native bindings
cargo test --locked --release -p oqr -p oqr-uniffi

# JavaScript and WebAssembly (Node.js 20 or later)
npm ci --prefix packages/js
npm run build --prefix packages/js
npm test --prefix packages/js
```

For [Android](packages/kotlin/README.md#development) and [Python](packages/python/README.md#development), follow the package build instructions. For Swift on macOS with Xcode, build the local XCFramework before running the tests.

```sh
packages/swift/build-xcframework.sh macos
OQR_LOCAL_XCFRAMEWORK=1 swift test
```

## Repository layout

| Path | What |
| --- | --- |
| `crates/oqr` | The library: `oqr::scan` and `oqr::generate` |
| `crates/oqr/src/scan/wxing` | The decoder, a patched copy of [wxing](https://github.com/wilinz/wxing) |
| `bindings/wasm`, `packages/js` | The WebAssembly bindings and the npm package |
| `bindings/uniffi` | The UniFFI facade behind Kotlin, Swift and Python |
| `packages/kotlin`, `packages/swift`, `packages/python` | The packages for each |
| `benchmarks` | Both benchmarks and their fixtures |

## License

Apache License 2.0. The detector and super-resolution models are from WeChatCV and the decoder derives from wxing and ZXing, all under the same license. See [NOTICE](NOTICE).
