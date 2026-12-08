import { resolveObjectURL } from "node:buffer";
import { parentPort } from "node:worker_threads";
import { createWorker } from "qr-scanner/qr-scanner-worker.min.js";

// The npm package ships its decoder as a browser Worker in a Blob URL.
// Run that same source in this Node worker with its two message APIs.
globalThis.self = globalThis;
globalThis.postMessage = message => parentPort.postMessage(message);
globalThis.Worker = class BlobWorker {
  constructor(url) {
    this.source = resolveObjectURL(url).text();
    URL.revokeObjectURL(url);
  }
};
const source = await createWorker().source;
await import("data:text/javascript;base64," + Buffer.from(source).toString("base64"));
self.onmessage({ data: { type: "inversionMode", data: "both" } });
parentPort.on("message", frame => self.onmessage({ data: { type: "decode", data: frame } }));
