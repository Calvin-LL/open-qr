# Public QR datasets

The generator's checked-in [corpus](../generator/corpus.json) includes each distinct payload once. The scanner reads each original image at its published resolution. Python 3.9 or newer prepares the scanner data in the ignored `cache/` directory. After preparation, benchmarks run offline.

From the repository root:

```sh
python3 benchmarks/datasets/prepare.py eu-dcc
npm run benchmark --prefix benchmarks/scanner -- --suite eu-dcc --output /tmp/eu-dcc.json
node benchmarks/scanner/report.mjs /tmp/eu-dcc.json /tmp/eu-dcc.md
node benchmarks/scanner/export-frames.mjs /tmp/eu-frames --suite eu-dcc
```

The scanner's usual prerequisites and native decoder instructions are in the [scanner README](../scanner/README.md). To rebuild generator payloads after a source update, pass `--update-corpus` to the preparation command.

To prepare and benchmark all three public datasets together:

```sh
python3 benchmarks/datasets/prepare.py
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
