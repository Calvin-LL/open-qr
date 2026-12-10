# oqr for Android

QR code generator and scanner for Kotlin on Android, built on the Rust [`oqr`](https://github.com/Calvin-LL/oqr) library. It writes the smallest code that holds your data, draws it as SVG or PNG, and reads codes from camera frames through perspective, blur and low contrast.

```kotlin
dependencies {
    implementation("sh.calvin.oqr:oqr:0.1.0")
}
```

The library needs Android 7.0 (API 24) and ships for `arm64-v8a`, `armeabi-v7a` and `x86_64`, aligned for 16 KB pages.

## Generate

```kotlin
import android.graphics.BitmapFactory
import sh.calvin.oqr.*

val qrCode = QrCode("https://example.com/menu")
val svg = qrCode.svg()
val png = qrCode.png(512u)
val bitmap = BitmapFactory.decodeByteArray(png, 0, png.size)
```

Every option has a default, so pass only the ones you want to change:

```kotlin
val qrCode = QrCode(
    "https://example.com/menu",
    QrOptions(
        errorCorrectionLevel = ErrorCorrectionLevel.HIGH,
        style = Style.SQUARE,
        backgroundPadding = 2f,
    ),
)
```

| Option                 | Default    | Meaning                                                      |
| ---------------------- | ---------- | ------------------------------------------------------------ |
| `errorCorrectionLevel`      | `LOW`      | The lowest level the code may have                           |
| `autoUpgradeErrorCorrectionLevel` | `true`     | Raise the level as far as the chosen version has room for    |
| `minVersion`           | `1`        | The smallest version to use, 1 to 40                         |
| `maskPattern`             | best score | The mask pattern, 0 to 7                                     |
| `autoCapitalizeDomain` | `true` | Upper case the host of a URL when that saves room |
| `style`                | `ROUNDED`  | `ROUNDED` or `SQUARE`                                        |
| `backgroundPadding`            | the style's | Modules of background around the code                        |

`QrCode.fromBytes(bytes)` encodes arbitrary bytes. `QrCode.fromJson(json)` takes the library's complete input as JSON, which reaches every styling option (colors and corner radii per part, hand-picked segments, FNC1, structured append).

A style in JSON starts from a `base` (`"rounded"`, the default, or `"square"`) and names only what it changes:

```kotlin
// the default rounded style, with blue modules
QrCode.fromJson("""{"data": {"text": "hello"}, "style": {"modules": {"color": "#1d4ed8"}}}""")
// a plain square code with one rounded corner on each finder
QrCode.fromJson("""{"data": {"text": "hello"}, "style": {"base": "square", "finderOuter": {"topLeftRadius": 2.8}}}""")
```

The parts are `finderOuter`, `finderInner`, `alignmentOuter`, `alignmentInner`, `alignmentCenterOuter`, `alignmentCenterInner`, `modules` and `background`, each with a `color` and four corner radii in modules. Any field left out keeps the base's value.

## Scan camera frames

Make one `Scanner` and reuse it for every frame. It is safe to share between threads. The Y plane of a CameraX `YUV_420_888` frame is already a grayscale image, so it goes to `scanGray` with the plane's row stride and no color conversion:

```kotlin
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import sh.calvin.oqr.ScannedCode
import sh.calvin.oqr.Scanner

class QrAnalyzer(private val onCodes: (List<ScannedCode>) -> Unit) : ImageAnalysis.Analyzer {
    private val scanner = Scanner()

    override fun analyze(image: ImageProxy) {
        image.use {
            val plane = image.planes[0]
            val pixels = ByteArray(plane.buffer.remaining())
            plane.buffer.get(pixels)

            val codes = scanner.scanGray(
                pixels,
                image.width.toUInt(),
                image.height.toUInt(),
                plane.rowStride.toUInt(),
            )
            if (codes.isNotEmpty()) onCodes(codes)
        }
    }
}

val analysis = ImageAnalysis.Builder()
    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
    .build()
    .apply { setAnalyzer(executor, QrAnalyzer { codes -> println(codes.first().text) }) }
```

Corners are in the pixels of the frame as the sensor delivers it, so rotate them by `image.imageInfo.rotationDegrees` before drawing over a preview. For a `Bitmap`, copy its `ARGB_8888` pixels into a `ByteArray` with `copyPixelsToBuffer` and call `scanRgba`.

Each `ScannedCode` has `text`, `bytes`, `corners` (four `Point`s: top left, top right, bottom right, bottom left), `version`, `mask`, `errorCorrectionLevel` and `structuredAppend`.

## Errors and memory

Everything throws a subclass of `OqrException`: `InvalidArgument`, `Generate`, `ModelLoad` or `Scan`.

`QrCode` and `Scanner` hold native memory that is freed when they are garbage collected. Both are `AutoCloseable`, so `close()` or `use { }` frees it sooner.

## Development

`build-native.sh` builds `liboqr_ffi.so` for every ABI into `src/main/jniLibs` with [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) and regenerates `src/main/kotlin/sh/calvin/oqr/Oqr.kt` with UniFFI. Run it before `./gradlew assembleRelease`.

The unit tests run on the host JVM against a host build of the library:

```sh
cargo build -p oqr-uniffi
./gradlew testDebugUnitTest
```

## License

Apache-2.0
