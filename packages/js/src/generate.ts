import { loadWasm } from "#load";
import initWasm, {
  generateQrCode as wasmGenerateQrCode,
  generateQrCodeSequence as wasmGenerateQrCodeSequence,
  svgToPng,
  type EncodingOptions,
  type Fnc1,
  type GenerateQrCodeInput,
  type InputSegment,
  type QrCodeDetails,
  type StructuredAppend,
  type StyleInput,
  type SvgOptions,
  type QrCode as WasmQrCode,
} from "./wasm/open_qr_generate.js";

export type {
  BitMatrix,
  Color,
  ColoringStyle,
  CornerRadius,
  EncodedSegment,
  ErrorCorrectionLevel,
  Fnc1,
  KanjiMode,
  MaskPattern,
  ModuleRectNeighborStyle as ModuleNeighborStyle,
  QrCodeDetails,
  ResultFillet as Fillet,
  ResultFilletCorner as FilletCorner,
  ResultImage as ImageRect,
  ResultRects as Rects,
  ResultSquare as Square,
  SegmentKind as SegmentMode,
  Segmentation,
  ShapeStylingOverrides as ShapeStyle,
  ShapeStylingWithRotationOverrides as RotatingShapeStyle,
  StructuredAppend,
  StyleBase,
  StyleInput as Style,
  SvgOptions,
  Version,
} from "./wasm/open_qr_generate.js";

/** Where the WebAssembly binary comes from: its URL, its bytes, or a compiled module. */
export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

let ready: Promise<void> | undefined;

async function start(source: WasmSource | Promise<WasmSource>): Promise<void> {
  await initWasm({ module_or_path: source });
}

/**
 * Loads the generator's WebAssembly binary. Await it once before generating
 * a code; later calls return the same promise.
 *
 * Without an argument the binary is loaded from next to this file, which
 * works in Node and with bundlers that understand
 * `new URL(..., import.meta.url)`. Otherwise pass its URL (the package
 * exports it as `open-qr/generate.wasm`), its bytes, or a compiled module.
 */
export function init(source?: WasmSource | Promise<WasmSource>): Promise<void> {
  ready ??= start(source ?? loadWasm(new URL("./wasm/open_qr_generate_bg.wasm", import.meta.url)));
  return ready;
}

/**
 * One hand-picked stretch of a message.
 *
 * - `auto`: text, split over the modes that make it smallest
 * - `numeric`: the digits 0 to 9
 * - `alphanumeric`: digits, upper case letters, space and `$%*+-./:`
 * - `kanji`: characters of JIS X 0208, which is most Japanese text
 * - `hanzi`: characters of GB2312, which is most simplified Chinese text.
 *   The mode is a Chinese national extension (GB/T 18284), not part of the
 *   QR standard, and most readers outside China cannot read it
 * - `byte`: bytes as they are. Readers take them as UTF-8 when they are
 *   valid UTF-8, unless an `eci` segment before them says otherwise
 * - `eci`: an Extended Channel Interpretation assignment number, 0 to
 *   999999, naming the character set of the `byte` segments after it, for
 *   example 26 for UTF-8, 3 for ISO-8859-1 and 20 for Shift JIS
 */
export type Segment =
  | { mode: "auto" | "numeric" | "alphanumeric" | "kanji" | "hanzi"; text: string }
  | { mode: "byte"; bytes: Uint8Array }
  | { mode: "eci"; eci: number };

/** A message: text, bytes, or segments encoded in the order given. */
export type QrData = string | Uint8Array | readonly Segment[];

interface CenterImageBase {
  /** Width of the image in pixels. */
  width: number;
  /** Height of the image in pixels. */
  height: number;
  /**
   * The widest the image may be, as a fraction of the code's width without
   * its background padding. The image is drawn as large as the code can
   * afford up to this. Defaults to 1.
   */
  maxSize?: number;
  /**
   * Clear space around the image, as a fraction of the code's width
   * without its background padding. Defaults to 0.05.
   */
  margin?: number;
}

/** An image the SVG links to by URL, which may be a data URL. */
export interface LinkedCenterImage extends CenterImageBase {
  url: string;
  /**
   * The alpha channel of the image, one byte per pixel, row by row. Modules
   * are hidden only where the image is opaque. Left out, the whole
   * rectangle of the image is cleared.
   */
  alpha?: Uint8Array;
}

/** An image given as SVG markup, which is inlined into the code. */
export interface InlineCenterImage extends CenterImageBase {
  svg: string;
  /**
   * The alpha channel of the image drawn at `width` by `height`, one byte
   * per pixel, row by row. Modules are hidden only where it is opaque.
   */
  alpha: Uint8Array;
}

/** An image in the middle of a code. */
export type CenterImage = LinkedCenterImage | InlineCenterImage;

export interface GenerateOptions extends EncodingOptions {
  /** How each part of the code is drawn: a base style and what to change in it. */
  style?: StyleInput;
  /** An image in the middle of the code. */
  image?: CenterImage;
  /** How the SVG is written. */
  svg?: SvgOptions;
  /** Marks the message as GS1 or AIM formatted data. */
  fnc1?: Fnc1;
  /**
   * Makes the code one part of a message spread over several codes.
   * `generateQrCodeSequence` splits a message and fills this in.
   */
  structuredAppend?: StructuredAppend;
  /**
   * Also report how the code was encoded and where its parts sit in the
   * SVG, as `details` on the code. Off by default, because most apps only
   * draw the code.
   */
  details?: boolean;
}

/** The options of a sequence, whose codes get their `structuredAppend` from their position. */
export type SequenceOptions = Omit<GenerateOptions, "structuredAppend">;

interface WithDetails {
  details: true;
}

/** One generated QR code. */
interface QrCode extends Readonly<WasmQrCode> {}
class QrCode {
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

export type { QrCode };

/** A code generated with `details: true`. */
export interface DetailedQrCode extends QrCode {
  readonly details: QrCodeDetails;
}

function toInputSegment(segment: Segment): InputSegment {
  switch (segment.mode) {
    case "auto":
      return { text: segment.text };
    case "numeric":
      return { numeric: segment.text };
    case "alphanumeric":
      return { alphanumeric: segment.text };
    case "kanji":
      return { kanji: segment.text };
    case "hanzi":
      return { "nonstandard-hanzi": segment.text };
    case "byte":
      return { byte: segment.bytes };
    case "eci":
      return { eci: segment.eci };
  }
}

function toInput(data: QrData, options: GenerateOptions): GenerateQrCodeInput {
  const { style, image, svg, fnc1, structuredAppend, details: _, ...encoding } = options;
  return {
    data:
      typeof data === "string"
        ? { text: data }
        : data instanceof Uint8Array
          ? { bytes: data }
          : { segments: data.map(toInputSegment) },
    fnc1,
    structuredAppend,
    encoding,
    style,
    svg,
    image: image && { maxImageSize: image.maxSize ?? 1, imageMargin: image.margin ?? 0.05 },
  };
}

/** The picture of a center image, without where it goes in the code. */
function toWasmImage(image: CenterImage | undefined) {
  if (!image) {
    return undefined;
  }
  const { width, height } = image;
  return "svg" in image ? { svg: image.svg, width, height } : { url: image.url, width, height };
}

/**
 * Generates one code for `data`: its `svg`, its `bitMatrix`, `toPng()` and
 * what the encoder chose for it. Throws when the message cannot be encoded.
 */
export function generateQrCode(data: QrData, options: GenerateOptions & WithDetails): DetailedQrCode;
export function generateQrCode(data: QrData, options?: GenerateOptions): QrCode;
export function generateQrCode(data: QrData, options: GenerateOptions = {}): QrCode {
  const { image, details = false } = options;
  return new QrCode(wasmGenerateQrCode(toInput(data, options), toWasmImage(image), image?.alpha, details));
}

/**
 * Splits `data` over `count` QR codes (at most 16) of the same version.
 * Each code says where it sits in the message with `structuredAppend`, and
 * a `ScannedSequence` from `open-qr/scan` puts the scanned codes back together.
 */
export function generateQrCodeSequence(
  data: QrData,
  count: number,
  options: SequenceOptions & WithDetails,
): DetailedQrCode[];
export function generateQrCodeSequence(data: QrData, count: number, options?: SequenceOptions): QrCode[];
export function generateQrCodeSequence(data: QrData, count: number, options: SequenceOptions = {}): QrCode[] {
  const { image, details = false } = options;
  return wasmGenerateQrCodeSequence(toInput(data, options), count, toWasmImage(image), image?.alpha, details).map(
    (code) => new QrCode(code),
  );
}
