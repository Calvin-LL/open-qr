# oqr

A QR code scanner and generator written in Rust, with packages for JavaScript, Python, Kotlin and Swift.

- **A scanner that reads hard codes.** Steep angles, curved labels, blur, low contrast, tiny symbols and full version 40 payloads. [Scan a QR code](#scanning-qr-codes) · [Scanner benchmark](#scanner-benchmark)
- **Smaller codes.** The generator picks the encoding that needs the fewest modules for your data, so codes print larger and scan from further away. [Generate a QR code](#generating-qr-codes) · [Generator benchmark](#generator-benchmark)
- **Styled output.** SVG and PNG with rounded modules, custom finder shapes, colors and a center logo that the generator checks stays scannable.
- **The whole standard.** Numeric, Alphanumeric, Byte and Kanji modes, ECI, FNC1 (GS1 and AIM) and Structured Append, in both directions.

| Language | Package | Install |
| --- | --- | --- |
| Rust | [`oqr`](https://crates.io/crates/oqr) | `cargo add oqr` |
| JavaScript and TypeScript | [`oqr`](https://www.npmjs.com/package/oqr) | `npm install oqr` |
| Python | [`oqr`](https://pypi.org/project/oqr/) | `pip install oqr` |
| Kotlin (Android) | `sh.calvin.oqr:oqr` | `implementation("sh.calvin.oqr:oqr:0.1.0")` |
| Swift | `Oqr` | `.package(url: "https://github.com/Calvin-LL/oqr", from: "0.1.0")` |

## Scanning QR codes

### Rust

```rust
use oqr::scan::Scanner;

let scanner = Scanner::load()?;
for code in scanner.scan_rgba(&rgba, width, height)? {
    println!("{} at {:?}", code.text(), code.corners);
}
```

Both the scanner and generator are enabled by default. For a scanner-only build, keep `charsets` for non-UTF-8 text and `metadata` for segments and module grids. For the generator alone, select `generate`.

```toml
oqr = { version = "0.1", default-features = false, features = ["scan", "metadata", "charsets"] }
```

### JavaScript

The scanner and generator have separate WebAssembly binaries. Importing only `oqr/scan` loads just the scanner.

```js
import { Scanner } from "oqr/scan";

const scanner = await Scanner.load();
const codes = scanner.scan(videoElement); // or an image, a canvas, or ImageData
console.log(codes[0]?.text, codes[0]?.corners);
```

Pass a URL or bytes to `Scanner.load` to host `oqr/scan.wasm` yourself.

### Python

```python
import oqr

codes = oqr.Scanner().scan_rgba(pixels, width, height)
print(codes[0].text)
```

### Kotlin

```kotlin
import sh.calvin.oqr.*

// the Y plane of a camera frame
val codes = Scanner().scanGray(yPlane, width.toUInt(), height.toUInt(), rowStride.toUInt())
```

### Swift

```swift
import Oqr

let codes = try QrScanner().scanRgba(pixels: data, width: 400, height: 400)
```

## How the scanner works

The scanner is a Rust implementation of the WeChat QR pipeline. A small neural detector finds every code in the frame, a super-resolution network enlarges the small ones, and a decoder descended from ZXing reads them, with added handling for perspective, curved surfaces, mirrored codes and duplicates. The two networks are about 1 MB together and ship inside the library, so there is nothing to download at run time. The forward pass is written for this library with SIMD on WebAssembly and ARM, and has no machine learning runtime as a dependency.

Each result has the text, the four corners in source pixels, the version, mask and error correction level, and the FNC1 and Structured Append headers. Rust and JavaScript also get the segments and the sampled module grid.

## Scanner benchmark

We tested 20 scanner configurations on 3,059 labeled images, four negative controls and 94 web examples with unverified payloads. The native Rust and WebAssembly builds of oqr (revision `e4a80be`) both recovered **2,485 of 3,059 labeled images (81.2%)**, including 67 of 68 labeled web examples.

![QR scanner accuracy versus mean time per image. The Pareto frontier connects rxing, ZXing-C++, qr and native oqr.](benchmarks/scanner/frontier.svg)

On the **Pareto frontier**, each highlighted scanner recovered more images than every faster scanner. ZXing-C++ through Python averaged **0.36 ms** at **61.0%** accuracy. Native oqr averaged **39.53 ms** and matched 618 more images.

Both axes use the same 3,059 labeled images, including misses. The logarithmic time axis shows the mean of one timed call per image on an Apple M2 Pro, starting from decoded color pixels. Apple Vision takes a CGImage and ML Kit ran on an Android emulator, so their timings appear only in the [full results](benchmarks/scanner/RESULTS.md).

| Decoder | Total (3,059) | Accuracy | Mean ms | Distortions (240) | Large codes (40) | Camera artifacts (78) | Styled (144) | Photos (4) | ZXing set (55) | EU certificates (488) | OpenCV (70) | Barcelona print/capture (1,872) | Web QR (68) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **oqr (Wasm)** | **2,485** | 81.2% | 64.50 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,368** | **67** |
| **oqr (Rust)** | **2,485** | 81.2% | 39.53 | **187** | **40** | **62** | **144** | **4** | **55** | **488** | **70** | **1,368** | **67** |
| Apple Vision (macOS 27.2.1) | 2,025 | 66.2% | N/A | 101 | 38 | 55 | 142 | 1 | 53 | 488 | 69 | 1,022 | 56 |
| qr 0.7.2 | 1,900 | 62.1% | 1.14 | 77 | 36 | 56 | 78 | 0 | 39 | 488 | 30 | 1,050 | 46 |
| ZXing-C++ 3.2.2 (Python) | 1,867 | 61.0% | 0.36 | 103 | 40 | 53 | 84 | 2 | 52 | 488 | 63 | 951 | 31 |
| zxing-wasm 3.1.8 | 1,863 | 60.9% | 0.75 | 101 | 40 | 53 | 84 | 1 | 52 | 488 | 63 | 951 | 30 |
| qr-scanner-wechat 0.1.3 | 1,828 | 59.8% | 49.17 | 98 | 38 | 52 | 144 | 1 | 41 | 488 | 46 | 873 | 47 |
| qr-scanner 1.4.2 | 1,781 | 58.2% | 9.92 | 65 | 16 | 33 | 74 | 1 | 40 | 488 | 43 | 999 | 22 |
| @nuintun/qrcode 5.1.0 | 1,778 | 58.1% | 2.74 | 73 | 33 | 29 | 90 | 0 | 40 | 488 | 48 | 951 | 26 |
| jsqr 1.4.0 | 1,763 | 57.6% | 16.17 | 63 | 16 | 29 | 69 | 1 | 40 | 488 | 42 | 995 | 20 |
| @zxing/library 0.23.0 | 1,722 | 56.3% | 2.20 | 61 | 15 | 21 | 66 | 0 | 49 | 456 | 35 | 992 | 27 |
| ML Kit barcode-scanning 17.3.0 (Android 17) | 867 | 28.3% | N/A | 107 | 37 | 53 | 78 | 2 | 37 | 478 | 45 | 0 | 30 |
| ZBar 0.23.95 (Python) | 842 | 27.5% | 1.76 | 63 | 40 | 43 | 93 | 1 | 41 | 488 | 45 | 0 | 28 |
| @undecaf/zbar-wasm 0.11.0 | 840 | 27.5% | 3.17 | 63 | 40 | 43 | 91 | 1 | 42 | 488 | 45 | 0 | 27 |
| ZXing 3.5.4 (Java) | 761 | 24.9% | 0.39 | 58 | 32 | 33 | 60 | 0 | 49 | 488 | 23 | 0 | 18 |
| rqrr 0.11.0 (Rust) | 750 | 24.5% | 1.89 | 70 | 32 | 28 | 11 | 0 | 30 | 488 | 54 | 27 | 10 |
| rxing 0.9.4 (Rust) | 741 | 24.2% | 0.25 | 58 | 16 | 26 | 60 | 0 | 51 | 488 | 23 | 0 | 19 |
| quircs-wasm 0.1.1 | 740 | 24.2% | 5.80 | 89 | 35 | 38 | 12 | 0 | 31 | 484 | 39 | 0 | 12 |
| qrcode-reader 1.0.4 | 510 | 16.7% | 2.19 | 56 | 12 | 23 | 38 | 0 | 28 | 314 | 21 | 0 | 18 |
| OpenCV 5.1.0 (Python) | 483 | 15.8% | 7.19 | 56 | 12 | 26 | 15 | 0 | 21 | 303 | 47 | 0 | 3 |

- **Distortions:** pitch and yaw up to 75 degrees, labels wrapped around a cylinder, ripples, symbols down to 1.15 pixels a module, blur and low contrast.
- **Large codes:** versions 10 to 40 with full payloads, and labels filling the frame.
- **Camera artifacts:** simulated defocus, motion blur, sensor noise and JPEG compression.
- **Styled:** codes drawn by oqr's own generator with rounded modules and center logos, with and without a quiet zone. This suite favors scanners that tolerate those styles.
- **Photos** and the **ZXing set:** real photographs, including the 55 images of ZXing's own test suite.
- **EU certificates** are 488 distinct public test vectors. **OpenCV** includes curved, close-up and multi-code images. On a multi-code frame, every labeled occurrence must match.
- **Barcelona** covers all 1,872 published print/capture frames, at their original 37 by 37 pixels. All encode `color-sensing.com/#000` under different conditions, including 72 reference controls. The full Barcelona suite contains 1,087,310 images. [Dataset selection and reproduction commands](benchmarks/datasets/README.md)
- **Web QR** covers artwork, dithered portraits and damaged codes. All 162 images run through every scanner. The accuracy column counts the 68 images with verified payloads. [Source pages, labels and reproduction command](benchmarks/datasets/README.md#artistic-and-damaged-qr-codes-from-the-web)

All 20 configurations cleared the four negative controls. Errors count as misses on labeled images. ML Kit rejected eight OpenCV inputs and one web image below its 32-pixel minimum. quircs-wasm returned errors on one simulated camera frame and six web images. The Python OpenCV binding raised a text decoding error on one ZXing image.

### Scanner accuracy by web source

Each column counts images whose complete payload the scanner recovered. The four sources contributed 162 images, including 68 with verified payloads.

| Scanner | Total (68) | Crafting QR Codes (41) | Dithered QR Codes (5) | HumanQR repair article (4) | HumanQR editor (18) |
| --- | ---: | ---: | ---: | ---: | ---: |
| **oqr (Wasm)** | **67** | **41** | **5** | **3** | **18** |
| **oqr (Rust)** | **67** | **41** | **5** | **3** | **18** |
| Apple Vision (macOS 27.2.1) | 56 | 39 | 2 | 1 | 14 |
| qr-scanner-wechat 0.1.3 | 47 | 30 | 5 | 0 | 12 |
| qr 0.7.2 | 46 | 38 | 2 | 0 | 6 |
| ZXing-C++ 3.2.2 (Python) | 31 | 24 | 1 | 0 | 6 |
| zxing-wasm 3.1.8 | 30 | 24 | 1 | 0 | 5 |
| ML Kit barcode-scanning 17.3.0 (Android 17) | 30 | 27 | 1 | 0 | 2 |
| ZBar 0.23.95 (Python) | 28 | 24 | 1 | 0 | 3 |
| @undecaf/zbar-wasm 0.11.0 | 27 | 24 | 1 | 0 | 2 |
| @zxing/library 0.23.0 | 27 | 22 | 2 | 0 | 3 |
| @nuintun/qrcode 5.1.0 | 26 | 19 | 4 | 0 | 3 |
| qr-scanner 1.4.2 | 22 | 21 | 0 | 0 | 1 |
| jsqr 1.4.0 | 20 | 18 | 0 | 0 | 2 |
| rxing 0.9.4 (Rust) | 19 | 18 | 0 | 0 | 1 |
| qrcode-reader 1.0.4 | 18 | 16 | 1 | 0 | 1 |
| ZXing 3.5.4 (Java) | 18 | 17 | 0 | 0 | 1 |
| quircs-wasm 0.1.1 | 12 | 9 | 0 | 0 | 3 |
| rqrr 0.11.0 (Rust) | 10 | 9 | 0 | 0 | 1 |
| OpenCV 5.1.0 (Python) | 3 | 2 | 0 | 0 | 1 |

On the 240 distortion frames, the median scan time was 11.1 ms for native oqr and 19.1 ms for oqr in WebAssembly. [Current results](benchmarks/scanner/RESULTS.md) · [Earlier timing results](https://github.com/Calvin-LL/oqr/blob/abe2fef7f8bfa72bc017ee1da6fae0ceb9a84475/benchmarks/scanner/RESULTS.md) · [Scanner benchmark method](benchmarks/scanner/README.md)

## Generating QR codes

### Rust

```rust
use oqr::generate::{GenerateQrCodeInput, InputData, QrCode};

let input = GenerateQrCodeInput::new(InputData::text("https://example.com/menu"));
let qr_code = QrCode::new(&input, None)?;
std::fs::write("menu.svg", qr_code.svg())?;
std::fs::write("menu.png", qr_code.to_png(Some(512)))?;
```

### JavaScript

```js
import { init, generateQrCode } from "oqr/generate";

await init();
const { svg, version } = generateQrCode({ data: { text: "https://example.com/menu" } });
```

`import { scan, generate } from "oqr"` gives both as namespaces. By default, the binaries load from next to the package's files in Node and in bundlers that understand `new URL(..., import.meta.url)` (Vite, webpack 5, Rollup, esbuild). To host `oqr/generate.wasm` yourself, pass a URL or bytes to `init`.

### Python

```python
import oqr

qr = oqr.QrCode("https://example.com/menu")
open("menu.svg", "w").write(qr.svg())
open("menu.png", "wb").write(qr.png(512))
```

### Kotlin

```kotlin
import sh.calvin.oqr.*

val qr = QrCode("https://example.com/menu")
val png = qr.png(512u)
```

### Swift

```swift
import Oqr

let qr = try QrCode(text: "https://example.com/menu")
let png = try qr.png(size: 512)
```

### Styling

Every binding starts from the defaults of the [calvin.sh QR tool](https://calvin.sh/tools/qr): rounded finders and modules on a rounded white background, error correction level L raised as far as the version has room for, and the host of a web address in upper case when that helps. For a plain code with square modules and a full quiet zone, pass `Style::square()` in Rust or `style: Style.SQUARE` in Kotlin, Swift and Python.

To change part of a style, name a base and only what differs. Every part (finders, alignment patterns, modules, background) has its own color and four corner radii, and anything left out keeps the base's value:

```js
// the default rounded style, with blue modules
generateQrCode({ data: { text: "hello" }, style: { modules: { color: "#1d4ed8" } } });
// a plain square code with rounded finders
const radius = { topLeftRadius: 2.8, topRightRadius: 2.8, bottomRightRadius: 2.8, bottomLeftRadius: 2.8 };
generateQrCode({ data: { text: "hello" }, style: { base: "square", finderOuter: radius } });
```

In Rust the same is `Style { modules: Style::default().modules.with(&overrides), ..Style::square() }`, or the JSON form through serde.

In Kotlin, Swift and Python, `QrCode.fromJson` (`from_json` in Python) takes the full input of the Rust and JavaScript generators as JSON, for every styling option the short form leaves out. More detail is in [packages/kotlin](packages/kotlin/README.md) and [packages/python](packages/python/README.md).

## Why the codes are smaller

A QR code grows in steps called versions, from 21 modules a side (version 1) to 177 (version 40). At a fixed print size, a lower version means larger modules, which a camera reads from further away and through more blur. oqr gets to a lower version in two ways.

**Mixed encoding.** A QR code can switch between modes: digits take 3.3 bits each, upper case letters and a few symbols 5.5, Kanji 13, and any other byte 8. oqr searches every way to split your text into modes and keeps the shortest. Many generators put the whole text in one mode, or split it with a simple rule that misses cases.

**Upper case domains, only when it helps.** The host of a web address means the same in either case, and in upper case it fits the 5.5 bit mode. So for an `http` or `https` URL oqr tries `https://EXAMPLE.COM/your/Path`, with the scheme, path, query and fragment untouched, and keeps it only if the code drops a version or gains an error correction level at the same size. Otherwise your text is encoded exactly as given. `https://example.com` goes from 25 modules a side to 21 this way. Set `autoCapitalizeDomain: false` (`auto_capitalize_domain` in Rust) to never change case.

Either way, when a version has room to spare oqr raises the error correction level for free.

### What oqr does not do by default: ECIs

A Byte segment can hold a smaller charset than UTF-8 if an ECI declares it: Shift JIS takes two bytes a kanji where UTF-8 takes three, and ISO-8859-5 one byte a Cyrillic letter where UTF-8 takes two. oqr stays with plain UTF-8, because readers cannot be trusted with ECIs. One symbol per charset, for 20 charsets, read by eleven decoders (the ten npm alternatives in the scanner benchmark and oqr):

| Byte segment | Decoders that returned the right text |
| --- | ---: |
| UTF-8, no ECI | 9 or 10 of 11 |
| Another charset behind its ECI | 6 of 11 at best (the ISO-8859 family, Shift JIS, Big5), down to 2 of 11 (GB18030) |
| Another charset with no ECI | 0 of 11 for most, 5 of 11 at best |

jsQR, qr-scanner, quirc and qr-scanner-wechat ignore the ECI and decode the bytes as something else, and qrcode-reader fails outright. So no ECI is in the search by default. Where every module counts and the reader is known, `autoEci: true` (`auto_eci` in Rust) adds them to the search: the ISO 8859 family, Windows-1250, 1251, 1252 and 1256, code page 437, Shift JIS, GB2312 and UTF-16. A charset is used only when the code comes out a version smaller or gains an error correction level, and the code then declares it with its ECI.

Kanji mode is part of the base standard and needs no ECI, so it stays on: a kanji or kana takes 13 bits where UTF-8 takes 24. It is not universal either. In the same test a code in Kanji mode alone was read by 7 of the 11 decoders, and one mixing Kanji mode with UTF-8 bytes by 5. When a code has to work in every reader, `kanjiMode: "never"` (`KanjiMode::Never`) writes Japanese text as UTF-8 bytes, which 10 of the 11 read, at the cost of a larger code.

## Generator benchmark

At the same minimum error correction level, oqr tied for the smallest symbol in **6,214 of 6,252 cases (99.4%)**. The benchmark compares 21 configurations of 18 other generators on 1,563 distinct texts at levels L, M, Q and H. Size is the number of modules along one side.

| Payload source | Distinct texts | Cases | oqr smallest or tied |
| --- | ---: | ---: | ---: |
| Original examples | 33 | 132 | 122 |
| EU certificate test vectors | 488 | 1,952 | 1,952 |
| OpenCV fixtures | 42 | 168 | 140 |
| Barcelona messages | 1,000 | 4,000 | 4,000 |

Barcelona's 1,000 messages differ only in the three digits after `color-sensing.com/#`. On the more varied OpenCV texts, a competitor produced a smaller symbol in 28 cases. For example, rxing in compact mode encoded the Cyrillic sentence below in 33 modules per side at level M. oqr used 41 by default and 33 with `autoEci` enabled. [Character encodings and scanner compatibility](#what-oqr-does-not-do-by-default-ecis)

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

**Generator comparisons across all 6,252 cases.** Total area sums the squared symbol widths over the cases both generators encoded. Positive percentages mean the generator used more modules than oqr.

| Generator | Same size as oqr | Larger | Smaller | Could not encode | Total area vs. oqr |
| --- | ---: | ---: | ---: | ---: | ---: |
| **oqr** | 6,252 | 0 | 0 | 0 | **baseline** |
| oqr, text as given | 6,239 | 13 | 0 | 0 | +0.02% |
| oqr, single mode | 6,211 | 41 | 0 | 0 | +0.07% |
| oqr, ECIs on | 6,229 | 0 | 23 | 0 | -0.06% |
| rxing 0.9.4, `QR_COMPACT` | 6,216 | 13 | 23 | 0 | -0.04% |
| zxing-wasm 3.1.8 (zxing-cpp) | 6,238 | 13 | 1 | 0 | +0.02% |
| lean-qr 2.7.4 (npm) | 6,237 | 15 | 0 | 0 | +0.02% |
| lean-qr 2.7.4, Shift JIS on | 6,237 | 15 | 0 | 0 | +0.02% |
| qr-image 3.2.0, `parse_url` | 6,203 | 34 | 15 | 0 | +0.04% |
| qr_code 2.0.0 (Rust) | 6,223 | 29 | 0 | 0 | +0.05% |
| qrcode 1.5.4 (npm) | 6,223 | 29 | 0 | 0 | +0.05% |
| segno 1.6.6 (Python) | 6,213 | 38 | 1 | 0 | +0.06% |
| qrcode 0.15.0 (Rust) | 6,218 | 34 | 0 | 0 | +0.06% |
| qrcode 8.2 (Python) | 6,207 | 45 | 0 | 0 | +0.07% |
| fast_qr 0.14.0 (Rust) | 6,201 | 51 | 0 | 0 | +0.08% |
| qrcodegen 1.8.0 (Rust) | 6,201 | 51 | 0 | 0 | +0.08% |
| rxing 0.9.4, default | 6,201 | 51 | 0 | 0 | +0.08% |
| qr 0.7.2 (npm) | 6,201 | 51 | 0 | 0 | +0.08% |
| uqr 0.1.3 (npm) | 6,201 | 51 | 0 | 0 | +0.08% |
| qr-image 3.2.0 (npm) | 6,201 | 51 | 0 | 0 | +0.08% |
| @zxing/library 0.23.0 (npm) | 6,136 | 116 | 0 | 0 | +0.28% |
| qrcode-generator 2.0.4 (npm) | 4,205 | 2,047 | 0 | 0 | +35.33% |
| @nuintun/qrcode 5.1.0 (npm) | 4,205 | 2,047 | 0 | 0 | +35.33% |
| qr.js 0.0.0 (npm) | 4,181 | 2,031 | 0 | 40 | +35.39% |
| qrcode-svg 1.1.0 (npm) | 3,146 | 3,106 | 0 | 0 | +37.30% |

Keeping URL hosts exactly as written increased the symbol width in 13 cases. Keeping the text as written and requiring a single encoding mode increased it in 41. Enabling ECIs let oqr produce a smaller symbol in 23 cases.

For each case, the benchmark rendered both the default and the text-as-given oqr symbols. The oqr scanner and the independent rxing decoder each recovered the expected text from all **12,504** symbols. The independent rqrr decoder recovered it from 12,432. [Benchmark method and commands](benchmarks/generator/README.md)

The expanded run measured size and readback. In the earlier 33-payload timing run on an Apple M2 Pro, encoding a 48-character URL to SVG took a median of 39.2 microseconds for oqr, 104 for fast_qr and 503 for the Rust qrcode crate. [Timing results](benchmarks/generator/RESULTS.md)

## Repository layout

| Path | What |
| --- | --- |
| `crates/oqr` | The library: `oqr::scan` and `oqr::generate` |
| `crates/oqr/src/scan/wxing` | The decoder, a patched copy of [wxing](https://github.com/wilinz/wxing) |
| `bindings/wasm`, `packages/js` | The WebAssembly bindings and the npm package |
| `bindings/uniffi` | The UniFFI facade behind Kotlin, Swift and Python |
| `packages/kotlin`, `packages/swift`, `packages/python` | The packages for each |
| `benchmarks` | Both benchmarks and their fixtures |

```sh
cargo test --release                       # Rust
npm ci --prefix packages/js && npm run build --prefix packages/js && npm test --prefix packages/js
```

## License

Apache License 2.0. The detector and super-resolution models are from WeChatCV and the decoder derives from wxing and ZXing, all under the same license. See [NOTICE](NOTICE).
