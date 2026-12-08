import type { Code } from "../scan.js";

export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

interface WasmScanner {
  scan(rgba: Uint8ClampedArray | Uint8Array, width: number, height: number): Omit<Code, "imageData">[];
}

export declare function createScanner(source: WasmSource | Promise<WasmSource>): Promise<WasmScanner>;
