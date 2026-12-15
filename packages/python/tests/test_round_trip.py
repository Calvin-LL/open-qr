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
    assert qr_code.svg().startswith("<svg")
    assert qr_code.version() == 1
    assert qr_code.module_count() == 21
    assert 0 <= qr_code.mask_pattern() < 8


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
    assert code.version == qr_code.version()
    assert code.mask == qr_code.mask_pattern()
    assert code.error_correction_level == qr_code.error_correction_level()
    assert code.structured_append is None


def test_options(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode(
        "https://example.com/menu",
        oqr.QrOptions(
            error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
            auto_upgrade_error_correction_level=False,
            min_version=5,
            mask_pattern=3,
            auto_capitalize_domain=False,
            style=oqr.Style.ROUNDED,
            background_padding=4,
        ),
    )
    assert qr_code.version() == 5
    assert qr_code.error_correction_level() == oqr.ErrorCorrectionLevel.HIGH
    assert qr_code.mask_pattern() == 3

    pixels, width, height = decode_rgba_png(qr_code.png(600))
    assert scanner.scan_rgba(pixels, width, height)[0].text == "https://example.com/menu"
    for effort in (oqr.Effort.LOW, oqr.Effort.MEDIUM, oqr.Effort.HIGH):
        codes = scanner.scan_rgba(pixels, width, height, oqr.ScanOptions(effort=effort))
        assert codes[0].text == "https://example.com/menu"


def test_bytes_round_trip_through_strided_gray(scanner: oqr.Scanner) -> None:
    message = bytes([0x00, 0xFF, 0x80, 0x7F])
    pixels, width, height = decode_rgba_png(oqr.QrCode.from_bytes(message).png(300))
    row_stride = width + 20
    gray = bytearray()
    for y in range(height):
        gray += pixels[y * width * 4 : (y + 1) * width * 4 : 4]
        gray += bytes(row_stride - width)

    codes = scanner.scan_gray(bytes(gray), width, height, row_stride)
    assert codes[0].bytes == message


def test_json_input() -> None:
    qr_code = oqr.QrCode.from_json(
        '{"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}'
    )
    assert qr_code.error_correction_level() == oqr.ErrorCorrectionLevel.HIGH


def test_sequence_round_trips(scanner: oqr.Scanner) -> None:
    message = "A message long enough to be worth splitting over several QR codes. " * 4
    sequence = oqr.QrCodeSequence(message, 3)
    symbols = sequence.symbols()
    assert len(symbols) == 3

    text = ""
    for index, symbol in enumerate(symbols):
        assert symbol.version() == symbols[0].version()
        pixels, width, height = decode_rgba_png(symbol.png(500))
        code = scanner.scan_rgba(pixels, width, height)[0]
        assert code.structured_append == oqr.StructuredAppend(
            index=index, total=3, parity=sequence.parity()
        )
        text += code.text
    assert text == message

    assert len(oqr.QrCodeSequence.from_bytes(bytes(40), 2).symbols()) == 2
    from_json = oqr.QrCodeSequence.from_json('{"data": {"text": "hello there"}}', 2)
    assert len(from_json.symbols()) == 2
    with pytest.raises(oqr.OqrError.InvalidArgument):
        oqr.QrCodeSequence("hello", 17)
    with pytest.raises(oqr.OqrError.Generate):
        oqr.QrCodeSequence("hello", 6)


def test_generated_metadata() -> None:
    qr_code = oqr.QrCode("0123456789012345 hello")
    segments = qr_code.segments()
    assert [segment.mode for segment in segments] == [
        oqr.EncodedSegmentMode.NUMERIC,
        oqr.EncodedSegmentMode.BYTE,
    ]
    assert segments[0].text == "0123456789012345"
    assert segments[0].bit_count == 68
    assert qr_code.svg_size() == qr_code.module_count() + 3

    png = oqr.square_png("hello", 3)
    assert struct.unpack(">I", png[16:20])[0] == (21 + 8) * 3
    with pytest.raises(oqr.OqrError.InvalidArgument):
        oqr.square_png("hello", 0)


def test_scan_metadata(scanner: oqr.Scanner) -> None:
    qr_code = oqr.QrCode.from_json(
        '{"data": {"segments": [{"numeric": "0109506000134352"}, {"text": "hello"}]}, "fnc1": "gs1", "style": {"base": "square"}}'
    )
    pixels, width, height = decode_rgba_png(qr_code.png(400))
    code = scanner.scan_rgba(pixels, width, height)[0]
    assert code.fnc1 == oqr.Fnc1.GS1()
    assert [segment.mode for segment in code.segments] == [
        oqr.SegmentMode.FNC1_FIRST_POSITION,
        oqr.SegmentMode.NUMERIC,
        oqr.SegmentMode.BYTE,
    ]
    assert code.segments[1].text == "0109506000134352"
    assert code.segments[1].start_bit == code.segments[0].end_bit

    modules = code.modules
    last = modules.dimension() - 1
    assert modules.dimension() == qr_code.module_count()
    assert modules.is_dark(0, 0) and not modules.is_dark(1, 1)
    assert modules.role(0, 0) == oqr.ModuleRole.FINDER()
    assert modules.role(last, last) == oqr.ModuleRole.SEGMENT(index=0)
    assert len(modules.packed_bits()) == (modules.dimension() ** 2 + 7) // 8
    with pytest.raises(oqr.OqrError.InvalidArgument):
        modules.is_dark(last + 1, 0)


LOGO_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">'
    '<rect width="40" height="40" fill="#1d4ed8"/></svg>'
)


def test_center_image(scanner: oqr.Scanner) -> None:
    logo = oqr.CenterImage.from_svg(LOGO_SVG, bytes([255]) * 1600, 40, 40)
    text = "https://example.com/a-menu-with-a-logo-in-the-middle"
    qr_code = oqr.QrCode(
        text,
        oqr.QrOptions(
            error_correction_level=oqr.ErrorCorrectionLevel.HIGH,
            auto_capitalize_domain=False,
            image=logo,
        ),
    )
    assert "1d4ed8" in qr_code.svg()
    pixels, width, height = decode_rgba_png(qr_code.png(600))
    assert scanner.scan_rgba(pixels, width, height)[0].text == text

    input_json = '{"data": {"text": "%s"}, "encoding": {"errorCorrectionLevel": "high"}}' % text
    from_json = oqr.QrCode.from_json(input_json, logo)
    assert "1d4ed8" in from_json.svg()
    assert 0 < oqr.probe_image_size(input_json, from_json.version(), logo) <= 1

    linked = oqr.CenterImage.from_url("https://example.com/logo.png", 40, 40)
    high = oqr.ErrorCorrectionLevel.HIGH
    with_link = oqr.QrCode(text, oqr.QrOptions(error_correction_level=high, image=linked))
    assert "https://example.com/logo.png" in with_link.svg()
    with pytest.raises(oqr.OqrError.InvalidArgument):
        oqr.CenterImage.from_svg(LOGO_SVG, bytes(10), 40, 40)


def test_errors(scanner: oqr.Scanner) -> None:
    with pytest.raises(oqr.OqrError.InvalidArgument):
        oqr.QrCode("hi", oqr.QrOptions(min_version=41))
    with pytest.raises(oqr.OqrError.InvalidArgument):
        oqr.QrCode.from_json("{}")
    with pytest.raises(oqr.OqrError.Generate):
        oqr.QrCode.from_bytes(bytes(3000))
    with pytest.raises(oqr.OqrError.InvalidArgument):
        scanner.scan_gray(bytes(99), 10, 10, 10)
    with pytest.raises(oqr.OqrError):
        scanner.scan_rgba(bytes(399), 10, 10)
