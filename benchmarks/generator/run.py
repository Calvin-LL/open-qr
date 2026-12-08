"""Encodes every payload of the corpus with the Python QR code generators
and prints what each one produced as JSON on stdout.

Usage: python run.py [--no-timing] > out/python.json
"""

import json
import platform
import sys
import time
from importlib.metadata import version
from pathlib import Path

import qrcode
import qrcode.exceptions
import segno

LEVELS = ["L", "M", "Q", "H"]
QRCODE_LEVELS = {
    "L": qrcode.constants.ERROR_CORRECT_L,
    "M": qrcode.constants.ERROR_CORRECT_M,
    "Q": qrcode.constants.ERROR_CORRECT_Q,
    "H": qrcode.constants.ERROR_CORRECT_H,
}


def segno_encode(text, level):
    code = segno.make(text, error=level, micro=False)
    return code.version, code.error


def python_qrcode_encode(text, level):
    code = qrcode.QRCode(error_correction=QRCODE_LEVELS[level])
    code.add_data(text)
    code.make(fit=True)
    return code.version, level


LIBRARIES = [
    {
        "id": "py-segno",
        "name": "segno (Python)",
        "package": "segno",
        "mode": "segno.make(text, error=level, micro=False); it picks one mode for the whole text and raises the level when the version has room",
        "encode": segno_encode,
    },
    {
        "id": "py-qrcode",
        "name": "qrcode (Python)",
        "package": "qrcode",
        "mode": "QRCode.add_data(text) and make(fit=True), with its default optimize=20 splitting into mixed-mode chunks",
        "encode": python_qrcode_encode,
    },
]


def median_ns(run):
    """Median run time in nanoseconds: at least 25 calls after a warm-up,
    and as many more as fit in the time budget."""
    for _ in range(3):
        run()
    samples = []
    started = time.perf_counter_ns()
    while len(samples) < 25 or (
        len(samples) < 2000 and time.perf_counter_ns() - started < 20_000_000
    ):
        sample_started = time.perf_counter_ns()
        run()
        samples.append(time.perf_counter_ns() - sample_started)
    samples.sort()
    return samples[len(samples) // 2]


def measure(library, payload, level, timing):
    row = {"payload": payload["id"], "level": level, "library": library["id"]}
    encode = library["encode"]
    text = payload["text"]
    try:
        row["version"], row["ecLevel"] = encode(text, level)
    except (segno.DataOverflowError, qrcode.exceptions.DataOverflowError) as error:
        row["error"] = str(error) or type(error).__name__
        return row
    if LEVELS.index(row["ecLevel"]) < LEVELS.index(level):
        raise RuntimeError(f"{library['id']} went below level {level}")
    if timing:
        row["encodeNs"] = median_ns(lambda: encode(text, level))
    return row


def main():
    timing = "--no-timing" not in sys.argv
    corpus = json.loads(
        (Path(__file__).parent / "corpus.json").read_text(encoding="utf-8")
    )
    results = []
    for payload in corpus["payloads"]:
        for level in LEVELS:
            for library in LIBRARIES:
                results.append(measure(library, payload, level, timing))
        print(f"encoded {payload['id']}", file=sys.stderr)
    output = {
        "runner": "python",
        "runtime": f"{platform.python_implementation()} {platform.python_version()}",
        "timing": "Median wall time of one call, at least 25 calls after 3 warm-up calls, single thread. encodeNs: text to module matrix.",
        "libraries": [
            {
                "id": library["id"],
                "name": library["name"],
                "language": "Python",
                "version": version(library["package"]),
                "mode": library["mode"],
                "timed": "text to module matrix",
            }
            for library in LIBRARIES
        ],
        "results": results,
    }
    json.dump(output, sys.stdout, ensure_ascii=False, indent=2)
    print()


main()
