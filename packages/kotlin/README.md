# Open QR for Android

The Kotlin bindings for [Open QR](https://github.com/Calvin-LL/open-qr) generate QR codes as SVG, PNG or a bit matrix and scan camera frames on Android.

Before the first release, [build from source](#development). For released versions, add the Maven Central dependency.

```kotlin
dependencies {
    implementation("sh.calvin.openqr:open-qr:0.1.0")
}
```

The library requires Android 7.0 (API 24) or later and ships for `arm64-v8a`, `armeabi-v7a` and `x86_64`, aligned for 16 KB pages.

## Generate

```kotlin
import android.graphics.BitmapFactory
import sh.calvin.openqr.*

val qrCode = QrCode("https://example.com/menu")
```

A code has three outputs:

```kotlin
val svg = qrCode.svg         // an SVG document
val png = qrCode.png()       // a 512 by 512 PNG, or png(1024) for a larger one
val matrix = qrCode.matrix   // the modules themselves, to draw the code your own way

val bitmap = BitmapFactory.decodeByteArray(png, 0, png.size)
```

`matrix[x, y]` is `true` for a dark module, `matrix.size` is the number of modules along one side and `matrix.rows()` returns them all.

`qrCode.version`, `qrCode.errorCorrectionLevel` and `qrCode.maskPattern` describe the code. `qrCode.segments` says how the message was encoded, with the mode, text and bit count of each segment, and `qrCode.svgSize` is the side of the SVG in modules. A `QrCode` is a plain value: there is nothing to close.

Set options in a block after the message:

```kotlin
val qrCode = QrCode("https://example.com/menu") {
    minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
    style(StyleBase.SQUARE) {
        backgroundPadding = 2f
        modules { color = "#1d4ed8" }
    }
}
```

To use the same options for several codes, make them once with `val options = QrOptions { ... }` and pass them as `QrCode(text, options)`.

Open QR may uppercase the host of an HTTP or HTTPS URL if that makes the code smaller or increases error correction. To preserve the exact text, set `autoCapitalizeDomain = false`.

| Option                 | Default    | Meaning                                                      |
| ---------------------- | ---------- | ------------------------------------------------------------ |
| `minErrorCorrectionLevel` | `LOW` | The lowest level the code may have |
| `autoUpgradeErrorCorrectionLevel` | `true`     | Raise the level as far as the chosen version has room for    |
| `minVersion`           | `1`        | The smallest version to use, 1 to 40                         |
| `maskPattern`             | best score | The mask pattern, 0 to 7                                     |
| `autoCapitalizeDomain` | `true` | Uppercase the URL host when it improves size or error correction |
| `segmentation` | `OPTIMAL` | `OPTIMAL` mixes modes for the fewest bits, `UNIFORM` uses one segment |
| `autoEci` | `false` | Use a smaller charset than UTF-8, declared with an ECI, when it improves size or error correction. Many readers ignore ECIs |
| `kanjiMode` | `AUTO` | `NEVER` keeps Japanese text as UTF-8 bytes |
| `fnc1` | `null` | `Fnc1.Gs1` for GS1 data, `Fnc1.Aim(indicator)` for an AIM format |
| `structuredAppend` | `null` | A `StructuredAppend` header, to make the code one part of a sequence by hand |
| `style` | `ROUNDED` | `style(base) { ... }`: a base and what to change in it, or a `Style` |
| `image` | `null` | A `CenterImage` for the middle of the code |
| `svg` | | `svg { ... }` sets `withOverlay`, `minify` and `assumeDefaultColors` |

`QrCode(bytes)` encodes a `ByteArray` as it is, and `QrCode(segments)` a list of `InputSegment` in the order given: `Auto`, `Numeric`, `Alphanumeric`, `Kanji` and `Hanzi` take text, `Byte` takes bytes and `Eci` an assignment number.

A `Style` starts from a `base` (`StyleBase.ROUNDED`, the default, or `StyleBase.SQUARE`) and names only what it changes:

```kotlin
// the default rounded style, with blue modules
val blue = Style { modules { color = "#1d4ed8" } }
// a plain square code, with only the finders rounded
val roundedFinders = Style(StyleBase.SQUARE) { finderOuter { radius = 2.8f } }
val qrCode = QrCode("hello") { style = blue }
```

The parts are `finderOuter`, `finderInner`, `alignmentOuter`, `alignmentInner`, `alignmentCenterOuter`, `alignmentCenterInner`, `modules` and `background`, each with a hex `color` and a `radius` in modules. `topLeftRadius`, `topRightRadius`, `bottomRightRadius` and `bottomLeftRadius` set one corner. The finder and alignment parts also have `rotate`. A style also has `modulesNeighborStyle`, `backgroundPadding` and `roundBottomRight`. Anything left out keeps the base's value.

`QrCodeSequence` splits one message over up to 16 codes of the same version with Structured Append. It takes the number of codes after the message and is a `List<QrCode>`:

```kotlin
val sequence = QrCodeSequence("a message too long for one small code", 3)
val pngs = sequence.map { it.png() }
```

To read the message back, add every scanned code to a `ScannedSequence`. The parts can come in any order and from any number of frames:

```kotlin
val scanned = ScannedSequence()

fun onCodes(codes: List<ScannedCode>) {
    codes.forEach { scanned.add(it) }
    if (scanned.isComplete) println(scanned.text) // or scanned.bytes
}
```

`add` returns `false` for a code that is not a part of the message being collected. `scanned.total` is the number of parts and `scanned.missing` the positions still to scan. Each part also reports `structuredAppend.index`, `.total` and `.parity` (the same as `sequence.parity`).

`CenterImage` puts an image, such as a logo, in the middle of a code. The modules under its opaque pixels are left out. The image is drawn only as large as the code can take and still scan, so a higher error correction level leaves it more room. A small code at a low level may have no room, and then the image is left out:

```kotlin
val logo = BitmapFactory.decodeResource(resources, R.drawable.logo)
val qrCode = QrCode("https://example.com/menu") {
    minErrorCorrectionLevel = ErrorCorrectionLevel.HIGH
    image = CenterImage.fromBitmap(logo)
}
```

`CenterImage.fromSvg(svg)` stays sharp at every size. The SVG is rendered once to find its opaque parts. That rendering has no fonts, so convert text to paths, or pass the alpha channel yourself. `CenterImage.fromUrl` links an image instead of inlining it. All of them take a `maxSize` (default `1f`) and a `margin` (default `0.05f`), both fractions of the code's width.

## Scan an image

```kotlin
val scanner = Scanner()
val codes = scanner.scan(bitmap)
codes.forEach { println(it.text) }
```

A `Bitmap` can have any configuration, hardware bitmaps included.

## Scan camera frames

Make one `Scanner` and reuse it for every frame. It is safe to share between threads. The Y plane of a CameraX `YUV_420_888` frame is already a grayscale image, so it goes to `scanGray` with the plane's row stride and no color conversion:

```kotlin
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import sh.calvin.openqr.ScannedCode
import sh.calvin.openqr.Scanner

class QrAnalyzer(private val onCodes: (List<ScannedCode>) -> Unit) : ImageAnalysis.Analyzer {
    private val scanner = Scanner()

    override fun analyze(image: ImageProxy) {
        image.use {
            val plane = image.planes[0]
            val codes = scanner.scanGray(plane.buffer, image.width, image.height, plane.rowStride)
            if (codes.isNotEmpty()) onCodes(codes)
        }
    }
}

val analysis = ImageAnalysis.Builder()
    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
    .build()
    .apply { setAnalyzer(executor, QrAnalyzer { codes -> println(codes.first().text) }) }
```

Corners are in the pixels of the frame as the sensor delivers it, so rotate them by `image.imageInfo.rotationDegrees` before drawing over a preview. `scanGray` and `scanRgba` also take a `ByteArray`.

Pass `options = ScanOptions { effort = Effort.LOW }`, or `Effort.MEDIUM`, when you want faster frame times on live camera feeds (the default is `Effort.HIGH`).

Each `ScannedCode` has `text`, `bytes`, `corners` (`topLeft`, `topRight`, `bottomRight` and `bottomLeft`, or all four with `toList()`), `version`, `maskPattern`, `errorCorrectionLevel`, `structuredAppend` and `fnc1`.

Pass `ScanOptions { details = true }` to also get `code.details`: the `segments` of the data bit stream (each with a `mode`, `text` and bit range), the sampled `matrix`, and `roleAt(x, y)`, which says what each module is for. It is off by default because most apps only need the message, and a camera analyzer should not pay for the rest on every frame.

## Errors and memory

Bad arguments throw `IllegalArgumentException`. Everything else throws a subclass of `OpenQrException`: `GenerateException`, `ModelLoadException` or `ScanException`.

Only `Scanner` holds native memory. It is freed when the scanner is garbage collected, or sooner with `close()` or `use { }`.

## Development

From `packages/kotlin`, run `./build-native.sh` with the Android NDK installed. It builds `libopen_qr_ffi.so` for every ABI into `src/main/jniLibs` with [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) and regenerates `src/main/kotlin/sh/calvin/openqr/ffi/OpenQrFfi.kt` with UniFFI. The API apps use is the hand-written Kotlin in `src/main/kotlin/sh/calvin/openqr` on top of it. Run it before `./gradlew assembleRelease`.

The unit tests run on the host JVM against a host build of the library:

```sh
cargo build -p open-qr-uniffi
./gradlew testDebugUnitTest
```

## License

Apache-2.0
