# Open QR for JavaScript and TypeScript

Generate and scan QR codes in browsers and Node.js 20 or later. The generator
and scanner have separate WebAssembly binaries. Import the one you need.

```sh
npm install open-qr
```

## Generate an SVG or PNG

```js
import { Generator } from "open-qr/generate";

const generator = await Generator.load();
const qr = generator.generate("Hello from Open QR");
const svg = qr.svg;
const png = qr.toPng(512); // Uint8Array
```

Pass a string, a `Uint8Array` or an array of segments. The result also
includes `qr.matrix.data`, with one byte per module in row order.

## Scan an image

```js
import { Scanner } from "open-qr/scan";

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
`Scanner.load`. The package exports `open-qr/generate.wasm` and
`open-qr/scan.wasm`.

Licensed under Apache-2.0.
