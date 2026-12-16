# Open QR for Python

The Python 3.9+ bindings for [Open QR](https://github.com/Calvin-LL/open-qr) generate QR codes as SVG, PNG or a bit matrix and scan raw RGBA or grayscale pixels.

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

`qr.version`, `qr.error_correction_level` and `qr.mask_pattern` describe the code. `qr.details` adds how the message was encoded: the mode, text and bit count of each segment, and the SVG's size.

Options are keyword arguments. Pass `bytes` instead of a `str` to encode them as they are, or a list of `InputSegment` to pick the segments yourself.

```python
qr = oqr.QrCode(
    "https://example.com/menu",
    error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
    style=oqr.Style(base=oqr.StyleBase.SQUARE, background_padding=2),
)
```

| Option | Default | Meaning |
| --- | --- | --- |
| `error_correction_level` | `LOW` | The lowest level the code may have |
| `auto_upgrade_error_correction_level` | `True` | Raise the level as far as the chosen version has room for |
| `min_version` | `1` | The smallest version to use, 1 to 40 |
| `mask_pattern` | best score | The mask pattern, 0 to 7 |
| `auto_capitalize_domain` | `True` | Uppercase the URL host when it improves size or error correction |
| `segmentation` | `OPTIMAL` | `OPTIMAL` mixes modes for the fewest bits, `UNIFORM` uses one segment |
| `auto_eci` | `False` | Use a smaller charset than UTF-8, declared with an ECI, when it improves size or error correction. Many readers ignore ECIs |
| `kanji_mode` | `AUTO` | `NEVER` keeps Japanese text as UTF-8 bytes |
| `fnc1` | none | `Fnc1()` for GS1 data, `Fnc1(indicator)` for an AIM format |
| `structured_append` | none | A `StructuredAppend` header, to make the code one part of a sequence by hand |
| `style` | `Style()` | A `Style`: a base and what to change in it |
| `svg` | `SvgOptions()` | `with_overlay`, `minify` and `assume_default_colors` |
| `image` | none | A `CenterImage` for the middle of the code |
| `max_image_size` | `1.0` | The widest the image may be, as a fraction of the code's width |
| `image_margin` | `0.05` | Clear space around the image, as a fraction of the code's width |

Open QR may uppercase the host of an HTTP or HTTPS URL if that makes the code smaller or increases error correction. To preserve the exact text, pass `auto_capitalize_domain=False`.

### Styles

A `Style` starts from a `base` (`StyleBase.ROUNDED`, the default, or `StyleBase.SQUARE`) and names only what it changes:

```python
# the default rounded style, with blue modules
blue = oqr.Style(modules=oqr.ShapeStyle(color="#1d4ed8"))
# a plain square code, with only the finders rounded
rounded_finders = oqr.Style(
    base=oqr.StyleBase.SQUARE,
    finder_outer=oqr.RotatingShapeStyle(
        top_left_radius=2.8, top_right_radius=2.8, bottom_right_radius=2.8, bottom_left_radius=2.8
    ),
)
qr = oqr.QrCode("hello", style=blue)
```

The parts are `finder_outer`, `finder_inner`, `alignment_outer`, `alignment_inner`, `alignment_center_outer`, `alignment_center_inner`, `modules` and `background`, each with a hex `color` and four corner radii in modules. The finder and alignment parts take a `RotatingShapeStyle`, which adds `rotate`. A style also has `modules_neighbor_style`, `background_padding` and `round_bottom_right`. Anything left out keeps the base's value.

### Segments

A list of `InputSegment` is encoded in the order given: `auto`, `numeric`, `alphanumeric`, `kanji` and `hanzi` take text, `byte` takes bytes and `eci` an assignment number.

```python
gs1 = oqr.QrCode(
    [oqr.InputSegment.numeric("0109506000134352"), oqr.InputSegment.auto("hello")],
    fnc1=oqr.Fnc1(),
)
```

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

`CenterImage.from_url` links an image instead of inlining it.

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
