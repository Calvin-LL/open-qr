# oqr

The Python 3.9+ bindings for [`oqr`](https://github.com/Calvin-LL/oqr) generate QR codes as SVG, PNG or a bit matrix and scan raw RGBA or grayscale pixels.

Before the first release, [build from source](#development). For released versions, install the package from PyPI with pip.

```sh
pip install oqr
```

## Generate

```python
import oqr

qr = oqr.QrCode("https://example.com/menu")
```

A code has three outputs:

```python
qr.svg       # an SVG document as a str
qr.png(512)  # the bytes of a 512 by 512 PNG
qr.matrix    # the modules themselves, to draw the code your own way
```

`qr.matrix` is a `BitMatrix`. Iterating it gives the rows as lists of `bool`, `True` for a dark module, so `list(qr.matrix)` and `numpy.array(list(qr.matrix))` both work. `matrix.is_dark(x, y)` reads one module and `print(matrix)` draws the code in a terminal.

`qr.version`, `qr.size` (modules along one side), `qr.error_correction_level` and `qr.mask_pattern` describe the code. `qr.details` adds how the message was encoded: the mode, text and bit count of each segment, and the SVG's size.

Options are keyword arguments. Pass `bytes` instead of a `str` to encode them as they are.

```python
qr = oqr.QrCode(
    "https://example.com/menu",
    error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
    style=oqr.Style.SQUARE,
    background_padding=2,
)
```

| Option | Default | Meaning |
| --- | --- | --- |
| `error_correction_level` | `LOW` | The lowest level the code may have |
| `auto_upgrade_error_correction_level` | `True` | Raise the level as far as the chosen version has room for |
| `min_version` | `1` | The smallest version to use, 1 to 40 |
| `mask_pattern` | best score | The mask pattern, 0 to 7 |
| `auto_capitalize_domain` | `True` | Uppercase the URL host when it improves size or error correction |
| `style` | `ROUNDED` | `ROUNDED` or `SQUARE` |
| `background_padding` | the style's | Modules of background around the code |
| `image` | none | A `CenterImage` for the middle of the code |
| `max_image_size` | `1.0` | The widest the image may be, as a fraction of the code's width |
| `image_margin` | `0.05` | Clear space around the image, as a fraction of the code's width |

oqr may uppercase the host of an HTTP or HTTPS URL if that makes the code smaller or increases error correction. To preserve the exact text, pass `auto_capitalize_domain=False`.

### Every option

`oqr.QrCode.from_json(...)` takes the library's complete input as a `dict` or a JSON string, which reaches every styling option (colors and corner radii per part, hand-picked segments, FNC1, structured append):

```python
# the default rounded style, with blue modules
blue = {"modules": {"color": "#1d4ed8"}}
# a plain square code, with only the finders rounded
rounded_finders = {
    "base": "square",
    "finderOuter": {"topLeftRadius": 2.8, "topRightRadius": 2.8, "bottomRightRadius": 2.8, "bottomLeftRadius": 2.8},
}
qr = oqr.QrCode.from_json({"data": {"text": "hello"}, "style": blue})
```

A style starts from a `base` (`"rounded"`, the default, or `"square"`) and names only what it changes. The parts are `finderOuter`, `finderInner`, `alignmentOuter`, `alignmentInner`, `alignmentCenterOuter`, `alignmentCenterInner`, `modules` and `background`, each with a `color` and four corner radii in modules. Any field left out keeps the base's value.

### An image in the middle

`oqr.CenterImage` puts an image, such as a logo, in the middle of a code. Pass the SVG markup and its alpha channel, one byte per pixel, which decides the modules the image hides. The image is drawn only as large as the code can take and still scan, so a higher error correction level leaves it more room:

```python
logo = oqr.CenterImage.from_svg(svg, alpha, width, height)
qr = oqr.QrCode(
    "https://example.com/menu",
    error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
    image=logo,
)
```

`CenterImage.from_url` links an image instead of inlining it, `QrCode.from_json(input, image=logo)` takes the image next to the full input, and `oqr.probe_image_size(input, version, logo)` reports how large the image can be at a given version.

### A message over several codes

`oqr.QrCodeSequence` splits one message over up to 16 codes of the same version with Structured Append. It takes the number of codes after the message, then the same options as `QrCode`, and is a sequence of `QrCode`:

```python
from pathlib import Path

sequence = oqr.QrCodeSequence("a message too long for one small code", 3)
for index, qr in enumerate(sequence):
    Path(f"part-{index}.png").write_bytes(qr.png(512))
```

To read the message back, add every scanned code to a `ScannedSequence`. The parts can come in any order and from any number of scans:

```python
scanned = oqr.ScannedSequence()
for frame in frames:
    for code in scanner.scan(frame):
        scanned.add(code)
    if scanned.is_complete:
        print(scanned.text)  # or scanned.bytes
        break
```

`add` returns `False` for a code that is not a part of the message being collected. `scanned.total` is the number of parts and `scanned.missing` the positions still to scan. Each part also reports `structured_append.index`, `.total` and `.parity` (the same as `sequence.parity`).

### Low resolution printers

`oqr.square_png(text, module_pixels)` renders a plain code with every module exactly `module_pixels` wide, so no module edge falls between two printer dots.

## Scan

Make one `Scanner` and reuse it. `scan` takes a [Pillow](https://pypi.org/project/pillow/) image or a NumPy `uint8` array, grayscale, RGB or RGBA:

```python
import oqr
from PIL import Image

scanner = oqr.Scanner()
for code in scanner.scan(Image.open("photo.jpg")):
    print(code.text, code.corners)

# Faster scanning for live feeds or batch filtering (defaults to Effort.HIGH)
fast_codes = scanner.scan(frame, effort=oqr.Effort.LOW)
```

For raw pixels, `scan_rgba(pixels, width, height)` takes four bytes per pixel and `scan_gray(pixels, width, height, row_stride=...)` takes one. Both accept the same `effort` and `details` keywords.

Each `ScannedCode` has `text`, `bytes`, `corners` (four `Point`s: top left, top right, bottom right, bottom left), `version`, `mask_pattern`, `error_correction_level`, `structured_append` and `fnc1`.

Pass `details=True` to also get `code.details`: the `segments` of the data bit stream (each with a `mode`, `text` and bit range), the sampled `matrix`, and `role_at(x, y)` and `segment_at(x, y)`, which say what each module is for. It is off by default because most callers only need the message.

## Errors

Everything raises a subclass of `oqr.OqrError`: `InvalidArgumentError` (also a `ValueError`), `GenerateError`, `ModelLoadError` or `ScanError`.

## Development

From `packages/python` in an active virtual environment, build and test the bindings with Rust and maturin. Pillow is only needed for the image file example.

```sh
pip install "maturin>=1.16,<2" pytest pillow
maturin develop
pytest
```

## License

Apache-2.0
