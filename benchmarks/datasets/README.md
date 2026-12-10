# Public QR datasets

The generator's checked-in [corpus](../generator/corpus.json) includes each distinct payload once. The scanner reads each original image at its published resolution. Python 3 prepares the scanner data in the ignored `cache/` directory. After preparation, benchmarks run offline.

From the repository root:

```sh
python3 benchmarks/datasets/prepare.py eu-dcc
npm run benchmark --prefix benchmarks/scanner -- --suite eu-dcc --output /tmp/eu-dcc.json
node benchmarks/scanner/report.mjs /tmp/eu-dcc.json /tmp/eu-dcc.md
node benchmarks/scanner/export-frames.mjs /tmp/eu-frames --suite eu-dcc
```

The scanner's usual prerequisites and native decoder instructions are in the [scanner README](../scanner/README.md). To rebuild generator payloads after a source update, pass `--update-corpus` to the preparation command.

## EU Digital COVID Certificate test vectors

488 distinct `HC1:` strings and their original PNGs. The importer selects upstream records with a successful `EXPECTEDPICTUREDECODE`, a PNG in `2DCODE`, and its expected text in `PREFIX`. Duplicate texts use the first source path in sorted order. The case ID is derived from the exact UTF-8 text. The scanner report retains the path to the upstream JSON. To import a local copy, pass `--source <upstream.zip>`.

[Upstream revision](https://github.com/eu-digital-green-certificates/dgc-testdata/tree/4a62c8d9a9a57c29b3b83ee6bf2b1e03d4d88e79) · [Apache 2.0 license](eu-dcc/LICENSE) · [Attribution](eu-dcc/NOTICE)

## OpenCV

Select `opencv` in the same preparation, scanner and export commands. The importer reads all 70 images with labels in the six QR fixture manifests. They cover single symbols, curved surfaces, close-ups, monitors, multiple symbols and reference encoder output. The scanner report preserves the upstream corner coordinates where available. A multi-code image scores a hit when the reader returns every labeled text, including repeated occurrences, in any order and with no extras. The generator uses the 42 distinct strings. For a local checkout of the pinned revision, pass `--source <opencv_extra>/testdata/cv/qrcode`.

[OpenCV images and annotations](https://github.com/opencv/opencv_extra/tree/0727b96905fadb9a4dc586d0b31124738c0956fa/testdata/cv/qrcode)
