# oqr

QR code generator and scanner for Python, built on the Rust [`oqr`](https://github.com/Calvin-LL/oqr) library. It writes the smallest code that holds your data, draws it as SVG or PNG, and reads codes back from images through perspective, blur and low contrast.

```sh
pip install oqr
```

## Generate

```python
import oqr

qr_code = oqr.QrCode("https://example.com/menu")
svg = qr_code.svg()
png = qr_code.png(512)  # bytes of a 512 by 512 PNG

open("menu.png", "wb").write(png)
print(qr_code.version(), qr_code.error_correction_level(), qr_code.module_count())
```

Every option has a default, so pass only the ones you want to change:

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
| `auto_capitalize_domain` | `True` | Upper case the host of a URL when that saves room |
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

## Scan

Make one `Scanner` and reuse it. It takes raw pixels, either RGBA or one byte a pixel.

```python
import oqr
from PIL import Image

scanner = oqr.Scanner()

image = Image.open("photo.jpg").convert("RGBA")
for code in scanner.scan_rgba(image.tobytes(), image.width, image.height):
    print(code.text, code.corners)

gray = Image.open("photo.jpg").convert("L")
codes = scanner.scan_gray(gray.tobytes(), gray.width, gray.height, gray.width)
```

Each `ScannedCode` has `text`, `bytes`, `corners` (four `Point`s: top left, top right, bottom right, bottom left), `version`, `mask`, `error_correction_level` and `structured_append`.

## Errors

Everything raises a subclass of `oqr.OqrError`: `InvalidArgument`, `Generate`, `ModelLoad` or `Scan`.

## Development

```sh
pip install maturin pytest
maturin develop
pytest
```

## License

Apache-2.0
