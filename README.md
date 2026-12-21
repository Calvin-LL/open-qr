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

We tested 21 scanners on 3,059 labeled images. At High effort, Open QR scanned **2,485 of 3,059 labeled images (81.2%)**.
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

| Effort           | Neural detection | Subpixel grayscale sampling | Binarizers | Super-resolution | Curved or tilted code recovery | Two-finder recovery | Mask decoded codes | Full-frame retry | Single-channel RGB retry |
| ---------------- | :--------------: | :-------------------------: | :--------: | :--------------: | :----------------------------: | :-----------------: | :----------------: | :--------------: | :----------------------: |
| `High` (default) |        ✅        |             ✅              |     4      |        ✅        |               ✅               |         ✅          |         ✅         |        ✅        |            ✅            |
| `Medium`         |        ✅        |             ✅              |     4      |        ✅        |               ✅               |         ✅          |         ✅         |        ❌        |            ❌            |
| `Low`            |        ✅        |             ✅              |     1      |        ❌        |               ❌               |         ❌          |         ❌         |        ❌        |            ❌            |

## How the scanner works

A neural detector locates candidate regions, and a super-resolution network can enlarge small codes. If the detector misses a code, the decoder can retry on the full frame. It handles perspective, curved surfaces and mirrored codes.

The scanner ships with both models (about 1 MB combined). Inference runs in Rust with SIMD on WebAssembly and 64-bit ARM.

## Generating QR codes

By default, Open QR may [uppercase a URL host](#why-the-codes-are-smaller) to reduce the symbol size or improve error correction. Try to [make your path uppercase](https://shkspr.mobi/blog/2025/02/why-are-qr-codes-with-capital-letters-smaller-than-qr-codes-with-lower-case-letters/) as well if the server handles uppercase paths correctly. Keep the URL scheme (e.g. `https://`) lowercase because [Android matches URI schemes case-sensitively](https://developer.android.com/guide/topics/manifest/data-element#scheme).

### Outputs and details

The output formats are SVG, a PNG or a bit matrix. It also reports its version, error correction level, mask pattern and other details.

### Putting an image in the middle

A center image hides the modules under its opaque pixels. Open QR draws it only as large as the code can take and still scan, so raise the error correction level to leave it more room. A small code at a low level may have no room, and then the image is left out.

|                                             Level L                                              |                                               Level M                                                |                                                           Level Q                                                            |                                                Level H                                                |
| :----------------------------------------------------------------------------------------------: | :--------------------------------------------------------------------------------------------------: | :--------------------------------------------------------------------------------------------------------------------------: | :---------------------------------------------------------------------------------------------------: |
| <img src="docs/images/heart-low.svg" width="180" alt="Version 4 QR code with a small red heart"> | <img src="docs/images/heart-medium.svg" width="180" alt="Version 4 QR code with a larger red heart"> | <img src="docs/images/heart-quartile.svg" width="180" alt="Version 4 QR code with a red heart spanning a third of the code"> | <img src="docs/images/heart-high.svg" width="180" alt="Version 4 QR code with the largest red heart"> |

The SVG is rendered once to find its opaque parts. That rendering has no fonts, so convert text to paths, or pass the alpha channel yourself.

### Styling

|                                                      Rounded                                                       |                                                 Square                                                  |                                                Dotted                                                |                                                        Joined                                                        |
| :----------------------------------------------------------------------------------------------------------------: | :-----------------------------------------------------------------------------------------------------: | :--------------------------------------------------------------------------------------------------: | :------------------------------------------------------------------------------------------------------------------: |
| <img src="docs/images/style-rounded.svg" width="180" alt="Default black QR code with rounded modules and corners"> | <img src="docs/images/style-square.svg" width="180" alt="Square QR code with a four-module quiet zone"> | <img src="docs/images/style-dots.svg" width="180" alt="Blue QR code with dots and circular finders"> | <img src="docs/images/style-joined.svg" width="180" alt="Green QR code with joined modules and leaf-shaped finders"> |

### Generating a sequence

Structured Append splits one message across up to 16 QR codes. Scan the three parts below in any order and pass the results to `ScannedSequence` to scan `https://calvin.sh/tools/qr/`.

|                                         Part 1                                         |                                         Part 2                                          |                                         Part 3                                         |
| :------------------------------------------------------------------------------------: | :-------------------------------------------------------------------------------------: | :------------------------------------------------------------------------------------: |
| <img src="docs/images/sequence-1.svg" width="249" alt="First QR code in the sequence"> | <img src="docs/images/sequence-2.svg" width="249" alt="Second QR code in the sequence"> | <img src="docs/images/sequence-3.svg" width="249" alt="Third QR code in the sequence"> |
|                                      `https://c`                                       |                                       `alvin.sh/`                                       |                                      `tools/qr/`                                       |

## Why the codes are smaller

A QR code grows in steps called versions, from 21 modules a side (version 1) to 177 (version 40). At a fixed print size, a lower version means larger modules, which a camera reads from further away and through more blur. Open QR gets to a lower version in two ways:

**Mixed encoding.** Numeric mode uses about 3.3 bits per digit, Alphanumeric about 5.5 per character, Kanji 13 per character and Byte 8 per byte. Open QR uses a shortest-path search to choose segment boundaries, including the cost of switching modes.

![Mixing Byte, Kanji, Alphanumeric and Numeric modes cuts a ticket from 284 to 223 bits, shrinking the QR code from 29 × 29 to 25 × 25 modules with about 15% error correction.](docs/images/mixed-encoding.svg)

**Upper case domains, only when it helps.** The host of a web address means the same in either case, and in upper case it fits the 5.5 bit mode. So for an `http` or `https` URL Open QR tries an uppercase host, with the scheme, path, query and fragment untouched, and keeps it only if the code drops a version or gains an error correction level at the same size. Otherwise your text is encoded exactly as given. `https://calvin.sh/tools/qr/` goes from about 7% to 15% error correction at 25 modules a side this way. See [how to preserve the original case](#generating-qr-codes).

![Uppercasing calvin.sh cuts the URL from 228 to 221 bits, raising error correction from about 7% to 15% within the same 25 × 25 modules.](docs/images/uppercase-domain.svg)

## Generator benchmark

### Symbol width in modules at level M (smaller is better)

| Payload                                                | **Open QR** | qrcode (npm) | qr (npm) | qrcode-generator | fast_qr | qrcode (Rust) | qrcode (Python) | segno | rxing compact |
| ------------------------------------------------------ | ----------: | -----------: | -------: | ---------------: | ------: | ------------: | --------------: | ----: | ------------: |
| `tel:+15555550100`                                     |      **21** |           21 |       25 |               25 |      25 |            21 |              25 |    25 |            21 |
| `SMSTO:+15555550100:Reply STOP to unsubscribe`         |      **29** |           29 |       33 |               33 |      33 |            29 |              29 |    33 |            29 |
| `0109506000134352172712311012345ABC2112345678`         |      **25** |           25 |       29 |               33 |      29 |            25 |              29 |    29 |            25 |
| `otpauth://totp/Example:demo@example.com?s...`         |      **41** |           41 |       45 |               45 |      45 |            45 |              41 |    45 |            41 |
| `東京都千代田区丸の内一丁目九番一号`                   |      **29** |           33 |       33 |               33 |      33 |            33 |              33 |    29 |            29 |
| `本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024` |      **33** |           37 |       37 |               37 |      37 |            37 |              37 |    33 |            33 |

## Code examples

### Scanning

#### Rust

```rust
use open_qr::scan::*;

let scanner = Scanner::load()?;
let codes = scanner.scan(RgbaImage::new(&rgba, width, height)?)?;
```

All six features below are enabled by default.

```toml
[dependencies.open-qr]
version = "0.0.1"
default-features = false
features = [
    "generate",    # Generate QR codes as SVG or a BitMatrix
    "raster",      # Draw generated codes as PNG or RGBA pixels
    "text",        # Draw the text of SVG center images in the system's fonts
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

To host `oqr/scan.wasm` yourself, pass its URL or bytes to `Scanner.load`.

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

### Generating

#### Rust

```rust
use open_qr::generate::QrCode;

let qr = QrCode::new("https://calvin.sh/tools/qr/")?;
```

#### JavaScript and TypeScript

```js
import { Generator } from "oqr/generate";

const generator = await Generator.load();
const qr = generator.generate("https://calvin.sh/tools/qr/");
```

#### Python

```python
import oqr

qr = oqr.QrCode("https://calvin.sh/tools/qr/")
```

#### Kotlin

```kotlin
import sh.calvin.openqr.QrCode

val qr = QrCode("https://calvin.sh/tools/qr/")
```

#### Swift

```swift
import OpenQR

let qr = try QRCode("https://calvin.sh/tools/qr/")
```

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
