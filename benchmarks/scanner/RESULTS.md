# Scanner benchmark results

Images read correctly out of each suite, by the rules in [README.md](README.md). Node v24.22.0 on Apple M2 Pro (darwin arm64), 3 timed calls per image, oqr at revision `9ec8cb3`.

| Decoder | Total (561) | Distortions (240) | Large codes (40) | Camera artifacts (78) | Styled (144) | Photos (4) | ZXing set (55) | False positives | Median ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **oqr** | **492** | 187 | 40 | 62 | 144 | 4 | 55 | 0 | 21.1 |
| qr-scanner-wechat 0.1.3 | 374 | 98 | 38 | 52 | 144 | 1 | 41 | 0 | 53.0 |
| zxing-wasm 3.1.8 | 331 | 101 | 40 | 53 | 84 | 1 | 52 | 0 | 0.8 |
| @undecaf/zbar-wasm 0.11.0 | 279 | 63 | 40 | 43 | 90 | 1 | 42 | 0 | 3.1 |
| quircs-wasm 0.1.1 | 205 | 89 | 35 | 38 | 12 | 0 | 31 | 0 | 9.1 |
| @zxing/library 0.23.0 | 212 | 61 | 15 | 21 | 66 | 0 | 49 | 0 | 1.8 |
| @nuintun/qrcode 5.1.0 | 265 | 73 | 33 | 29 | 90 | 0 | 40 | 0 | 2.4 |
| qr 0.7.2 | 286 | 77 | 36 | 56 | 78 | 0 | 39 | 0 | 0.9 |
| jsqr 1.4.0 | 218 | 63 | 16 | 29 | 69 | 1 | 40 | 0 | 11.3 |
| qr-scanner 1.4.2 | 229 | 65 | 16 | 33 | 74 | 1 | 40 | 0 | 5.6 |
| qrcode-reader 1.0.4 | 157 | 56 | 12 | 23 | 38 | 0 | 28 | 0 | 2.7 |

The total leaves out the four negative controls, which are the false positives column. The median time is over the 240 distortion images (480 by 360 pixels) and includes misses.
