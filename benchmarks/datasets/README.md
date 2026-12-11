# Public QR datasets

The generator's checked-in [corpus](../generator/corpus.json) includes the distinct texts from the EU, OpenCV and Barcelona datasets. The scanner reads those images at their published resolutions. Python 3.9 or newer prepares those three datasets in the ignored `cache/` directory. The scanner loads the [web examples](../scanner/fixtures/web-qr/) directly from the checkout. After preparation, benchmarks run offline.

From the repository root:

```sh
python3 benchmarks/datasets/prepare.py eu-dcc
npm run benchmark --prefix benchmarks/scanner -- --suite eu-dcc --output /tmp/eu-dcc.json
node benchmarks/scanner/report.mjs /tmp/eu-dcc.json /tmp/eu-dcc.md
node benchmarks/scanner/export-frames.mjs /tmp/eu-frames --suite eu-dcc
```

The scanner's usual prerequisites and native decoder instructions are in the [scanner README](../scanner/README.md). To rebuild generator payloads after a source update, pass `--update-corpus` to the preparation command.

To prepare and benchmark the EU, OpenCV and Barcelona datasets together:

```sh
python3 benchmarks/datasets/prepare.py eu-dcc opencv barcelona
npm run benchmark --prefix benchmarks/scanner -- --suite eu-dcc --suite opencv --suite barcelona --output /tmp/public-qr.json
```

## EU Digital COVID Certificate test vectors

488 distinct `HC1:` strings and their original PNGs. The importer selects upstream records with a successful `EXPECTEDPICTUREDECODE`, a PNG in `2DCODE`, and its expected text in `PREFIX`. Duplicate texts use the first source path in sorted order. The case ID is derived from the exact UTF-8 text. The scanner report retains the path to the upstream JSON. To import a local copy, pass `--source <upstream.zip>`.

[Upstream revision](https://github.com/eu-digital-green-certificates/dgc-testdata/tree/4a62c8d9a9a57c29b3b83ee6bf2b1e03d4d88e79) · [Apache 2.0 license](eu-dcc/LICENSE) · [Attribution](eu-dcc/NOTICE)

## OpenCV

Select `opencv` in the same preparation, scanner and export commands. The importer reads all 70 images with labels in the six QR fixture manifests. They cover single symbols, curved surfaces, close-ups, monitors, multiple symbols and reference encoder output. The scanner report preserves the upstream corner coordinates where available. A multi-code image scores a hit when the reader returns every labeled text, including repeated occurrences, in any order and with no extras. The generator uses the 42 distinct strings. For a local checkout of the pinned revision, pass `--source <opencv_extra>/testdata/cv/qrcode`.

[OpenCV images and annotations](https://github.com/opencv/opencv_extra/tree/0727b96905fadb9a4dc586d0b31124738c0956fa/testdata/cv/qrcode)

## Barcelona color QR dataset

Version 2 contains **1,087,310 PNGs** across all three batches, including the black-and-white references, colorized symbols, augmented images and the print/capture experiment. The filenames identify 1,000 different messages. The original symbols encode `color-sensing.com/#000` through `color-sensing.com/#999`, without a scheme. The generator benchmarks each string once. The scanner uses the published module-resolution images, 37 to 53 pixels per side.

```sh
python3 benchmarks/datasets/prepare.py barcelona
npm run benchmark --prefix benchmarks/scanner -- --suite barcelona --range 1-100 --output /tmp/barcelona-sample.json
npm run benchmark --prefix benchmarks/scanner -- --suite barcelona --output /tmp/barcelona-full.json
```

Preparation downloads the 3.5 GB ZIP, checks its published SHA-256, and builds the local SQLite database. A local copy can be supplied with `--source dataset.zip`. Allow space for both files during preparation. Full runs write the per-image results in parts of 1,000 and write the aggregate counts and part paths to the requested JSON file. `report.mjs` accepts either the index or an individual part. Use the same inclusive, one-based `--range` in the scanner and native frame exporter to compare a particular slice. Image numbers follow file order in the pinned ZIP.

To run just the print/capture experiment, use `--suite barcelona --range 360439-362310`. The archive contains 1,872 PNGs in `batch3/channel_2`. This includes the capture conditions and their controls. One black-and-white reference, `batch1/qr/qr_209_6.png`, declares a 51 by 51 PNG header for 41 by 41 pixel data. Its prepared copy corrects the header dimensions and checksum and records the correction in the result row. The compressed pixels are preserved.

Ismael Benito-Altamirano, David Martínez-Carpena, Olga Casals, Cristian Fàbrega, Andreas Waag, and J. Daniel Prades. *A dataset of color QR Codes generated using back-compatible and random colorization algorithms exposed to different illumination-capture channel conditions*, version 2. [Mendeley Data](https://doi.org/10.17632/35kj4v96cm.2) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

## Artistic and damaged QR codes from the web

The `web-qr` scanner suite reads [162 checked-in PNGs](../scanner/fixtures/web-qr/). Each filename is the case ID plus `.png`. The [fixture manifest](../scanner/fixtures/web-qr/cases.json) records the order, source URL and SHA-384 checksum of each original.

| Source | Images | Verified payloads (images) |
| --- | ---: | ---: |
| [Crafting QR Codes](https://kylezhe.ng/writes/crafting-qr-codes) | 48 | 41 |
| [Dithered QR codes](https://www.andrewt.net/dithered-qr-codes/wtf/) | 5 | 5 |
| [HumanQR repair article](https://www.humanqr.com/news/qr-code-not-scanning-well-try-to-help/) | 5 | 4 |
| [HumanQR editor examples](https://app.humanqr.com/qr-editor/embed/?ref=humanqr.com) | 104 | 18 |

The suite uses the articles' QR illustrations and photographs, plus every image in the editor's public [example catalog](https://app.humanqr.com/qr-editor/api/examples/) at the time of collection. Preparation uses the first frame of animations, renders SVGs at 512 pixels wide, applies EXIF orientation, composites transparency on white and fits large rasters within 1,600 by 1,600 pixels while preserving aspect ratio.

The manifest records the readers that corroborated each exact UTF-8 payload. Some references used added margins, inversion or contrast adjustment to recover the label. The benchmark always scans the prepared image. Two photographs of the same worn tag inherit the verified text of HumanQR's repaired example; the repair GIF encodes a second Tile tag verified by Reed-Solomon decoding and module comparison. Payloads are stored as SHA-384 digests because the photographs include personal tags and product labels. Each reported occurrence must match, including multiplicity. The 94 images with unverified text or code counts still run through every scanner and their outputs are available in the local JSON. Only the 68 labeled images contribute to accuracy.

The benchmark and frame exporter read the checked-in PNGs offline.

```sh
npm run benchmark --prefix benchmarks/scanner -- --suite web-qr --output /tmp/web-qr.json
node benchmarks/scanner/report.mjs /tmp/web-qr.json /tmp/web-qr.md
```

To rebuild the PNGs in place, run `python3 benchmarks/datasets/prepare.py web-qr` with Pillow (9.1 or newer, with WebP support) and `rsvg-convert` installed. To use local originals, add `--source DIRECTORY` with each asset saved under its URL basename. To select part of the manifest, pass an inclusive range such as `--suite web-qr --range 1-10` to the scanner or the frame exporter.
