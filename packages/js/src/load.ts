/** Where the WebAssembly binary comes from: its URL, its bytes, or a compiled module. */
export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

/**
 * What the WebAssembly loader is given for a binary that sits next to the
 * package's own files. Browsers and bundlers fetch the URL.
 */
export function loadWasm(url: URL): URL | Promise<BufferSource> {
  return url;
}
