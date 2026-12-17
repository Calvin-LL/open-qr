from __future__ import annotations

import struct
import zlib
from pathlib import Path

import pytest

import oqr


def decode_rgba_png(png: bytes) -> tuple[bytes, int, int]:
    """Decodes an 8 bit RGBA PNG without interlacing into packed pixels."""
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    offset = 8
    compressed = b""
    width = height = 0
    while offset < len(png):
        (length,) = struct.unpack(">I", png[offset : offset + 4])
        kind = png[offset + 4 : offset + 8]
        body = png[offset + 8 : offset + 8 + length]
        offset += 12 + length
        if kind == b"IHDR":
            width, height, depth, color_type, _, _, interlace = struct.unpack(
                ">IIBBBBB", body
            )
            assert (depth, color_type, interlace) == (8, 6, 0)
        elif kind == b"IDAT":
            compressed += body

    raw = zlib.decompress(compressed)
    stride = width * 4
    pixels = bytearray()
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        filter_type = raw[start]
        row = bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            left = row[i - 4] if i >= 4 else 0
            up = previous[i]
            up_left = previous[i - 4] if i >= 4 else 0
            if filter_type == 1:
                row[i] = (row[i] + left) & 0xFF
            elif filter_type == 2:
                row[i] = (row[i] + up) & 0xFF
            elif filter_type == 3:
                row[i] = (row[i] + (left + up) // 2) & 0xFF
            elif filter_type == 4:
                estimate = left + up - up_left
                distances = (abs(estimate - left), abs(estimate - up), abs(estimate - up_left))
                nearest = (left, up, up_left)[distances.index(min(distances))]
                row[i] = (row[i] + nearest) & 0xFF
        pixels += row
        previous = row
    return bytes(pixels), width, height


@pytest.fixture(scope="module")
def scanner() -> oqr.Scanner:
    return oqr.Scanner()


def test_defaults() -> None:
    qr_code = oqr.QrCode("hi")
    assert qr_code.svg.startswith("<svg")
    assert qr_code.version == 1
    assert qr_code.matrix.size == 21
    assert 0 <= qr_code.mask_pattern < 8
    assert repr(qr_code).startswith("QrCode(version=1, ")


def test_matrix(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode("hello from a matrix")
    matrix = qr_code.matrix
    size = 17 + 4 * qr_code.version
    assert len(matrix) == matrix.size == size
    rows = list(matrix)
    assert [len(row) for row in rows] == [size] * size
    # A corner of a finder, and the ring of light modules inside it
    assert matrix.is_dark(0, 0) and not matrix.is_dark(1, 1)
    assert rows[0][:7] == [True] * 7
    assert str(matrix).count("\n") == size - 1
    with pytest.raises(IndexError):
        matrix.is_dark(size, 0)

    # Drawn at 8 pixels a module with a 4 module quiet zone, it scans
    scale, quiet = 8, 4
    side = (matrix.size + 2 * quiet) * scale
    gray = bytearray(b"\xff" * (side * side))
    for y, row in enumerate(rows):
        for x, dark in enumerate(row):
            if dark:
                for line in range(scale):
                    start = ((y + quiet) * scale + line) * side + (x + quiet) * scale
                    gray[start : start + scale] = bytes(scale)
    assert scanner.scan_gray(gray, side, side)[0].text == "hello from a matrix"


def test_text_round_trips_through_rgba(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode("hello from python")
    pixels, width, height = decode_rgba_png(qr_code.png(400))
    assert (width, height) == (400, 400)

    codes = scanner.scan_rgba(pixels, width, height)
    assert len(codes) == 1
    code = codes[0]
    assert code.text == "hello from python"
    assert code.bytes == b"hello from python"
    corners = code.corners
    assert 0 < corners.top_left.x < corners.top_right.x < width
    assert 0 < corners.top_right.y < corners.bottom_right.y < height
    assert corners == (corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left)
    assert code.version == qr_code.version
    assert code.mask_pattern == qr_code.mask_pattern
    assert code.error_correction_level == qr_code.error_correction_level
    assert code.structured_append is None
    assert code.fnc1 is None
    assert code.details is None


def test_options(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode(
        "https://example.com/menu",
        min_error_correction_level="high",
        auto_upgrade_error_correction_level=False,
        min_version=5,
        mask_pattern=3,
        auto_capitalize_domain=False,
        style=oqr.Style(background_padding=4),
    )
    assert qr_code.version == 5
    assert qr_code.error_correction_level is oqr.ErrorCorrectionLevel.HIGH
    assert qr_code.error_correction_level == "high"
    assert qr_code.mask_pattern == 3

    pixels, width, height = decode_rgba_png(qr_code.png(600))
    assert scanner.scan_rgba(pixels, width, height)[0].text == "https://example.com/menu"
    for effort in (*oqr.Effort, "low"):
        codes = scanner.scan_rgba(pixels, width, height, effort=effort)
        assert codes[0].text == "https://example.com/menu"


def test_bytes_round_trip_through_strided_gray(scanner: oqr.Scanner) -> None:
    message = bytes([0x00, 0xFF, 0x80, 0x7F])
    pixels, width, height = decode_rgba_png(oqr.QrCode(message).png(300))
    row_stride = width + 20
    gray = bytearray()
    for y in range(height):
        gray += pixels[y * width * 4 : (y + 1) * width * 4 : 4]
        gray += bytes(row_stride - width)

    codes = scanner.scan_gray(gray, width, height, row_stride=row_stride)
    assert codes[0].bytes == message


def test_scans_arrays_and_images(scanner: oqr.Scanner) -> None:
    numpy = pytest.importorskip("numpy")
    pixels, width, height = decode_rgba_png(oqr.QrCode("hello arrays").png(300))
    rgba = numpy.frombuffer(pixels, dtype=numpy.uint8).reshape(height, width, 4)
    for array in (rgba, rgba[:, :, :3], rgba[:, :, 0]):
        assert scanner.scan(array)[0].text == "hello arrays"
    with pytest.raises(ValueError):
        scanner.scan(rgba.astype(numpy.float32))
    with pytest.raises(TypeError):
        scanner.scan("menu.png")

    pillow = pytest.importorskip("PIL.Image")
    image = pillow.frombytes("RGBA", (width, height), pixels)
    for mode in ("RGBA", "RGB", "L"):
        assert scanner.scan(image.convert(mode))[0].text == "hello arrays"


def test_every_option() -> None:
    blue = oqr.Style(
        base=oqr.StyleBase.SQUARE,
        background_padding=2,
        modules=oqr.ShapeStyle(color="#1d4ed8", top_left_radius=0.5),
        finder_outer=oqr.RotatingShapeStyle(top_left_radius=2, rotate=True),
        modules_neighbor_style=oqr.ModuleNeighborStyle.COMBINED_CURVED,
    )
    qr_code = oqr.QrCode(
        [oqr.InputSegment.numeric("0123456789"), oqr.InputSegment.byte(b"hi")],
        min_error_correction_level=oqr.ErrorCorrectionLevel.QUARTILE,
        auto_upgrade_error_correction_level=False,
        style=blue,
    )
    assert qr_code.error_correction_level == oqr.ErrorCorrectionLevel.QUARTILE
    assert [segment.mode for segment in qr_code.segments] == [
        oqr.SegmentMode.NUMERIC,
        oqr.SegmentMode.BYTE,
    ]
    assert qr_code.svg_size == 21 + 2 * 2
    assert "1d4ed8" in qr_code.svg

    part = oqr.QrCode("hello", structured_append=oqr.StructuredAppend(1, 3, 9))
    assert part.segments[0].mode == oqr.SegmentMode.STRUCTURED_APPEND
    uniform = oqr.QrCode("0123456789 hello", segmentation=oqr.Segmentation.UNIFORM)
    assert len(uniform.segments) == 1
    korean = "안녕하세요세계서울부산대구인천광주대전울산"
    eci = oqr.QrCode(korean, auto_eci=True)
    assert eci.segments[0].mode == oqr.SegmentMode.ECI
    assert eci.version < oqr.QrCode(korean).version
    kana = "\u30b3\u30f3\u30cb\u30c1\u30cf"
    modes = [segment.mode for segment in oqr.QrCode(kana).segments]
    assert modes == [oqr.SegmentMode.KANJI]
    never = oqr.QrCode(kana, kanji_mode=oqr.KanjiMode.NEVER)
    assert never.segments[0].mode == oqr.SegmentMode.BYTE
    overlaid = oqr.QrCode("hello", svg=oqr.SvgOptions(with_overlay=True))
    assert len(overlaid.svg) > len(oqr.QrCode("hello").svg)

    square = oqr.QrCode("hello", style="square").svg
    assert square == oqr.QrCode("hello", style=oqr.Style(base="square")).svg
    assert square != oqr.QrCode("hello").svg
    joined = oqr.QrCode("hello", style=oqr.Style(modules_neighbor_style="combined-flat"))
    assert joined.svg != oqr.QrCode("hello").svg

    def rounded(**radii: float) -> str:
        return oqr.QrCode("hello", style=oqr.Style(modules=oqr.ShapeStyle(**radii))).svg

    corners = ("top_left", "top_right", "bottom_right", "bottom_left")
    assert rounded(radius=0.3) == rounded(**{f"{corner}_radius": 0.3 for corner in corners})
    assert rounded(radius=0.3, top_left_radius=0) != rounded(radius=0.3)

    with pytest.raises(oqr.InvalidArgumentError):
        oqr.QrCode("hello", style=oqr.Style(modules=oqr.ShapeStyle(color="blue")))
    with pytest.raises(ValueError, match="'wavy' is not a valid StyleBase: use one of 'rounded'"):
        oqr.QrCode("hello", style="wavy")  # type: ignore[arg-type]


def test_files(tmp_path: Path) -> None:
    qr_code = oqr.QrCode("hello")
    qr_code.save(tmp_path / "code.png")
    assert (tmp_path / "code.png").read_bytes() == qr_code.png() == qr_code.png(512)
    qr_code.save(str(tmp_path / "small.PNG"), size=64)
    assert decode_rgba_png((tmp_path / "small.PNG").read_bytes())[1:] == (64, 64)
    qr_code.save(tmp_path / "code.svg")
    assert (tmp_path / "code.svg").read_text("utf-8") == qr_code.svg == qr_code._repr_svg_()
    with pytest.raises(ValueError):
        qr_code.save(tmp_path / "code.jpg")
    for size in (-1, 0, 16385, 2**40):
        with pytest.raises(oqr.InvalidArgumentError):
            qr_code.png(size)


def test_sequence_round_trips(scanner: oqr.Scanner) -> None:
    message = "A message long enough to be worth splitting over several QR codes. " * 4
    sequence = oqr.QrCodeSequence(message, 3)
    assert len(sequence) == 3

    codes = []
    for index, qr_code in enumerate(sequence):
        assert qr_code.version == sequence[0].version
        pixels, width, height = decode_rgba_png(qr_code.png(500))
        code = scanner.scan_rgba(pixels, width, height)[0]
        assert code.structured_append == oqr.StructuredAppend(index, 3, sequence.parity)
        codes.append(code)

    # The parts join whatever order they are scanned in
    scanned = oqr.ScannedSequence()
    assert (scanned.total, scanned.text, scanned.is_complete) == (None, None, False)
    assert scanned.add(codes[2])
    assert (scanned.total, scanned.parity) == (3, sequence.parity)
    assert scanned.missing == (0, 1)
    assert scanned.add(codes[0]) and scanned.add(codes[0])
    assert scanned.text is None and scanned.bytes is None
    assert scanned.add(codes[1])
    assert scanned.is_complete and scanned.missing == ()
    assert scanned.text == message
    assert scanned.bytes == message.encode()
    assert oqr.ScannedSequence(codes).text == message

    # Codes that are not parts of this message are refused
    other = oqr.QrCodeSequence("another message, also split in three", 3)[0]
    pixels, width, height = decode_rgba_png(other.png(500))
    assert not scanned.add(scanner.scan_rgba(pixels, width, height)[0])
    pixels, width, height = decode_rgba_png(oqr.QrCode("on its own").png(300))
    assert not scanned.add(scanner.scan_rgba(pixels, width, height)[0])
    assert scanned.text == message
    scanned.clear()
    assert scanned.total is None

    assert len(oqr.QrCodeSequence(bytes(40), 2)) == 2
    assert len(oqr.QrCodeSequence([oqr.InputSegment.auto("hello there")], 2)) == 2
    with pytest.raises(ValueError):
        oqr.QrCodeSequence("hello", 17)
    with pytest.raises(oqr.GenerateError):
        oqr.QrCodeSequence("hello", 6)


def test_segments() -> None:
    qr_code = oqr.QrCode("0123456789012345 hello")
    assert [segment.mode for segment in qr_code.segments] == [
        oqr.SegmentMode.NUMERIC,
        oqr.SegmentMode.BYTE,
    ]
    assert qr_code.segments[0] == oqr.EncodedSegment(
        oqr.SegmentMode.NUMERIC, "0123456789012345", 68
    )
    assert qr_code.svg_size == qr_code.matrix.size + 3


def test_scan_details(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode(
        [oqr.InputSegment.numeric("0109506000134352"), oqr.InputSegment.auto("hello")],
        fnc1=oqr.Fnc1(),
        style=oqr.Style(base=oqr.StyleBase.SQUARE),
    )
    pixels, width, height = decode_rgba_png(qr_code.png(400))
    code = scanner.scan_rgba(pixels, width, height, details=True)[0]
    assert code.fnc1 == oqr.Fnc1() and code.fnc1.is_gs1
    details = code.details
    assert details is not None
    assert [segment.mode for segment in details.segments] == [
        oqr.SegmentMode.FNC1,
        oqr.SegmentMode.NUMERIC,
        oqr.SegmentMode.BYTE,
    ]
    assert details.segments[1].text == "0109506000134352"
    assert details.segments[1].start_bit == details.segments[0].end_bit

    # A clean render samples back to exactly the modules it was drawn from
    assert details.matrix == qr_code.matrix
    last = details.matrix.size - 1
    assert details.role_at(0, 0) is oqr.ModuleRole.FINDER
    assert details.segment_at(0, 0) is None
    assert details.role_at(last, last) is oqr.ModuleRole.SEGMENT
    assert details.segment_at(last, last) is details.segments[0]
    with pytest.raises(IndexError):
        details.role_at(last + 1, 0)

    aim = oqr.QrCode("hello", fnc1=oqr.Fnc1(37))
    pixels, width, height = decode_rgba_png(aim.png(400))
    assert scanner.scan_rgba(pixels, width, height)[0].fnc1 == oqr.Fnc1(37)


LOGO_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">'
    '<rect width="40" height="40" fill="#1d4ed8"/></svg>'
)


def test_center_image(scanner: oqr.Scanner) -> None:
    text = "https://example.com/a-menu-with-a-logo-in-the-middle"

    def svg_with(image: object) -> str:
        qr_code = oqr.QrCode(
            text, min_error_correction_level="high", auto_capitalize_domain=False, image=image
        )
        pixels, width, height = decode_rgba_png(qr_code.png(600))
        assert scanner.scan_rgba(pixels, width, height)[0].text == text
        return qr_code.svg

    assert "1d4ed8" in svg_with(oqr.CenterImage.from_svg(LOGO_SVG))
    opaque = bytes([255]) * 1600
    assert "1d4ed8" in svg_with(
        oqr.CenterImage.from_svg(LOGO_SVG, alpha=opaque, width=40, height=40)
    )
    small = svg_with(oqr.CenterImage.from_svg(LOGO_SVG, max_size=0.1, margin=0))
    assert small != svg_with(oqr.CenterImage.from_svg(LOGO_SVG))
    link = "https://example.com/logo.png"
    assert link in svg_with(oqr.CenterImage.from_url(link, 40, 40))

    for image in (
        oqr.CenterImage.from_svg(LOGO_SVG, alpha=bytes(10), width=40, height=40),
        oqr.CenterImage.from_svg("not an svg"),
        oqr.CenterImage.from_svg(LOGO_SVG, margin=2),
        oqr.CenterImage.from_url(link, 40, 70_000),
    ):
        with pytest.raises(oqr.InvalidArgumentError):
            svg_with(image)
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.CenterImage.from_svg(LOGO_SVG, alpha=opaque)

    pillow = pytest.importorskip("PIL.Image")
    for mode in ("RGBA", "RGB", "L", "P"):
        logo = pillow.new("RGB", (40, 40), "navy").convert(mode)
        assert "data:image/png;base64," in svg_with(logo)
        assert svg_with(oqr.CenterImage.from_image(logo)) == svg_with(logo)


def test_errors(scanner: oqr.Scanner) -> None:
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.QrCode("hi", min_version=41)
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.QrCode("hi", mask_pattern=-1)
    with pytest.raises(oqr.GenerateError):
        oqr.QrCode(bytes(3000))
    with pytest.raises(oqr.InvalidArgumentError):
        scanner.scan_gray(bytes(99), 10, 10)
    with pytest.raises(oqr.OqrError):
        scanner.scan_rgba(bytes(399), 10, 10)
