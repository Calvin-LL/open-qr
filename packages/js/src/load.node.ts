import { readFile } from "node:fs/promises";

export type { WasmSource } from "./load.js";

/** Node cannot fetch a file URL, so the binary is read from disk. */
export function loadWasm(url: URL): URL | Promise<BufferSource> {
  return url.protocol === "file:" ? readFile(url) : url;
}
