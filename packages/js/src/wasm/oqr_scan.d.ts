import type { Code, Effort } from "../scan.js";

export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

interface WasmScanner {
  scan(
    rgba: Uint8ClampedArray | Uint8Array,
    width: number,
    height: number,
    effort?: Effort,
  ): Omit<Code, "imageData">[];
  scanGray(
    gray: Uint8ClampedArray | Uint8Array,
    width: number,
    height: number,
    rowStride: number,
    effort?: Effort,
  ): Omit<Code, "imageData">[];
}

export declare function createScanner(source: WasmSource | Promise<WasmSource>): Promise<WasmScanner>;
