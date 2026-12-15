import { loadWasm } from "#load";
import initWasm, {
  generateQrCode as wasmGenerateQrCode,
  generateQrCodeSequence as wasmGenerateQrCodeSequence,
  svgToPng,
  type GenerateQrCodeInput,
  type InitInput,
  type QrCodeDetails,
  type QrCode as WasmQrCode,
} from "./wasm/oqr_generate.js";

export type * from "./wasm/oqr_generate.js";
export { probeImageSize, removeImage, setImage, setImageSvg, squarePng } from "./wasm/oqr_generate.js";

let ready: Promise<void> | undefined;

async function start(source: InitInput | Promise<InitInput>): Promise<void> {
  await initWasm({ module_or_path: source });
}

/**
 * Loads the generator's WebAssembly binary. Await it once before calling
 * any other function; later calls return the same promise.
 *
 * Without an argument the binary is loaded from next to this file, which
 * works in Node and with bundlers that understand
 * `new URL(..., import.meta.url)`. Otherwise pass its URL (the package
 * exports it as `oqr/generate.wasm`), its bytes, or a compiled module.
 */
export function init(source?: InitInput | Promise<InitInput>): Promise<void> {
  ready ??= start(source ?? loadWasm(new URL("./wasm/oqr_generate_bg.wasm", import.meta.url)));
  return ready;
}

export interface GenerateOptions {
  /**
   * Also report how the code was encoded and where its parts sit in the
   * SVG, as `details` on every code. Off by default, because most apps only
   * draw the code.
   */
  details?: boolean;
}

interface WithDetails {
  details: true;
}

/** One generated QR code. */
export interface QrCode extends WasmQrCode {}
export class QrCode {
  /** Codes come from `generateQrCode` and `generateQrCodeSequence`. */
  constructor(code: WasmQrCode) {
    Object.assign(this, code);
  }

  /**
   * The code as a PNG `size` pixels wide, or at the SVG's own size when left
   * out.
   */
  toPng(size?: number): Uint8Array {
    return svgToPng(this.svg, size);
  }
}

/** A code generated with `details: true`. */
export interface DetailedQrCode extends QrCode {
  details: QrCodeDetails;
}

/**
 * The symbols of one message spread over several QR codes with Structured
 * Append, in the order readers put them back together.
 */
export interface QrCodeSequence {
  symbols: QrCode[];
  /**
   * The byte every symbol carries to identify the message: every byte of it
   * XORed together.
   */
  parity: number;
}

/** A sequence generated with `details: true`. */
export interface DetailedQrCodeSequence extends QrCodeSequence {
  symbols: DetailedQrCode[];
}

/**
 * Generates one code: its `svg`, its `bitMatrix`, `toPng()` and what the
 * encoder chose for it. Throws when the message cannot be encoded.
 */
export function generateQrCode(input: GenerateQrCodeInput, options: GenerateOptions & WithDetails): DetailedQrCode;
export function generateQrCode(input: GenerateQrCodeInput, options?: GenerateOptions): QrCode;
export function generateQrCode(input: GenerateQrCodeInput, options?: GenerateOptions): QrCode {
  return new QrCode(wasmGenerateQrCode(input, options?.details ?? false));
}

/**
 * Splits the message of `input` over `symbolCount` QR codes (at most 16) of
 * the same version with Structured Append. `input.structuredAppend` is
 * ignored: every symbol gets its own.
 */
export function generateQrCodeSequence(
  input: GenerateQrCodeInput,
  symbolCount: number,
  options: GenerateOptions & WithDetails,
): DetailedQrCodeSequence;
export function generateQrCodeSequence(
  input: GenerateQrCodeInput,
  symbolCount: number,
  options?: GenerateOptions,
): QrCodeSequence;
export function generateQrCodeSequence(
  input: GenerateQrCodeInput,
  symbolCount: number,
  options?: GenerateOptions,
): QrCodeSequence {
  const { symbols, parity } = wasmGenerateQrCodeSequence(input, symbolCount, options?.details ?? false);
  return { symbols: symbols.map((symbol) => new QrCode(symbol)), parity };
}
