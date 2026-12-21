"""QR code generator and scanner.

Generate a code and take it as an SVG, a PNG or a matrix of modules::

    qr = oqr.QrCode("https://example.com/menu")
    qr.save("menu.png")
    qr.svg, qr.png(), qr.matrix

Scan one from pixels, a NumPy array or a Pillow image::

    for code in oqr.Scanner().scan(image):
        print(code.text)
"""

from __future__ import annotations

import enum
import os
from collections.abc import Iterable, Iterator, Sequence
from dataclasses import dataclass, fields
from pathlib import Path
from typing import Any, Callable, Literal, NamedTuple, TypeVar, Union, overload

from . import _native

__all__ = [
    "BitMatrix",
    "CenterImage",
    "Corners",
    "Effort",
    "EncodedSegment",
    "ErrorCorrectionLevel",
    "Fnc1",
    "GenerateError",
    "InputSegment",
    "InvalidArgumentError",
    "KanjiMode",
    "ModelLoadError",
    "ModuleNeighborStyle",
    "ModuleRole",
    "OqrError",
    "Point",
    "QrCode",
    "QrCodeSequence",
    "RotatingShapeStyle",
    "ScanDetails",
    "ScanError",
    "ScannedCode",
    "ScannedSegment",
    "ScannedSequence",
    "Scanner",
    "SegmentMode",
    "Segmentation",
    "ShapeStyle",
    "StructuredAppend",
    "Style",
    "StyleBase",
    "SvgOptions",
]

T = TypeVar("T")
E = TypeVar("E", bound="_Choice")


class _Choice(str, enum.Enum):
    """An enum whose members equal their strings, so that callers can pass
    and compare either."""

    def __str__(self) -> str:
        return self.value


class ErrorCorrectionLevel(_Choice):
    """How much damage a code survives."""

    LOW = "low"
    """7% of the codewords can be restored."""
    MEDIUM = "medium"
    """15% of the codewords can be restored."""
    QUARTILE = "quartile"
    """25% of the codewords can be restored."""
    HIGH = "high"
    """30% of the codewords can be restored."""


class StyleBase(_Choice):
    """A ready-made style to start from."""

    ROUNDED = "rounded"
    """Rounded finders and modules on a rounded white background with a 1.5
    module quiet zone."""
    SQUARE = "square"
    """Black square modules on a white background with a 4 module quiet
    zone."""


class ModuleNeighborStyle(_Choice):
    """How modules that touch are drawn."""

    INDIVIDUAL = "individual"
    """Every module by itself."""
    COMBINED_CURVED = "combined-curved"
    """Touching modules as one shape whose inside corners are rounded too."""
    COMBINED_FLAT = "combined-flat"
    """Touching modules as one shape, rounded only on its outside corners."""


class Segmentation(_Choice):
    """How text is split into segments."""

    OPTIMAL = "optimal"
    """Mix modes so the text takes as few bits as possible."""
    UNIFORM = "uniform"
    """One segment, in the densest mode that holds every character."""


class KanjiMode(_Choice):
    """Whether text may use Kanji mode, which holds a kanji or kana in 13
    bits where UTF-8 bytes take 24."""

    AUTO = "auto"
    """Kanji mode wherever it makes the code smaller."""
    NEVER = "never"
    """Japanese text as UTF-8 bytes. The code is larger, but some readers get
    Kanji mode wrong."""


class SegmentMode(_Choice):
    """What a segment of a code's data holds."""

    NUMERIC = "numeric"
    ALPHANUMERIC = "alphanumeric"
    BYTE = "byte"
    KANJI = "kanji"
    HANZI = "hanzi"
    ECI = "eci"
    """The number of the character set of the byte segments after it."""
    FNC1 = "fnc1"
    """The marker of GS1 or AIM formatted data."""
    STRUCTURED_APPEND = "structured-append"
    """The position of the code in a message split over several codes."""


class Effort(_Choice):
    """How hard the scanner works on difficult, distorted or empty frames."""

    LOW = "low"
    """Fast mode for live camera feeds and high-throughput scanning."""
    MEDIUM = "medium"
    """Near-maximum accuracy, skipping the slowest passes on empty frames."""
    HIGH = "high"
    """Maximum recall with every recovery pass enabled."""


_ErrorCorrectionLevel = Union[ErrorCorrectionLevel, Literal["low", "medium", "quartile", "high"]]
_StyleBase = Union[StyleBase, Literal["rounded", "square"]]
_ModuleNeighborStyle = Union[
    ModuleNeighborStyle, Literal["individual", "combined-curved", "combined-flat"]
]
_Segmentation = Union[Segmentation, Literal["optimal", "uniform"]]
_KanjiMode = Union[KanjiMode, Literal["auto", "never"]]
_Effort = Union[Effort, Literal["low", "medium", "high"]]


class OqrError(Exception):
    """Base class of every error this package raises."""


class InvalidArgumentError(OqrError, ValueError):
    """An argument is out of range or malformed."""


class GenerateError(OqrError):
    """The message cannot be encoded, for example because it is too long."""


class ModelLoadError(OqrError):
    """The scanner's neural networks failed to load."""


class ScanError(OqrError):
    """The scanner could not process the image."""


_ERRORS: tuple[tuple[type, type[OqrError]], ...] = (
    (_native.OpenQrError.InvalidArgument, InvalidArgumentError),
    (_native.OpenQrError.Generate, GenerateError),
    (_native.OpenQrError.ModelLoad, ModelLoadError),
    (_native.OpenQrError.Scan, ScanError),
)


def _call(function: Callable[..., T], *args: Any) -> T:
    """Calls into the native library, raising this package's own errors."""
    try:
        return function(*args)
    except Exception as error:
        for native, own in _ERRORS:
            if isinstance(error, native):
                raise own(str(error)) from None
        # A number that does not fit the native type it goes in
        if isinstance(error, ValueError):
            raise InvalidArgumentError(str(error)) from None
        raise


def _native_choice(choices: type[E], value: E | str) -> Any:
    """The native member for a member of ``choices`` or its string."""
    try:
        choice = choices(value)
    except ValueError:
        known = ", ".join(repr(choice.value) for choice in choices)
        raise InvalidArgumentError(
            f"{value!r} is not a valid {choices.__name__}: use one of {known}"
        ) from None
    return getattr(getattr(_native, choices.__name__), choice.name)


@dataclass(frozen=True)
class BitMatrix:
    """The modules of a code, dark or light.

    Iterating gives the rows from top to bottom, each a list of ``bool``
    that is ``True`` for a dark module, so ``list(matrix)`` and
    ``numpy.array(list(matrix))`` both work.
    """

    size: int
    """Number of modules along one side."""
    packed_bits: bytes
    """One bit a module, row by row: module ``i`` is bit ``i % 8``, counted
    from the lowest, of byte ``i // 8``."""

    def is_dark(self, x: int, y: int) -> bool:
        """Whether the module in column ``x`` of row ``y`` is dark."""
        if not (0 <= x < self.size and 0 <= y < self.size):
            raise IndexError(f"module {x}, {y} is outside a {self.size} by {self.size} matrix")
        index = y * self.size + x
        return bool(self.packed_bits[index // 8] >> (index % 8) & 1)

    def __len__(self) -> int:
        return self.size

    def __iter__(self) -> Iterator[list[bool]]:
        for y in range(self.size):
            yield [self.is_dark(x, y) for x in range(self.size)]

    def __str__(self) -> str:
        return "\n".join("".join("██" if dark else "  " for dark in row) for row in self)


def _matrix(native: Any) -> BitMatrix:
    return BitMatrix(native.size, bytes(native.packed_bits))


def _is_pillow_image(image: Any) -> bool:
    return hasattr(image, "convert") and hasattr(image, "tobytes")


class _Pixels(NamedTuple):
    data: bytes
    width: int
    height: int
    channels: Literal[1, 4]
    """1 for grayscale, 4 for RGBA."""


def _read_pixels(image: Any) -> _Pixels:
    """The pixels of a Pillow image or a NumPy array."""
    if _is_pillow_image(image):
        if image.mode != "L":
            image = image.convert("RGBA")
        return _Pixels(image.tobytes(), *image.size, 1 if image.mode == "L" else 4)

    shape = getattr(image, "shape", None)
    if shape is None or not hasattr(image, "tobytes"):
        raise TypeError(f"cannot read a {type(image).__name__}: pass an image or an array")
    if str(image.dtype) != "uint8":
        raise InvalidArgumentError(f"the array must hold uint8 values, not {image.dtype}")
    if len(shape) == 3 and shape[2] == 3:
        import numpy

        opaque = numpy.full((shape[0], shape[1], 1), 255, dtype=numpy.uint8)
        image = numpy.concatenate((image, opaque), axis=2)
    elif not (len(shape) == 2 or (len(shape) == 3 and shape[2] == 4)):
        raise InvalidArgumentError(f"cannot read an array shaped {tuple(shape)}")
    return _Pixels(image.tobytes(), shape[1], shape[0], 1 if len(shape) == 2 else 4)


@dataclass(frozen=True)
class CenterImage:
    """An image for the middle of a code, such as a logo. Make one with
    ``from_image``, ``from_svg`` or ``from_url``.

    The modules it covers are left out, and it is drawn only as large as the
    code can take and still scan, so a higher error correction level leaves
    it more room. A small code at a low level may have no room at all: the
    image is then left out.

    ``max_size`` is the widest the image may be, 0 to 1, and ``margin`` the
    clear space on every side of it, 0 to 0.5, both as a fraction of the
    code's width without its padding.
    """

    _source: Any
    max_size: float = 1.0
    margin: float = 0.05

    @classmethod
    def from_image(
        cls, image: Any, *, max_size: float = 1.0, margin: float = 0.05
    ) -> CenterImage:
        """A Pillow image, or a NumPy ``uint8`` array in the shapes
        ``Scanner.scan`` takes. Its transparent pixels hide no modules."""
        data, width, height, channels = _read_pixels(image)
        if channels == 1:
            rgba = bytearray(b"\xff" * (4 * len(data)))
            rgba[0::4] = rgba[1::4] = rgba[2::4] = data
            data = bytes(rgba)
        return cls(_native.ImageSource.RGBA(data, width, height), max_size, margin)

    @classmethod
    def from_svg(
        cls,
        svg: str,
        *,
        alpha: bytes | None = None,
        width: int | None = None,
        height: int | None = None,
        max_size: float = 1.0,
        margin: float = 0.05,
    ) -> CenterImage:
        """An image given as SVG markup, which is copied into the code.

        It is rendered once to learn which modules its opaque parts hide.
        Text is drawn in the system's fonts. A viewer may show the code in
        other fonts, so convert text to paths, or pass the
        ``alpha`` channel of the image at ``width`` by ``height`` pixels
        yourself, one byte a pixel.
        """
        channel = None
        if alpha is not None:
            if width is None or height is None:
                raise InvalidArgumentError("an alpha channel needs its width and height")
            channel = _native.AlphaChannel(alpha=bytes(alpha), width=width, height=height)
        return cls(_native.ImageSource.SVG(svg, channel), max_size, margin)

    @classmethod
    def from_url(
        cls,
        url: str,
        width: int,
        height: int,
        *,
        alpha: bytes | None = None,
        max_size: float = 1.0,
        margin: float = 0.05,
    ) -> CenterImage:
        """An image the code's SVG links to, ``width`` by ``height`` pixels.
        Without ``alpha``, one byte a pixel, the whole rectangle hides the
        modules under it. A PNG of the code leaves the image out unless it is
        a data URL."""
        alpha = None if alpha is None else bytes(alpha)
        return cls(_native.ImageSource.URL(url, width, height, alpha), max_size, margin)


class InputSegment:
    """One hand-picked stretch of a message. A list of them is encoded in
    the order given."""

    def __init__(self, native: Any) -> None:
        self._native = native

    @classmethod
    def auto(cls, text: str) -> InputSegment:
        """Text, split over the modes that make it smallest."""
        return cls(_native.InputSegment.AUTO(text))

    @classmethod
    def numeric(cls, text: str) -> InputSegment:
        """The digits 0 to 9."""
        return cls(_native.InputSegment.NUMERIC(text))

    @classmethod
    def alphanumeric(cls, text: str) -> InputSegment:
        """Digits, upper case letters, space and ``$%*+-./:``."""
        return cls(_native.InputSegment.ALPHANUMERIC(text))

    @classmethod
    def kanji(cls, text: str) -> InputSegment:
        """Characters of JIS X 0208, which is most Japanese text."""
        return cls(_native.InputSegment.KANJI(text))

    @classmethod
    def hanzi(cls, text: str) -> InputSegment:
        """Characters of GB2312, which is most simplified Chinese text. The
        mode is a Chinese national extension (GB/T 18284), not part of the
        QR standard, and most readers outside China cannot read it."""
        return cls(_native.InputSegment.HANZI(text))

    @classmethod
    def byte(cls, data: bytes) -> InputSegment:
        """Bytes as they are. Readers take them as UTF-8 when they are valid
        UTF-8, unless an ``eci`` segment before them says otherwise."""
        return cls(_native.InputSegment.BYTE(bytes(data)))

    @classmethod
    def eci(cls, assignment_number: int) -> InputSegment:
        """An Extended Channel Interpretation assignment number, 0 to
        999999, naming the character set of the ``byte`` segments after it:
        26 for UTF-8, 3 for ISO-8859-1, 20 for Shift JIS."""
        return cls(_native.InputSegment.ECI(assignment_number))


@dataclass(frozen=True)
class ShapeStyle:
    """What to change in how one part of a code is drawn. A field left as
    ``None`` keeps the value of the base style."""

    color: str | None = None
    """A hex color: ``#rgb``, ``#rrggbb`` or ``#rrggbbaa``."""
    radius: float | None = None
    """The radius of every corner without one of its own, in modules."""
    top_left_radius: float | None = None
    top_right_radius: float | None = None
    bottom_right_radius: float | None = None
    bottom_left_radius: float | None = None


@dataclass(frozen=True)
class RotatingShapeStyle(ShapeStyle):
    """A ``ShapeStyle`` for the finders and the alignment patterns."""

    rotate: bool | None = None
    """Turn the shape with the corner of the code it is in, so that the same
    corner of every finder points outward."""


@dataclass(frozen=True)
class Style:
    """How each part of a code is drawn: a base style and what to change in
    it."""

    base: _StyleBase = StyleBase.ROUNDED
    finder_outer: RotatingShapeStyle | None = None
    """The outer ring of the three finders."""
    finder_inner: RotatingShapeStyle | None = None
    """The dot in the middle of the three finders."""
    alignment_outer: RotatingShapeStyle | None = None
    """The outer ring of the alignment patterns."""
    alignment_inner: RotatingShapeStyle | None = None
    """The dot in the middle of the alignment patterns."""
    alignment_center_outer: ShapeStyle | None = None
    """The outer ring of the alignment pattern in the middle of the code."""
    alignment_center_inner: ShapeStyle | None = None
    """The dot of the alignment pattern in the middle of the code."""
    modules: ShapeStyle | None = None
    modules_neighbor_style: _ModuleNeighborStyle | None = None
    """How modules that touch are drawn."""
    background: ShapeStyle | None = None
    background_padding: float | None = None
    """Modules of background around the code."""
    round_bottom_right: bool | None = None
    """Leave out the modules of the bottom right corner that a rounded
    finder would have left out had there been one."""


@dataclass(frozen=True)
class SvgOptions:
    """How the SVG is written."""

    with_overlay: bool = False
    """Add a transparent overlay that names every part of the code."""
    minify: bool = False
    assume_default_colors: bool = False
    """Leave out the fill and stroke of shapes drawn in the SVG defaults,
    black fill and no stroke."""


def _native_record(record: Any, **converted: Any) -> Any:
    """The native record of the same name and fields as a dataclass here,
    with the ``converted`` fields in place of its own."""
    values = {field.name: getattr(record, field.name) for field in fields(record)}
    return getattr(_native, type(record).__name__)(**{**values, **converted})


def _native_style(style: Style | _StyleBase) -> Any:
    if not isinstance(style, Style):
        style = Style(base=style)
    converted: dict[str, Any] = {"base": _native_choice(StyleBase, style.base)}
    if style.modules_neighbor_style is not None:
        converted["modules_neighbor_style"] = _native_choice(
            ModuleNeighborStyle, style.modules_neighbor_style
        )
    for field in fields(style):
        part = getattr(style, field.name)
        if isinstance(part, ShapeStyle):
            converted[field.name] = _native.ShapeStyle(
                color=part.color,
                radius=part.radius,
                top_left_radius=part.top_left_radius,
                top_right_radius=part.top_right_radius,
                bottom_right_radius=part.bottom_right_radius,
                bottom_left_radius=part.bottom_left_radius,
                rotate=part.rotate if isinstance(part, RotatingShapeStyle) else None,
            )
    return _native_record(style, **converted)


def _native_options(
    *,
    min_error_correction_level: _ErrorCorrectionLevel,
    segmentation: _Segmentation,
    kanji_mode: _KanjiMode,
    fnc1: Fnc1 | None,
    structured_append: StructuredAppend | None,
    style: Style | _StyleBase,
    svg: SvgOptions,
    image: Any,
    **unchanged: Any,
) -> Any:
    if fnc1 is not None:
        indicator = fnc1.application_indicator
        fnc1 = _native.Fnc1.GS1() if indicator is None else _native.Fnc1.AIM(indicator)
    if image is not None:
        if not isinstance(image, CenterImage):
            image = CenterImage.from_image(image)
        image = _native.CenterImage(
            source=image._source, max_size=image.max_size, margin=image.margin
        )
    return _native.QrOptions(
        min_error_correction_level=_native_choice(
            ErrorCorrectionLevel, min_error_correction_level
        ),
        segmentation=_native_choice(Segmentation, segmentation),
        kanji_mode=_native_choice(KanjiMode, kanji_mode),
        fnc1=fnc1,
        structured_append=structured_append and _native_record(structured_append),
        style=_native_style(style),
        svg=_native_record(svg),
        image=image,
        **unchanged,
    )


def _native_data(data: str | bytes | Iterable[InputSegment]) -> Any:
    if isinstance(data, str):
        return _native.QrData.TEXT(data)
    if isinstance(data, (bytes, bytearray, memoryview)):
        return _native.QrData.BYTES(bytes(data))
    return _native.QrData.SEGMENTS([segment._native for segment in data])


@dataclass(frozen=True)
class EncodedSegment:
    """One segment a message was encoded as."""

    mode: SegmentMode
    text: str
    """The text of a data segment, the assignment number of an ECI, the
    application indicator of an AIM FNC1, or the position of a structured
    append code, such as ``1/3``."""
    bit_count: int
    """The bits the segment takes, with its mode indicator and character
    count."""


class QrCode:
    """One generated QR code.

    ``data`` is text, ``bytes`` to encode as they are, or a list of
    ``InputSegment``. Take the result as ``svg``, ``png()`` or ``matrix``, or
    write it to a file with ``save``. A notebook draws it by itself.
    """

    def __init__(
        self,
        data: str | bytes | Iterable[InputSegment],
        *,
        min_error_correction_level: _ErrorCorrectionLevel = "low",
        auto_upgrade_error_correction_level: bool = True,
        min_version: int = 1,
        mask_pattern: int | None = None,
        auto_capitalize_domain: bool = True,
        segmentation: _Segmentation = "optimal",
        auto_eci: bool = False,
        kanji_mode: _KanjiMode = "auto",
        fnc1: Fnc1 | None = None,
        structured_append: StructuredAppend | None = None,
        style: Style | _StyleBase = "rounded",
        svg: SvgOptions = SvgOptions(),
        image: CenterImage | Any | None = None,
    ) -> None:
        options = _native_options(
            min_error_correction_level=min_error_correction_level,
            auto_upgrade_error_correction_level=auto_upgrade_error_correction_level,
            min_version=min_version,
            mask_pattern=mask_pattern,
            auto_capitalize_domain=auto_capitalize_domain,
            segmentation=segmentation,
            auto_eci=auto_eci,
            kanji_mode=kanji_mode,
            fnc1=fnc1,
            structured_append=structured_append,
            style=style,
            svg=svg,
            image=image,
        )
        self._native = _call(_native.generate_qr_code, _native_data(data), options)

    @classmethod
    def _wrap(cls, native: Any) -> QrCode:
        qr_code = cls.__new__(cls)
        qr_code._native = native
        return qr_code

    @property
    def svg(self) -> str:
        """The code as an SVG document in which one module is one unit."""
        return self._native.svg

    @property
    def svg_size(self) -> float:
        """Width and height of the SVG in its own units, where a module is
        1."""
        return self._native.svg_size

    def png(self, size: int = 512) -> bytes:
        """The code as a PNG of ``size`` by ``size`` pixels, 1 to 16384."""
        return _call(_native.svg_to_png, self.svg, size)

    def save(self, path: str | os.PathLike[str], *, size: int = 512) -> None:
        """Writes the code to a ``.png`` file of ``size`` by ``size`` pixels,
        or to an ``.svg`` file."""
        path = Path(path)
        suffix = path.suffix.lower()
        if suffix == ".svg":
            path.write_text(self.svg, encoding="utf-8")
        elif suffix == ".png":
            path.write_bytes(self.png(size))
        else:
            raise InvalidArgumentError(f"cannot save a code as {path.name!r}: use .png or .svg")

    def _repr_svg_(self) -> str:
        return self.svg

    @property
    def matrix(self) -> BitMatrix:
        """The code as plain modules, without the styling, the padding or
        the image."""
        return _matrix(self._native.matrix)

    @property
    def version(self) -> int:
        """The symbol version, 1 to 40."""
        return self._native.version

    @property
    def error_correction_level(self) -> ErrorCorrectionLevel:
        """The level the code ended up with, which is higher than the one
        asked for when the version had room to spare."""
        return ErrorCorrectionLevel[self._native.error_correction_level.name]

    @property
    def mask_pattern(self) -> int:
        """The mask pattern, 0 to 7."""
        return self._native.mask_pattern

    @property
    def segments(self) -> tuple[EncodedSegment, ...]:
        """The segments the message was encoded as, in order."""
        return tuple(
            EncodedSegment(SegmentMode[segment.mode.name], segment.text, segment.bit_count)
            for segment in self._native.segments
        )

    def __repr__(self) -> str:
        level = self.error_correction_level.value
        return f"QrCode(version={self.version}, error_correction_level={level!r})"


class QrCodeSequence(Sequence[QrCode]):
    """One message spread over ``count`` QR codes (1 to 16) of the same
    version with Structured Append.

    It is a sequence of ``QrCode``, in the order scanners put the message
    back together. Text is only cut between characters.
    """

    def __init__(
        self,
        data: str | bytes | Iterable[InputSegment],
        count: int,
        *,
        min_error_correction_level: _ErrorCorrectionLevel = "low",
        auto_upgrade_error_correction_level: bool = True,
        min_version: int = 1,
        mask_pattern: int | None = None,
        auto_capitalize_domain: bool = True,
        segmentation: _Segmentation = "optimal",
        auto_eci: bool = False,
        kanji_mode: _KanjiMode = "auto",
        fnc1: Fnc1 | None = None,
        style: Style | _StyleBase = "rounded",
        svg: SvgOptions = SvgOptions(),
        image: CenterImage | Any | None = None,
    ) -> None:
        options = _native_options(
            min_error_correction_level=min_error_correction_level,
            auto_upgrade_error_correction_level=auto_upgrade_error_correction_level,
            min_version=min_version,
            mask_pattern=mask_pattern,
            auto_capitalize_domain=auto_capitalize_domain,
            segmentation=segmentation,
            auto_eci=auto_eci,
            kanji_mode=kanji_mode,
            fnc1=fnc1,
            structured_append=None,
            style=style,
            svg=svg,
            image=image,
        )
        native = _call(_native.generate_qr_code_sequence, _native_data(data), count, options)
        self._codes = tuple(QrCode._wrap(code) for code in native.codes)
        self._parity: int = native.parity

    @property
    def parity(self) -> int:
        """The byte every code carries to identify the message: every byte
        of it XORed together."""
        return self._parity

    @overload
    def __getitem__(self, index: int) -> QrCode: ...
    @overload
    def __getitem__(self, index: slice) -> tuple[QrCode, ...]: ...
    def __getitem__(self, index: int | slice) -> QrCode | tuple[QrCode, ...]:
        return self._codes[index]

    def __len__(self) -> int:
        return len(self._codes)


class Point(NamedTuple):
    """A position in the scanned image, in pixels from its top left corner."""

    x: float
    y: float


class Corners(NamedTuple):
    """The corners of a code in the scanned image, as the code itself is
    oriented."""

    top_left: Point
    top_right: Point
    bottom_right: Point
    bottom_left: Point


@dataclass(frozen=True)
class StructuredAppend:
    """Where a code sits in a message split over several codes."""

    index: int
    """Position of this code in the sequence, starting at 0."""
    total: int
    """How many codes the sequence has, 1 to 16."""
    parity: int
    """Every byte of the whole message XORed together."""


@dataclass(frozen=True)
class Fnc1:
    """The FNC1 marker of a code whose message follows an industry format."""

    application_indicator: int | None = None
    """``None`` for GS1 data. Otherwise the indicator of an AIM format: 0 to
    99 for a two digit number, or 100 plus the ASCII code of a letter."""

    @property
    def is_gs1(self) -> bool:
        return self.application_indicator is None


@dataclass(frozen=True)
class ScannedSegment:
    """One stretch of a scanned code's data bit stream, from its mode
    indicator to its last bit."""

    mode: SegmentMode
    text: str
    """The text of a data segment or the charset name of an ECI."""
    start_bit: int
    end_bit: int
    eci: int | None
    """The assignment number of an ECI segment."""
    application_indicator: int | None
    """The application indicator of an FNC1 in second position."""


class ModuleRole(enum.Enum):
    """What a module of a code is for."""

    FINDER = 1
    TIMING = 2
    ALIGNMENT = 3
    FORMAT = 4
    VERSION = 5
    DARK_MODULE = 6
    TERMINATOR = 7
    PADDING = 8
    ERROR_CORRECTION = 9
    REMAINDER = 10
    SEGMENT = 1000
    """Data of a segment: ``ScanDetails.segment_at`` says which."""


@dataclass(frozen=True)
class ScanDetails:
    """What ``details=True`` adds to a scanned code."""

    segments: tuple[ScannedSegment, ...]
    """The stretches of the data bit stream, in order."""
    matrix: BitMatrix
    """The modules as they were sampled from the image."""
    _roles: tuple[int, ...]

    def _role(self, x: int, y: int) -> int:
        if not (0 <= x < self.matrix.size and 0 <= y < self.matrix.size):
            size = self.matrix.size
            raise IndexError(f"module {x}, {y} is outside a {size} by {size} matrix")
        return self._roles[y * self.matrix.size + x]

    def role_at(self, x: int, y: int) -> ModuleRole:
        """What the module in column ``x`` of row ``y`` is for."""
        return ModuleRole(min(self._role(x, y), ModuleRole.SEGMENT.value))

    def segment_at(self, x: int, y: int) -> ScannedSegment | None:
        """The segment whose data the module holds, if it holds any."""
        index = self._role(x, y) - ModuleRole.SEGMENT.value
        return self.segments[index] if index >= 0 else None


@dataclass(frozen=True)
class ScannedCode:
    """One QR code found in an image."""

    text: str
    """The message as text. Shift JIS, GB18030 and other charsets are
    converted."""
    bytes: bytes
    """The message as the bytes the code holds, before any conversion."""
    corners: Corners
    version: int
    mask_pattern: int
    error_correction_level: ErrorCorrectionLevel
    structured_append: StructuredAppend | None = None
    """Set when the code is one part of a message split over several codes."""
    fnc1: Fnc1 | None = None
    """Set when the code marks its message as GS1 or AIM formatted data."""
    details: ScanDetails | None = None
    """The segments and sampled modules, when the scan asked for details."""


def _scanned(native: Any) -> ScannedCode:
    part, fnc1, details = native.structured_append, native.fnc1, native.details
    corners = native.corners
    return ScannedCode(
        text=native.text,
        bytes=native.bytes,
        corners=Corners(
            *(
                Point(corner.x, corner.y)
                for corner in (
                    corners.top_left,
                    corners.top_right,
                    corners.bottom_right,
                    corners.bottom_left,
                )
            )
        ),
        version=native.version,
        mask_pattern=native.mask_pattern,
        error_correction_level=ErrorCorrectionLevel[native.error_correction_level.name],
        structured_append=part and StructuredAppend(part.index, part.total, part.parity),
        fnc1=fnc1 and Fnc1(fnc1.application_indicator if fnc1.is_aim() else None),
        details=details
        and ScanDetails(
            segments=tuple(
                ScannedSegment(
                    SegmentMode[segment.mode.name],
                    segment.text,
                    segment.start_bit,
                    segment.end_bit,
                    segment.eci,
                    segment.application_indicator,
                )
                for segment in details.segments
            ),
            matrix=_matrix(details.matrix),
            _roles=tuple(details.roles),
        ),
    )


class ScannedSequence:
    """Collects the scanned codes of one message that was split over several
    codes, in any order and from any number of scans, and joins them once
    every part has been seen::

        sequence = oqr.ScannedSequence()
        for frame in frames:
            for code in scanner.scan(frame):
                sequence.add(code)
            if sequence.is_complete:
                print(sequence.text)
                break
    """

    def __init__(self, codes: Iterable[ScannedCode] = ()) -> None:
        self._parity = 0
        self._parts: list[ScannedCode | None] = []
        for code in codes:
            self.add(code)

    def add(self, code: ScannedCode) -> bool:
        """Takes one scanned code and returns whether it is a part of this
        message.

        That is ``False`` for a code that is not part of a split message, and
        for a part of another message than the one the first part belonged
        to. A part that was already added is kept as it was.
        """
        header = code.structured_append
        if header is None or not 0 <= header.index < header.total:
            return False
        if not self._parts:
            self._parity = header.parity
            self._parts = [None] * header.total
        elif (len(self._parts), self._parity) != (header.total, header.parity):
            return False
        if self._parts[header.index] is None:
            self._parts[header.index] = code
        return True

    @property
    def total(self) -> int | None:
        """How many codes the message was split over, once a part has
        arrived."""
        return len(self._parts) or None

    @property
    def parity(self) -> int | None:
        """The byte every part carries to identify the message, once a part
        has arrived."""
        return self._parity if self._parts else None

    @property
    def missing(self) -> tuple[int, ...]:
        """The positions, starting at 0, of the parts still to be scanned."""
        return tuple(index for index, part in enumerate(self._parts) if part is None)

    @property
    def is_complete(self) -> bool:
        """Whether every part has arrived."""
        return self._complete() is not None

    @property
    def text(self) -> str | None:
        """The whole message as text, once every part has arrived."""
        parts = self._complete()
        return None if parts is None else "".join(part.text for part in parts)

    @property
    def bytes(self) -> bytes | None:
        """The whole message as the bytes the codes hold, once every part has
        arrived."""
        parts = self._complete()
        return None if parts is None else b"".join(part.bytes for part in parts)

    def clear(self) -> None:
        """Forgets every part, to collect another message."""
        self._parts = []

    def _complete(self) -> list[ScannedCode] | None:
        parts = [part for part in self._parts if part is not None]
        return parts if parts and len(parts) == len(self._parts) else None

    def __repr__(self) -> str:
        return f"ScannedSequence(total={self.total}, missing={self.missing})"


class Scanner:
    """Finds and reads the QR codes in images.

    Loading the networks takes a moment, so make one scanner and reuse it.
    It can be shared between threads.
    """

    def __init__(self) -> None:
        self._native = _call(_native.Scanner)

    def scan(
        self, image: Any, *, effort: _Effort = "high", details: bool = False
    ) -> list[ScannedCode]:
        """Scans a Pillow image or a NumPy ``uint8`` array shaped
        ``(height, width)`` for grayscale, ``(height, width, 3)`` for RGB or
        ``(height, width, 4)`` for RGBA.

        OpenCV gives its arrays in BGR order, so convert them first with
        ``cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)``.
        """
        data, width, height, channels = _read_pixels(image)
        scan = self.scan_gray if channels == 1 else self.scan_rgba
        return scan(data, width, height, effort=effort, details=details)

    def scan_rgba(
        self,
        pixels: bytes | bytearray | memoryview,
        width: int,
        height: int,
        *,
        effort: _Effort = "high",
        details: bool = False,
    ) -> list[ScannedCode]:
        """Scans pixels of 4 bytes each: red, green, blue, then alpha, which
        is ignored. Rows are packed one after another."""
        options = _native.ScanOptions(effort=_native_choice(Effort, effort), details=details)
        codes = _call(self._native.scan_rgba, bytes(pixels), width, height, options)
        return [_scanned(code) for code in codes]

    def scan_gray(
        self,
        pixels: bytes | bytearray | memoryview,
        width: int,
        height: int,
        *,
        row_stride: int | None = None,
        effort: _Effort = "high",
        details: bool = False,
    ) -> list[ScannedCode]:
        """Scans pixels of 1 byte each. Each row starts ``row_stride`` bytes
        after the one before it, which is ``width`` unless rows are padded."""
        options = _native.ScanOptions(effort=_native_choice(Effort, effort), details=details)
        stride = width if row_stride is None else row_stride
        codes = _call(self._native.scan_gray, bytes(pixels), width, height, stride, options)
        return [_scanned(code) for code in codes]
