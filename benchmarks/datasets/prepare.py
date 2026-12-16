"""Prepare pinned public QR datasets for the scanner and generator benchmarks."""
import argparse
import base64
import hashlib
import io
import json
import re
from pathlib import Path
import shutil
import sqlite3
import struct
import subprocess
import tempfile
import urllib.request
from urllib.parse import urlsplit
import zlib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parent
CACHE = ROOT / "cache"
WEB_FIXTURES = ROOT.parent / "scanner/fixtures/web-qr"
EU_REV = "4a62c8d9a9a57c29b3b83ee6bf2b1e03d4d88e79"
OPENCV_REV = "0727b96905fadb9a4dc586d0b31124738c0956fa"
EU_URL = f"https://codeload.github.com/eu-digital-green-certificates/dgc-testdata/zip/{EU_REV}"


def download(url, path):
    with urllib.request.urlopen(url, timeout=120) as response, path.open("wb") as output:
        shutil.copyfileobj(response, output, 1024 * 1024)


def eu_dcc(source, temporary):
    if source is None:
        source = temporary / "dgc-testdata.zip"
        download(EU_URL, source)
    seen = set()
    with ZipFile(source) as archive:
        prefix = f"dgc-testdata-{EU_REV}/"
        for name in sorted(archive.namelist()):
            if not name.startswith(prefix) or not name.lower().endswith(".json"):
                continue
            try:
                row = json.loads(archive.read(name).decode("utf-8-sig"))
            except ValueError:
                # Some upstream cases deliberately contain malformed certificate data.
                continue
            if not isinstance(row, dict) or row.get("EXPECTEDRESULTS", {}).get("EXPECTEDPICTUREDECODE") is not True:
                continue
            text = row.get("PREFIX")
            if not isinstance(text, str) or not text.startswith("HC1:") or text in seen:
                continue
            if not isinstance(row.get("2DCODE"), str):
                continue
            png = base64.b64decode(row["2DCODE"])
            if not png.startswith(b"\x89PNG\r\n\x1a\n"):
                continue
            seen.add(text)
            case_id = "eu-dcc-" + hashlib.sha256(text.encode()).hexdigest()[:16]
            yield {"id": case_id, "group": "EU certificates", "expected": text, "source": name[len(prefix):]}, png


def opencv(source, temporary):
    root_url = f"https://raw.githubusercontent.com/opencv/opencv_extra/{OPENCV_REV}/testdata/cv/qrcode/"

    def read(path):
        if source is not None:
            return (source / path).read_bytes()
        with urllib.request.urlopen(root_url + path, timeout=120) as response:
            return response.read()

    for group in ("", "curved", "close", "monitor", "multiple", "encode"):
        directory = group + "/" if group else ""
        manifest = json.loads(read(directory + "dataset_config.json"))
        for row in next(iter(manifest.values())):
            path = directory + row["image_name"]
            case = {"id": "opencv-" + path.rsplit(".", 1)[0].replace("/", "-"),
                    "group": group or "single", "source": path, "expected": row["info"]}
            if "x" in row:
                xs, ys = row["x"], row["y"]
                if not isinstance(row["info"], list):
                    xs, ys = [xs], [ys]
                case["corners"] = [list(zip(x, y)) for x, y in zip(xs, ys)]
            yield case, read(path)


BARCELONA_URL = (
    "https://data.mendeley.com/public-api/datasets/35kj4v96cm/files/"
    "54b42b94-a729-4f61-9d62-495699c0e67f/file_downloaded?version=2"
)
BARCELONA_SHA256 = "01b44d610001bbbd9bf50520be63ab14090b5c4bd59e43f07a7355d83a1240a1"


def barcelona(source, temporary):
    if source is None:
        source = temporary / "dataset.zip"
        with urllib.request.urlopen(BARCELONA_URL, timeout=120) as response:
            url = json.load(response)["url"]
        download(url, source)
    digest = hashlib.sha256()
    with source.open("rb") as file:
        for block in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != BARCELONA_SHA256:
        raise ValueError("Expected the published Barcelona v2 dataset.zip (SHA-256 mismatch)")
    with ZipFile(source) as archive:
        for info in archive.infolist():
            if not info.filename.endswith(".png"):
                continue
            path = info.filename.removeprefix("tmp/final_dataset/")
            batch, channel, filename = path.split("/")
            match = re.fullmatch(r"qr_([0-9]{3})_[0-9]([_a-z0-9-]*)\.png", filename)
            if not match:
                raise ValueError(f"Unknown Barcelona image name: {path}")
            # The plain reference symbols encode the hostname without a URI scheme.
            text = "color-sensing.com/#" + match[1]
            case = {"id": "barcelona-" + path[:-4].replace("/", "-"), "group": f"{batch}/{channel}",
                    "expected": text, "source": path}
            png = archive.read(info)
            if path == "batch1/qr/qr_209_6.png":
                # The v6 scanlines are 41x41, but the published IHDR declares 51x51.
                # Preserve every IDAT byte and correct only the dimensions and their CRC.
                header = struct.pack(">II", 41, 41) + png[24:29]
                crc = zlib.crc32(b"IHDR" + header)
                png = png[:16] + header + struct.pack(">I", crc) + png[33:]
                case["correction"] = "PNG header dimensions corrected from 51x51 to 41x41"
            yield case, png


def web_qr(source, temporary):
    try:
        from PIL import Image, ImageOps
    except ImportError as error:
        raise RuntimeError("Preparing web-qr requires Pillow. Install it in your Python environment.") from error
    if shutil.which("rsvg-convert") is None:
        raise RuntimeError("Preparing web-qr requires rsvg-convert from librsvg.")

    manifest = json.loads((WEB_FIXTURES / "cases.json").read_text(encoding="utf-8"))
    for case in manifest:
        name = Path(urlsplit(case["source"]).path).name
        if source is None:
            asset = temporary / name
            request = urllib.request.Request(case["source"], headers={
                "User-Agent": "open-qr-benchmark/1.0 (+https://github.com/Calvin-LL/open-qr)",
            })
            download(request, asset)
        else:
            asset = source / name
        if hashlib.sha384(asset.read_bytes()).hexdigest() != case["sourceSHA384"]:
            raise ValueError(f"Source image changed: {case['source']}")

        # SVGs have no single pixel resolution. Render them against the same
        # white background used for transparent raster images.
        if asset.suffix.lower() == ".svg":
            raster = io.BytesIO(subprocess.check_output(["rsvg-convert", "--width", "512", str(asset)]))
        else:
            raster = asset
        with Image.open(raster) as image:
            frame = ImageOps.exif_transpose(image).convert("RGBA")
            white = Image.new("RGB", frame.size, "white")
            white.paste(frame, mask=frame.getchannel("A"))
            white.thumbnail((1600, 1600), Image.Resampling.LANCZOS)
            output = io.BytesIO()
            white.save(output, format="PNG")
        yield case, output.getvalue()


SOURCES = {
    "eu-dcc": (eu_dcc, 488),
    "opencv": (opencv, 70),
    "barcelona": (barcelona, 1_087_310),
    "web-qr": (web_qr, 162),
}


def prepare(suite, source):
    read_cases, expected_count = SOURCES[suite]
    if suite == "web-qr":
        with tempfile.TemporaryDirectory(dir=WEB_FIXTURES) as directory:
            temporary = Path(directory)
            files = []
            for case, image in read_cases(source, temporary):
                png = temporary / (case["id"] + ".png")
                png.write_bytes(image)
                files.append(png)
            if len(set(files)) != expected_count:
                raise ValueError(f"{suite}: expected {expected_count} distinct images")
            for png in files:
                png.replace(WEB_FIXTURES / png.name)
        print(f"{suite}: {len(files)} images in {WEB_FIXTURES}", flush=True)
        return []

    CACHE.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as directory:
        temporary = Path(directory)
        output = temporary / f"{suite}.sqlite"
        db = sqlite3.connect(output)
        texts = {}
        try:
            db.execute("CREATE TABLE cases (metadata TEXT NOT NULL, image BLOB NOT NULL)")
            count = 0
            for case, image in read_cases(source, temporary):
                db.execute("INSERT INTO cases VALUES (?, ?)", (json.dumps(case, ensure_ascii=False), image))
                count += 1
                if "expected" not in case:
                    continue
                labels = case["expected"]
                for text in labels if isinstance(labels, list) else [labels]:
                    if text not in texts:
                        texts[text] = {"id": suite + "-" + hashlib.sha256(text.encode()).hexdigest()[:16],
                                       "category": suite, "text": text}
            if count != expected_count:
                raise ValueError(f"{suite}: expected {expected_count} images, found {count}")
            db.commit()
        finally:
            db.close()
        output.replace(CACHE / output.name)
        print(f"{suite}: {count:,} images, {len(texts):,} generator payloads", flush=True)
        return sorted(texts.values(), key=lambda item: item["id"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help="Datasets to prepare (default: all)")
    parser.add_argument("--source", type=Path, help="Local pinned source for a single dataset")
    parser.add_argument("--update-corpus", action="store_true", help="Refresh the selected generator payloads")
    args = parser.parse_args()
    suites = args.suites or list(SOURCES)
    if any(name not in SOURCES for name in suites) or len(set(suites)) != len(suites):
        parser.error("select distinct suites from " + ", ".join(SOURCES))
    if args.source and len(suites) != 1:
        parser.error("--source takes one suite")
    refreshed = {suite: prepare(suite, args.source) for suite in suites}
    if args.update_corpus:
        path = ROOT.parent / "generator/corpus.json"
        corpus = json.loads(path.read_text(encoding="utf-8"))
        original = [p for p in corpus["payloads"] if p["category"] not in SOURCES]
        seen = {p["text"] for p in original}
        for suite in SOURCES:
            for payload in refreshed.get(suite, [p for p in corpus["payloads"] if p["category"] == suite]):
                if payload["text"] not in seen:
                    original.append(payload)
                    seen.add(payload["text"])
        corpus["payloads"] = original
        path.write_text(json.dumps(corpus, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
