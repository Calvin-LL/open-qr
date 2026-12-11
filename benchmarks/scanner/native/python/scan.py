"""Time one Python QR reader on PNGs from export-frames.mjs."""
import argparse
import json
import time
from pathlib import Path

import cv2
import zxingcpp
from pyzbar.pyzbar import ZBarSymbol, decode


def opencv_reader():
    detector = cv2.QRCodeDetector()

    def scan(rgba):
        bgr = cv2.cvtColor(rgba, cv2.COLOR_RGBA2BGR)
        _, texts, _, _ = detector.detectAndDecodeMulti(bgr)
        # OpenCV leaves an empty string for a detected but unreadable code.
        return [text for text in texts if text]

    return scan


def zxing(rgba):
    bgr = cv2.cvtColor(rgba, cv2.COLOR_RGBA2BGR)
    codes = zxingcpp.read_barcodes(
        bgr, formats=zxingcpp.BarcodeFormat.QRCode, text_mode=zxingcpp.TextMode.Plain
    )
    return [code.text for code in codes]


def zbar(rgba):
    gray = cv2.cvtColor(rgba, cv2.COLOR_RGBA2GRAY)
    return [code.data.decode("utf-8") for code in decode(gray, symbols=[ZBarSymbol.QRCODE])]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reader", choices=["opencv", "zxing-cpp", "zbar"])
    parser.add_argument("frames", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    scan = {"opencv": opencv_reader(), "zxing-cpp": zxing, "zbar": zbar}[args.reader]
    scans = {}
    for frame in json.loads((args.frames / "manifest.json").read_text()):
        file = frame["file"]
        bgra = cv2.imread(str(args.frames / file), cv2.IMREAD_UNCHANGED)
        rgba = cv2.cvtColor(bgra, cv2.COLOR_BGRA2RGBA)
        if not scans:
            for _ in range(3):
                scan(rgba)
        start = time.perf_counter_ns()
        try:
            row = {"texts": scan(rgba)}
        except (cv2.error, UnicodeError, RuntimeError, ValueError) as error:
            row = {"error": str(error)}
        row["ms"] = [(time.perf_counter_ns() - start) / 1e6]
        scans[file] = row
    args.output.write_text(json.dumps(scans))


if __name__ == "__main__":
    main()
