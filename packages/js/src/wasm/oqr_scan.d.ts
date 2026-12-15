import type { Code, CodeDetails, Effort } from "../scan.js";

export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

/** A code as the binary returns it: with details only when the call asked, and never their `imageData`. */
interface WasmCode extends Code {
  details?: Omit<CodeDetails, "imageData">;
}

interface WasmScanner {
  scan(
    rgba: Uint8ClampedArray | Uint8Array,
    width: number,
    height: number,
    effort: Effort | undefined,
    details: boolean,
  ): WasmCode[];
  scanGray(
    gray: Uint8ClampedArray | Uint8Array,
    width: number,
    height: number,
    rowStride: number,
    effort: Effort | undefined,
    details: boolean,
  ): WasmCode[];
}

export declare function createScanner(source: WasmSource | Promise<WasmSource>): Promise<WasmScanner>;
