import { loadWasm } from "#load";
import initWasm, {
  generateQrCode as wasmGenerateQrCode,
  generateQrCodeSequence as wasmGenerateQrCodeSequence,
  generateQrCodeWithPng as wasmGenerateQrCodeWithPng,
  svgToPng,
  type GenerateQrCodeInput,
  type InitInput,
  type QrCode,
  type QrCodeDetails,
  type QrCodeSequence,
  type QrCodeWithPng,
} from "./wasm/oqr_generate.js";

export * from "./wasm/oqr_generate.js";
export { isDark } from "./bitMatrix.js";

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

/** A code generated with `details: true`. */
export interface DetailedQrCode extends QrCode {
  details: QrCodeDetails;
}

/** A sequence generated with `details: true`. */
export interface DetailedQrCodeSequence extends QrCodeSequence {
  symbols: DetailedQrCode[];
}

/** A code and its PNG generated with `details: true`. */
export interface DetailedQrCodeWithPng extends QrCodeWithPng {
  qrCode: DetailedQrCode;
}

/**
 * Generates one code: its `svg`, its `bitMatrix` and what the encoder chose
 * for it. Throws when the message cannot be encoded.
 */
export function generateQrCode(input: GenerateQrCodeInput, options: GenerateOptions & WithDetails): DetailedQrCode;
export function generateQrCode(input: GenerateQrCodeInput, options?: GenerateOptions): QrCode;
export function generateQrCode(input: GenerateQrCodeInput, options?: GenerateOptions): QrCode {
  return wasmGenerateQrCode(input, options?.details ?? false);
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
  return wasmGenerateQrCodeSequence(input, symbolCount, options?.details ?? false);
}

/**
 * The code together with a PNG of it, `imageSize` pixels wide, or at the
 * SVG's own size when left out.
 */
export function generateQrCodeWithPng(
  input: GenerateQrCodeInput,
  imageSize: number | undefined,
  options: GenerateOptions & WithDetails,
): DetailedQrCodeWithPng;
export function generateQrCodeWithPng(
  input: GenerateQrCodeInput,
  imageSize?: number,
  options?: GenerateOptions,
): QrCodeWithPng;
export function generateQrCodeWithPng(
  input: GenerateQrCodeInput,
  imageSize?: number,
  options?: GenerateOptions,
): QrCodeWithPng {
  return wasmGenerateQrCodeWithPng(input, imageSize, options?.details ?? false);
}

/**
 * A PNG of a code that was already generated, such as a symbol of a
 * sequence, `imageSize` pixels wide, or at the SVG's own size when left
 * out.
 */
export function qrCodeToPng(qrCode: Pick<QrCode, "svg">, imageSize?: number): Uint8Array {
  return svgToPng(qrCode.svg, imageSize);
}
