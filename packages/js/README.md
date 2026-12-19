# Open QR for JavaScript and TypeScript

[Open QR](https://github.com/Calvin-LL/open-qr) generates and scans QR codes in
browsers and Node.js 20 or later. The generator and scanner have separate
WebAssembly binaries. Import the one you need.

## Installation

```sh
curl -fLsSO https://github.com/Calvin-LL/open-qr/releases/download/v0.0.1/oqr-0.0.1.tgz
npm install ./oqr-0.0.1.tgz
```

Keep the archive in your project. npm records its local path in `package.json`.

## Generate an SVG or PNG

```js
import { Generator } from "oqr/generate";

const generator = await Generator.load();
const qr = generator.generate("Hello from Open QR");
const svg = qr.svg;
const png = qr.toPng(512); // Uint8Array
```

Pass a string, a `Uint8Array` or an array of segments. The result also
includes `qr.matrix.data`, with one byte per module in row order.

## Scan an image

```js
import { Scanner } from "oqr/scan";

const scanner = await Scanner.load();
const codes = scanner.scan(document.querySelector("canvas"));
for (const code of codes) {
  console.log(code.text, code.corners.topLeft);
}
```

Reuse the scanner across frames. In a browser, pass a canvas, video, image
or `ImageData`. In both Node.js and browsers, use
`scanner.scan({ data: rgba, width, height })` for RGBA pixels or
`scanner.scanGray({ data: gray, width, height })` for grayscale pixels.
Use a `Uint8Array` or `Uint8ClampedArray` for the data.

The default loaders resolve binaries relative to their JavaScript modules.
To host the binaries yourself, pass a URL or bytes to `Generator.load` or
`Scanner.load`. The package exports `oqr/generate.wasm` and
`oqr/scan.wasm`.

Licensed under Apache-2.0.
