from __future__ import annotations


import struct
import zlib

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
    assert qr_code.size == 21
    assert 0 <= qr_code.mask_pattern < 8
    assert repr(qr_code).startswith("QrCode(version=1, size=21")


def test_matrix(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode("hello from a matrix")
    matrix = qr_code.matrix
    size = qr_code.size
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
    assert len(code.corners) == 4
    x, y = code.corners[0]
    assert 0 < x < width and 0 < y < height
    assert code.version == qr_code.version
    assert code.mask_pattern == qr_code.mask_pattern
    assert code.error_correction_level == qr_code.error_correction_level
    assert code.structured_append is None
    assert code.fnc1 is None
    assert code.details is None


def test_options(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode(
        "https://example.com/menu",
        error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
        auto_upgrade_error_correction_level=False,
        min_version=5,
        mask_pattern=3,
        auto_capitalize_domain=False,
        style=oqr.Style.ROUNDED,
        background_padding=4,
    )
    assert qr_code.version == 5
    assert qr_code.error_correction_level == oqr.ErrorCorrectionLevel.HIGH
    assert qr_code.mask_pattern == 3

    pixels, width, height = decode_rgba_png(qr_code.png(600))
    assert scanner.scan_rgba(pixels, width, height)[0].text == "https://example.com/menu"
    for effort in oqr.Effort:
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


def test_json_input() -> None:
    as_dict = {"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}
    assert oqr.QrCode.from_json(as_dict).error_correction_level == oqr.ErrorCorrectionLevel.HIGH
    as_text = '{"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}'
    assert oqr.QrCode.from_json(as_text).svg == oqr.QrCode.from_json(as_dict).svg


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
    assert len(oqr.QrCodeSequence.from_json({"data": {"text": "hello there"}}, 2)) == 2
    with pytest.raises(ValueError):
        oqr.QrCodeSequence("hello", 17)
    with pytest.raises(oqr.GenerateError):
        oqr.QrCodeSequence("hello", 6)


def test_generated_details() -> None:
    qr_code = oqr.QrCode("0123456789012345 hello")
    details = qr_code.details
    assert [segment.mode for segment in details.segments] == [
        oqr.EncodedSegmentMode.NUMERIC,
        oqr.EncodedSegmentMode.BYTE,
    ]
    assert details.segments[0] == oqr.EncodedSegment(
        oqr.EncodedSegmentMode.NUMERIC, "0123456789012345", 68
    )
    assert details.svg_size == qr_code.size + 3

    png = oqr.square_png("hello", 3)
    assert struct.unpack(">I", png[16:20])[0] == (21 + 8) * 3
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.square_png("hello", 0)


def test_scan_details(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode.from_json(
        {
            "data": {"segments": [{"numeric": "0109506000134352"}, {"text": "hello"}]},
            "fnc1": "gs1",
            "style": {"base": "square"},
        }
    )
    pixels, width, height = decode_rgba_png(qr_code.png(400))
    code = scanner.scan_rgba(pixels, width, height, details=True)[0]
    assert code.fnc1 == oqr.Fnc1() and code.fnc1.is_gs1
    details = code.details
    assert details is not None
    assert [segment.mode for segment in details.segments] == [
        oqr.SegmentMode.FNC1_FIRST_POSITION,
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

    aim = oqr.QrCode.from_json({"data": {"text": "hello"}, "fnc1": {"aim": 37}})
    pixels, width, height = decode_rgba_png(aim.png(400))
    assert scanner.scan_rgba(pixels, width, height)[0].fnc1 == oqr.Fnc1(37)


LOGO_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">'
    '<rect width="40" height="40" fill="#1d4ed8"/></svg>'
)


def test_center_image(scanner: oqr.Scanner) -> None:
    logo = oqr.CenterImage.from_svg(LOGO_SVG, bytes([255]) * 1600, 40, 40)
    text = "https://example.com/a-menu-with-a-logo-in-the-middle"
    high = oqr.ErrorCorrectionLevel.HIGH
    qr_code = oqr.QrCode(text, error_correction_level=high, auto_capitalize_domain=False, image=logo)
    assert "1d4ed8" in qr_code.svg
    pixels, width, height = decode_rgba_png(qr_code.png(600))
    assert scanner.scan_rgba(pixels, width, height)[0].text == text

    input = {"data": {"text": text}, "encoding": {"errorCorrectionLevel": "high"}}
    from_json = oqr.QrCode.from_json(input, image=logo)
    assert "1d4ed8" in from_json.svg
    assert 0 < oqr.probe_image_size(input, from_json.version, logo) <= 1

    linked = oqr.CenterImage.from_url("https://example.com/logo.png", 40, 40)
    with_link = oqr.QrCode(text, error_correction_level=high, image=linked)
    assert "https://example.com/logo.png" in with_link.svg
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.CenterImage.from_svg(LOGO_SVG, bytes(10), 40, 40)


def test_errors(scanner: oqr.Scanner) -> None:
    with pytest.raises(oqr.InvalidArgumentError):
        oqr.QrCode("hi", min_version=41)
    with pytest.raises(ValueError):
        oqr.QrCode.from_json("{}")
    with pytest.raises(oqr.GenerateError):
        oqr.QrCode(bytes(3000))
    with pytest.raises(oqr.InvalidArgumentError):
        scanner.scan_gray(bytes(99), 10, 10)
    with pytest.raises(oqr.OqrError):
        scanner.scan_rgba(bytes(399), 10, 10)
