# QR decoder benchmark

The [scanner comparison](../../README.md#scanner-benchmark) measures exact matches and mean time per image. To run it, install Node 24 or newer and the Rust toolchain in `rust-toolchain.toml`, then run these commands from the repository root.

```sh
npm ci --prefix packages/js
npm run build --prefix packages/js
npm ci --prefix benchmarks/scanner
npm test --prefix benchmarks/scanner
npm run benchmark --prefix benchmarks/scanner -- --output /tmp/qr-results.json
```

The default run includes the 55 bundled ZXing images. Run just those images with `npm run benchmark --prefix benchmarks/scanner -- --suite upstream`. To use a different copy of the two image sets, pass `--zxing-dir <blackbox-directory>`.

All 565 default benchmark inputs are checked in under [fixtures](fixtures/). The five rendered suites store one lossless PNG per case and a `cases.json` listing their order, labels and settings. To rebuild these suites after editing a renderer, run `node benchmarks/scanner/generate-fixtures.mjs` and commit the updated fixtures with the change. Ordinary benchmark runs load the saved files.

Use `--images /tmp/qr-frames` to export the selected non-ZXing frames as PNGs. The JSON report records the environment, scanner revision and Wasm hash, npm versions, per-image labels, returned texts, errors and individual timings. The benchmark runs offline after installation.

Both the benchmark and the native frame exporter accept `--suite web-qr` to read the [162 web QR images](fixtures/web-qr/) directly from the checkout. The EU, OpenCV and Barcelona suites read from [separately prepared datasets](../datasets/README.md). The web suite includes artwork, dithered portraits and damaged codes. It retains decoder output for unlabeled images and scores only verified payloads.

## Reproduce the published comparison

After the install and build steps above, prepare the [public datasets](../datasets/README.md) once. The `barcelona-print` selection reads only images 360439 through 362310 of the pinned Barcelona archive. It can run alongside the other suites in a single results file.

```sh
python3 benchmarks/datasets/prepare.py eu-dcc opencv barcelona
cd benchmarks/scanner
set -- --suite synthetic --suite large --suite camera --suite styled --suite negative \
  --suite photos --suite upstream --suite eu-dcc --suite opencv --suite barcelona-print --suite web-qr
node run.mjs "$@" --repeats 1 --output /tmp/qr-results.json
node report.mjs /tmp/qr-results.json
```

The runner writes results even when a decoder throws and the command exits with status 1. Check the reported errors before publishing. The first report covers Node only. Once native Open QR results are available, the comparison table and chart show only the Rust build of Open QR. The raw Node results stay in the JSON for reference.

## Rust, Java and Python readers

Continue in `benchmarks/scanner` after the one-call run above. Use a fresh export directory. All nine configurations start from decoded color pixels, warm up three times on the first frame, then time one call per image including any luminance conversion and text extraction. Run them sequentially on the same machine as Node.

- [Rust](native/rust/src/main.rs) uses the workspace toolchain and locked crates. Native Open QR enables the default scanner features, including `charsets` for text conversion. The WebAssembly binding uses the JavaScript `TextDecoder` API for those character sets.
- [Java](native/java/Scan.java) needs JDK 17 or newer. Set `ZXING_CP` to the classpath containing [ZXing core 3.5.4](https://repo.maven.apache.org/maven2/com/google/zxing/core/3.5.4/) and [Gson 2.13.2](https://repo.maven.apache.org/maven2/com/google/code/gson/gson/2.13.2/). The published run used Temurin 27.0.1.1.
- [Python](native/python/scan.py) needs OpenCV (`cv2`), `zxing-cpp`, `pyzbar` and the ZBar shared library. The published run used Python 3.15.2 with Homebrew OpenCV 5.1.0 and ZBar 0.23.95, `zxing-cpp==3.2.2` and `pyzbar==0.1.9`.

```sh
frames=/tmp/qr-frames
results=/tmp/qr-results.json
node export-frames.mjs "$frames" "$@"
cargo build --locked --release -p open-qr-scanner-bench
for reader in open-qr-low open-qr-medium open-qr rxing rqrr; do
  ../../target/release/open-qr-scanner-bench "$reader" "$frames" > "/tmp/$reader.json"
done
java -Djava.awt.headless=true -cp "$ZXING_CP" native/java/Scan.java "$frames" > /tmp/java.json
for reader in zxing-cpp zbar opencv; do
  python3 native/python/scan.py "$reader" "$frames" "/tmp/$reader.json"
done

node add-native.mjs "$results" "$frames" open-qr-rust /tmp/open-qr.json 'Open QR (High)' 'Scanner::scan_rgba_with at High effort in a release build.' 'Open QR (High)'
node add-native.mjs "$results" "$frames" open-qr-rust-medium /tmp/open-qr-medium.json 'Open QR (Medium)' 'Scanner::scan_rgba_with at Medium effort in a release build.' 'Open QR (Medium)'
node add-native.mjs "$results" "$frames" open-qr-rust-low /tmp/open-qr-low.json 'Open QR (Low)' 'Scanner::scan_rgba_with at Low effort in a release build.' 'Open QR (Low)'
node add-native.mjs "$results" "$frames" rxing /tmp/rxing.json 'rxing 0.9.4' 'QRCodeMultiReader with hybrid binarization and TryHarder.' rxing
node add-native.mjs "$results" "$frames" rqrr /tmp/rqrr.json 'rqrr 0.11.0' 'PreparedImage::detect_grids followed by Grid::decode for each grid.' rqrr
node add-native.mjs "$results" "$frames" java /tmp/java.json 'ZXing 3.5.4' 'QRCodeMultiReader with hybrid binarization and TRY_HARDER.' 'ZXing'
node add-native.mjs "$results" "$frames" zxing-cpp /tmp/zxing-cpp.json 'ZXing-C++ 3.2.2' 'read_barcodes with QR format and plain text.' ZXing-C++
node add-native.mjs "$results" "$frames" zbar /tmp/zbar.json 'ZBar 0.23.95' 'pyzbar 0.1.9 with grayscale input and only QR enabled.' ZBar
node add-native.mjs "$results" "$frames" opencv /tmp/opencv.json 'OpenCV 5.1.0' 'QRCodeDetector.detectAndDecodeMulti on BGR pixels.' OpenCV
node report.mjs "$results"
```

The last argument to `add-native.mjs` is an optional short name for the chart. Supply it only for timings collected with the same color-pixel input, warmup, repeat count and host as the Node run. Update labels to match installed versions. The report adds language labels to the other readers. For Apple Vision and ML Kit, Swift and Kotlin identify the clients that call each SDK.

## Apple Vision and ML Kit

Both readers use the PNGs from the same frame export. The chart excludes both readers because Vision takes a `CGImage` in an iOS simulator and ML Kit takes a bitmap in an Android emulator. These measurements do not predict latency on a phone.

The [Vision runner](native/apple/main.swift) uses `VNDetectBarcodesRequest` with only QR enabled. On the iOS 27.2 Simulator the default request failed to initialize. On CPU, revisions 3 and 4 missed even the clean control. The published run used revision 2 on CPU. It measures that configuration only.

On an Apple silicon Mac with Xcode, boot an iOS 27.2 simulator. Set `simulator` to its identifier from `xcrun simctl list devices booted`. Run these commands in `benchmarks/scanner` after exporting the frames.

```sh
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc -sdk "$sdk" -target arm64-apple-ios17.0-simulator \
  -O native/apple/main.swift -o /tmp/vision-ios
xcrun simctl spawn "$simulator" /tmp/vision-ios "$frames" 1 > /tmp/apple.json
node add-native.mjs "$results" "$frames" apple-vision /tmp/apple.json \
  'Apple Vision (iOS 27.2 Simulator, rev. 2)' \
  'VNDetectBarcodesRequest revision 2 on the CPU, QR only, on an iPhone 18 Pro simulator. The default revision failed on the control.'
```

The [Android runner](native/android/) needs the Android SDK and a running emulator or connected device. It uses ML Kit's bundled model with only QR enabled. Update both labels and notes to match your devices and OS versions. Leave off the optional chart label for both readers.

```sh
native/android/run.sh "$frames" /tmp/android.json 1
node add-native.mjs "$results" "$frames" ml-kit /tmp/android.json \
  'ML Kit barcode-scanning 17.3.0 (Android 17)' \
  'The bundled QR reader ran on an arm64 Android 17 emulator on the same Mac. Time covers one process call on a decoded bitmap.'
node report.mjs "$results"
```

## Accuracy and time

`report.mjs` writes the [Pareto frontier](frontier.svg) beside the report when the JSON includes individual timings and labeled positive images. A custom output like `node report.mjs results.json /tmp/run.md` creates `/tmp/run-frontier.svg`. A split dataset index contains only totals, so it produces just the table.

Each point uses the exact-match rate and arithmetic mean time per call on the same labeled positive images, including misses and errors. Controls and unverified examples contribute to neither axis. The mean captures the cost of slow scans that the median can hide. The report keeps the median on the 240 distortion frames for comparison with earlier runs.

A scanner is on the Pareto frontier if no other scanner is at least as accurate and at least as fast with a strict advantage in either measure. Selection uses unrounded timings and hit counts. The line connects measured configurations. Small timing differences can change their order on another run.

## Test images

The original `synthetic` suite contains 240 single-code images at 480 by 360 pixels. Each of the 30 conditions contains QR versions 1, 3, 5 and 7 at error correction levels L, M, Q and H respectively, each in two poses. The poses differ in position, roll (-7 or +19 degrees) and tilt direction. The independent `qrcode` encoder supplies the modules. Every scene is sampled four times per output pixel. The front-facing symbol spans 174 pixels except in the small-code sweep.

| Condition | Levels |
| --- | --- |
| Clean control | Front-facing, high contrast |
| Pitch and yaw, swept separately | Pinhole projection at 30, 50, 60, 70 and 75 degrees from face-on. At 75 degrees the sightline is 15 degrees above the label plane. |
| Cylinder | Orthographic projection of a label spanning 60, 100, 140 or 170 degrees around a cylinder |
| Ripple | One sinusoidal vertical displacement across the symbol, with amplitude 3%, 7% or 12% of its width |
| Small code | 3, 2, 1.5 or 1.15 pixels per module before roll |
| Blur | Gaussian blur with standard deviation 0.8, 1.6 or 2.5 pixels |
| Low contrast | Ink-to-paper differences of 64, 32 or 16 on an 8-bit scale with a luminance gradient and seeded noise |
| Combined | Pitch, ripple and blur at (55 degrees, 4%, 0.8 px) and (65 degrees, 7%, 1.1 px) |

Four separate negative controls contain blank paper, stripes, a checkerboard and noise.

The upstream suite uses the original PNGs and UTF-8 labels from ZXing 3.5.3 at commit `f0f1a94439db0300ff0c4618f4e0a41aa630aeac`. The two sets contain 20 and 35 images, respectively. The loader keeps their original resolution, composites transparency onto white, and corrects the single label typo in `qrcode-2/13.txt` from `photograph` to `photography` when scoring. [Local fixtures and license](fixtures/zxing/) · [Upstream source](https://github.com/zxing/zxing/tree/f0f1a94439db0300ff0c4618f4e0a41aa630aeac/core/src/test/resources/blackbox)

## Photographs

The default benchmark includes the `photos` suite. Run it on its own with `npm run benchmark --prefix benchmarks/scanner -- --suite photos`. The [four uncropped photographs](fixtures/photos/) are 361 by 480 pixel JPEG stills with no EXIF data or embedded video. A hit requires exactly one result matching the expected text.

| Subject | Photos | Expected text |
| --- | ---: | --- |
| QR code printed inside a crown on a Burger King bag | 1 | `https://burgerkingca.app.link/SzM1zoP8lXb` |
| Aberdeen Centre screen photographed from three angles with reflections | 3 | `https://www.aberdeencentre.com/en/home.php` |

## Large symbols and maximum payloads

Run `npm run benchmark --prefix benchmarks/scanner -- --suite large` for 40 images. Repeat `--suite` to select multiple suites. Each condition uses two distinct, seeded ASCII payloads and preserves the four-module quiet zone. Exact-text scoring checks every character in each payload.

| Group | What changes |
| --- | --- |
| Density (16 frames) | Versions 10, 20, 30 and 40 with full byte-mode payloads at level M. Each symbol is rendered at 354 and 637.2 pixels wide on a 1280 by 720 frame. |
| Capacity (12 frames) | Version 40 at 3 pixels per module. Level L holds 7,089 digits, 4,296 alphanumeric characters or 2,953 ASCII bytes. Byte-mode cases also fill levels M (2,331), Q (1,663) and H (1,273). |
| Frame fill (12 frames) | Versions 3 and 40 on a 1920 by 1080 frame. The symbol plus its quiet zone occupies 50%, 90% or 98% of frame height. |

Version 40 is the largest standard Model 2 symbol, with 177 by 177 modules. The case metadata includes mode, character count, error correction level and nominal pixels per module. [DENSO WAVE version reference](https://www.qrcode.com/en/about/version.html)

## Camera artifacts

Run `npm run benchmark --prefix benchmarks/scanner -- --suite camera` for 78 simulated 720p exposures. Each of 13 conditions uses the same six scenes, versions 3, 20 and 40 at level M, with two seeded payloads and slightly different poses. The symbol is 486 pixels wide before rotation. That gives approximately 16.8, 5.0 and 2.75 pixels per module respectively.

| Condition | Model |
| --- | --- |
| Sharp control | Four subpixel samples per pixel with a flat, evenly lit background |
| Focus blur | A circular aperture spreads each point of light across a disk with radius 1, 2, 3, 4 or 7 sensor pixels |
| Camera motion | Uniform exposure during straight-line motion of 5 or 11 pixels at 23 degrees |
| Low light | Signal-dependent Gaussian approximation to photon shot noise at 80 or 20 peak electrons, plus 2 electrons RMS of read noise |
| JPEG | Encode and decode the captured image at quality 55 or 18 with the pinned jpeg-js codec |
| Combined handheld | 2-pixel defocus radius, 5-pixel motion, 35 peak electrons, then JPEG quality 35 |

Blur and sensor noise operate on linear light. The renderer converts to sRGB before JPEG compression and saves the decoded pixels as a lossless PNG. These are monochrome still-frame simulations with known settings. They measure sensitivity to defocus and other artifacts independently of autofocus behavior or a particular phone camera.

## Styled codes, logos and quiet zones

Run `npm run benchmark --prefix benchmarks/scanner -- --suite styled` for 144 paired frames. Four styles of the Open QR generator (square, dots, joined curves and asymmetric leaf corners) use version 5, error correction H and five pixels per module. Each of three seeded designs has a distinct payload, a fixed mask and a central logo spanning 18%, 24% or 30% of symbol width. Each logo has a two-color and a black-and-white rendering of the same shape. Each design also has a logo-free control.

Every symbol appears on the same seeded printed pattern with either a white four-module quiet zone or clutter touching the symbol on all four sides. The inner QR pixels and position are identical within each sharp pair. Both variants are tested sharp and with a 3-pixel defocus radius applied separately to each linear RGB channel. The frame includes the colored logo and the surrounding pattern throughout the blur.

The [source atlas](fixtures/qr-rs-1.0.67.png) contains 36 source symbols rendered by qr.rs 1.0.67, the generator that became `open_qr::generate`. During fixture generation, each tile is placed onto the printed pattern with both quiet-zone settings and both focus settings. The benchmark reads the [144 finished images](fixtures/styled/). To replace the source atlas, run `node benchmarks/scanner/generate-styled.mjs /path/to/package` with an extracted qr.rs 1.0.67 package, then rebuild the fixtures. The atlas generator checks the package version, QR version, mask, logo bounds and centering.

## Scoring and timing

A hit on a rendered fixture requires exactly one result matching the labeled string, including whitespace. Some upstream images contain additional codes, so the label may appear anywhere in the returned list. A different text, an empty result and a thrown adapter error have separate statuses. An unexpected exception produces a nonzero exit code after reporting. Negative controls count any returned text as a false positive. Accuracy counts each distinct image once. All repetitions must agree on status and returned texts (in any order). A differing repetition is recorded with its pass number and outcome, and the image is scored as inconsistent. The regression test preserves seven known recoveries and all four negative controls on Open QR.

Each Node decoder gets three unmeasured warmup calls. The runner then rotates decoder order and measures three calls per image by default (`--repeats N`). Every call receives a fresh copy of the same full-frame RGBA pixels. Each suite reports its own median and p95 over all calls, including misses. The original synthetic results remain comparable across runs. The timer covers input conversion in each adapter, decoding and result extraction. It excludes fixture loading, the harness input copy and initialization. These are Node timings on already captured images. Open QR also produces corners and module metadata in its timed call.

| Decoder | Entry point and settings |
| --- | --- |
| Open QR | The npm package built from this repository, public `Scanner.scan` |
| qr-scanner-wechat | OpenCV WeChat Wasm, public single-result `scan` |
| zxing-wasm | ZXing-C++ reader, QR format, plain text, default search settings |
| @undecaf/zbar-wasm | Reused ZBar scanner, QR only, consecutive-frame cache disabled |
| quircs-wasm | `read_qrcodes_from_image_data` with extra processing enabled. Returned bytes are interpreted as UTF-8. |
| @zxing/library | QRCodeReader, hybrid binarizer and TRY_HARDER |
| @nuintun/qrcode | Grayscale, binarize, detect and decode with candidate success feedback |
| qr | `decodeQR` with unlimited retry effort and time budget for still-image accuracy |
| jsqr | Full-frame RGBA, default inversion handling |
| qr-scanner | Nimiq's packaged fallback decoder in a Node worker, both polarities. Time includes the worker round trip. |
| qrcode-reader | Synchronous bitmap decode |

The comparison covers these configurations of ten npm alternatives. Browser-native detection, commercial SDKs, hardware autofocus, tracking across frames, multi-code recall and mobile-device latency are outside its scope. The synthetic total weights each rendered image equally, so changing the mix of conditions can change the ranking.
