# oqr

The Python 3.9+ bindings for [`oqr`](https://github.com/Calvin-LL/oqr) generate QR codes as SVG or PNG and scan raw RGBA or grayscale pixels.

Before the first release, [build from source](#development). For released versions, install the package from PyPI with pip.

```sh
pip install oqr
```

## Generate

```python
import oqr

qr_code = oqr.QrCode("https://example.com/menu")
svg = qr_code.svg()
png = qr_code.png(512)  # bytes of a 512 by 512 PNG

with open("menu.png", "wb") as output:
    output.write(png)
print(qr_code.version(), qr_code.error_correction_level(), qr_code.module_count())
```

oqr may uppercase the host of an HTTP or HTTPS URL if that makes the code smaller or increases error correction. To preserve the exact text, set `auto_capitalize_domain=False` in `QrOptions`. Other fields keep their defaults.

```python
qr_code = oqr.QrCode(
    "https://example.com/menu",
    oqr.QrOptions(
        error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
        style=oqr.Style.SQUARE,
        background_padding=2,
    ),
)
```

| Option                   | Default    | Meaning                                                          |
| ------------------------ | ---------- | ---------------------------------------------------------------- |
| `error_correction_level`       | `LOW`      | The lowest level the code may have                               |
| `auto_upgrade_error_correction_level` | `True`     | Raise the level as far as the chosen version has room for        |
| `min_version`            | `1`        | The smallest version to use, 1 to 40                             |
| `mask_pattern`               | best score | The mask pattern, 0 to 7                                         |
| `auto_capitalize_domain` | `True` | Uppercase the URL host when it improves size or error correction |
| `style`                  | `ROUNDED`  | `ROUNDED` or `SQUARE`                                            |
| `background_padding`             | the style's | Modules of background around the code                            |

`oqr.QrCode.from_bytes(b"...")` encodes arbitrary bytes. `oqr.QrCode.from_json(...)` takes the library's complete input as JSON, which reaches every styling option (colors and corner radii per part, hand-picked segments, FNC1, structured append):

```python
import json

# the default rounded style, with blue modules
blue = {"modules": {"color": "#1d4ed8"}}
# a plain square code, with only the finders rounded
rounded_finders = {
    "base": "square",
    "finderOuter": {"topLeftRadius": 2.8, "topRightRadius": 2.8, "bottomRightRadius": 2.8, "bottomLeftRadius": 2.8},
}
qr_code = oqr.QrCode.from_json(json.dumps({"data": {"text": "hello"}, "style": blue}))
```

A style in JSON starts from a `base` (`"rounded"`, the default, or `"square"`) and names only what it changes. The parts are `finderOuter`, `finderInner`, `alignmentOuter`, `alignmentInner`, `alignmentCenterOuter`, `alignmentCenterInner`, `modules` and `background`, each with a `color` and four corner radii in modules. Any field left out keeps the base's value.

`oqr.QrCodeSequence` splits one message over up to 16 codes of the same version with Structured Append. It has the same three constructors as `QrCode`, each taking the number of codes after the message:

```python
from pathlib import Path

sequence = oqr.QrCodeSequence("a message too long for one small code", 3)
for index, qr in enumerate(sequence.symbols()):
    Path(f"part-{index}.png").write_bytes(qr.png(512))
```

Every scanned part reports `structured_append.index`, `.total` and `.parity` (the same as `sequence.parity()`), so the parts can be joined in order.

`oqr.CenterImage` puts an image, such as a logo, in the middle of a code. Pass the SVG markup and its alpha channel, one byte per pixel, which decides the modules the image hides. The image is drawn only as large as the code can take and still scan, so a higher error correction level leaves it more room:

```python
logo = oqr.CenterImage.from_svg(svg, alpha, width, height)
qr = oqr.QrCode(
    "https://example.com/menu",
    oqr.QrOptions(error_correction_level=oqr.ErrorCorrectionLevel.HIGH, image=logo),
)
```

`QrOptions` also takes `max_image_size` (default `1.0`) and `image_margin` (default `0.05`), both fractions of the code's width. `CenterImage.from_url` links an image instead of inlining it, `QrCode.from_json(json, logo)` takes the image next to the JSON input, and `oqr.probe_image_size(json, version, logo)` reports how large the image can be at a given version.

A generated code describes itself with `qr.segments()` (the mode, text and bit count of each segment) and `qr.svg_size()`. `oqr.square_png(text, module_pixels)` renders a plain code for low resolution printers, with every module exactly `module_pixels` wide.

## Scan

Make one `Scanner` and reuse it. It takes raw pixels, either RGBA or one byte per grayscale pixel. This example uses [Pillow](https://pypi.org/project/pillow/) to decode a JPEG.

```python
import oqr
from PIL import Image

scanner = oqr.Scanner()

image = Image.open("photo.jpg").convert("RGBA")
for code in scanner.scan_rgba(image.tobytes(), image.width, image.height):
    print(code.text, code.corners)

gray = Image.open("photo.jpg").convert("L")
codes = scanner.scan_gray(gray.tobytes(), gray.width, gray.height, gray.width)

# Faster scanning for live feeds or batch filtering (defaults to Effort.HIGH)
fast_codes = scanner.scan_rgba(
    image.tobytes(), image.width, image.height, oqr.ScanOptions(effort=oqr.Effort.LOW)
)
```

`ScanOptions(effort=...)` accepts `Effort.LOW`, `Effort.MEDIUM`, or `Effort.HIGH` (the default). Each `ScannedCode` has `text`, `bytes`, `corners` (four `Point`s: top left, top right, bottom right, bottom left), `version`, `mask`, `error_correction_level`, `structured_append`, `fnc1`, `segments` (the stretches of the data bit stream, each with a `mode`, `text` and bit range) and `modules`. `modules` is the sampled grid: `modules.is_dark(x, y)` and `modules.role(x, y)` describe one module, and `modules.packed_bits()` returns them all.

## Errors

Everything raises a subclass of `oqr.OqrError`: `InvalidArgument`, `Generate`, `ModelLoad` or `Scan`.

## Development

From `packages/python` in an active virtual environment, build and test the bindings with Rust and maturin. Pillow is only needed for the image file example.

```sh
pip install "maturin>=1.16,<2" pytest pillow
maturin develop
pytest
```

## License

Apache-2.0
