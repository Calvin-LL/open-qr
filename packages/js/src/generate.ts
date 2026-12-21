import { loadWasm, type WasmSource } from "#load";
import type { ImageDataLike } from "./image.js";
import { svgToPng, type AlphaChannel } from "./raster.js";
import initWasm, {
  generateQrCode,
  generateQrCodeSequence,
  type EncodingOptions,
  type Fnc1,
  type InputSegment,
  type QrCodeBuilder,
  type QrCodeDetails,
  type StructuredAppend,
  type StyleOverrides,
  type SvgOptions,
  type Image as WasmImage,
  type QrCode as WasmQrCode,
} from "./wasm/open_qr_generate.js";

export type { WasmSource } from "#load";
export type { ImageDataLike } from "./image.js";
export { loadRasterizer, svgAlpha, type AlphaChannel } from "./raster.js";
export type {
  BitMatrix,
  Color,
  ColoringStyle,
  CornerRadius,
  EncodedSegment,
  ErrorCorrectionLevel,
  Fillet,
  FilletCorner,
  Fnc1,
  ImageRect,
  KanjiMode,
  MaskPattern,
  ModuleNeighborStyle,
  QrCodeDetails,
  Rects,
  RotatingShapeStyleOverrides as RotatingShapeStyle,
  SegmentMode,
  Segmentation,
  ShapeStyleOverrides as ShapeStyle,
  Square,
  StructuredAppend,
  StyleBase,
  StyleOverrides as Style,
  SvgOptions,
  Version,
} from "./wasm/open_qr_generate.js";

/** The side of a PNG when none is given, in pixels. */
const DEFAULT_PNG_SIZE = 512;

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

/** An image given as SVG markup, which is inlined into the code. */
export interface SvgCenterImage extends CenterImageBase {
  svg: string;
  /**
   * Where the image is opaque, which decides the modules it hides.
   * `await svgAlpha(svg)` renders the SVG to find out.
   */
  alpha: AlphaChannel;
}

/** An image given as pixels, such as the `ImageData` of a canvas. It goes in the code as a PNG. */
export interface PixelCenterImage extends CenterImageBase {
  pixels: ImageDataLike;
}

/**
 * An image the SVG links to by URL. `toPng` leaves it out unless it is a
 * data URL.
 */
export interface LinkedCenterImage extends CenterImageBase {
  url: string;
  /** Width of the image in pixels. */
  width: number;
  /** Height of the image in pixels. */
  height: number;
  /**
   * The alpha channel of the image at `width` by `height`, one byte a pixel,
   * row by row. Left out, the whole rectangle of the image is cleared.
   */
  alpha?: Uint8ClampedArray | Uint8Array;
}

/**
 * An image in the middle of a code. It is drawn only as large as the code
 * can take and still scan, so a higher error correction level leaves it more
 * room. A small code at a low level may have no room at all: the image is
 * then left out.
 */
export type CenterImage = SvgCenterImage | PixelCenterImage | LinkedCenterImage;

export interface GenerateOptions extends EncodingOptions {
  /** How each part of the code is drawn: a base style and what to change in it. */
  style?: StyleOverrides;
  /** An image in the middle of the code. */
  image?: CenterImage;
  /** How the SVG is written. */
  svg?: SvgOptions;
  /** Marks the message as GS1 or AIM formatted data. */
  fnc1?: Fnc1;
  /**
   * Makes the code one part of a message spread over several codes.
   * `Generator.generateSequence` splits a message and fills this in.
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
   * The code as a PNG of `size` by `size` pixels, 1 to 16384. Defaults to
   * 512. Browsers draw it on a canvas. Where there is none, the first call
   * loads a WebAssembly renderer (see `loadRasterizer`).
   */
  toPng(size: number = DEFAULT_PNG_SIZE): Promise<Uint8Array> {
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
      return { auto: segment.text };
    case "numeric":
      return { numeric: segment.text };
    case "alphanumeric":
      return { alphanumeric: segment.text };
    case "kanji":
      return { kanji: segment.text };
    case "hanzi":
      return { hanzi: segment.text };
    case "byte":
      return { byte: segment.bytes };
    case "eci":
      return { eci: segment.eci };
  }
}

function toBuilder(data: QrData, options: GenerateOptions): QrCodeBuilder {
  const { style, image: _image, svg, fnc1, structuredAppend, details: _details, ...encoding } = options;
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
  };
}

/** `bytes` as the plain `Uint8Array` the binary takes, without a copy. */
function toUint8Array(bytes: Uint8ClampedArray | Uint8Array): Uint8Array {
  return bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

/** What the binary takes for a center image: the image, and its alpha channel or its pixels. */
function toWasmImage(image: CenterImage | undefined): [WasmImage?, Uint8Array?] {
  if (!image) {
    return [];
  }
  const { maxSize, margin } = image;
  if ("svg" in image) {
    const { svg, alpha } = image;
    if (!alpha) {
      throw new Error("An SVG image needs its alpha channel: pass `alpha: await svgAlpha(svg)`");
    }
    return [{ svg, width: alpha.width, height: alpha.height, maxSize, margin }, toUint8Array(alpha.data)];
  }
  if ("url" in image) {
    const { url, width, height, alpha } = image;
    return [{ url, width, height, maxSize, margin }, alpha && toUint8Array(alpha)];
  }
  const { data, width, height } = image.pixels;
  return [{ width, height, maxSize, margin }, toUint8Array(data)];
}

let binary: Promise<unknown> | undefined;

/**
 * Generates QR codes.
 *
 * ```ts
 * const generator = await Generator.load();
 * const { svg } = generator.generate("https://example.com");
 * ```
 */
export class Generator {
  private constructor() {}

  /**
   * Loads the generator's WebAssembly binary. It is loaded once and every
   * generator shares it, so later calls ignore `source`. A load that failed
   * can be tried again.
   *
   * Without an argument the binary is loaded from next to this file, which
   * works in Node and with bundlers that understand
   * `new URL(..., import.meta.url)`. Otherwise pass its URL (the package
   * exports it as `oqr/generate.wasm`), its bytes, or a compiled module.
   */
  static async load(source?: WasmSource | Promise<WasmSource>): Promise<Generator> {
    binary ??= initWasm({
      module_or_path: source ?? loadWasm(new URL("./wasm/open_qr_generate_bg.wasm", import.meta.url)),
    });
    const loading = binary;
    try {
      await loading;
    } catch (error) {
      // a retry may already have taken its place
      if (binary === loading) {
        binary = undefined;
      }
      throw error;
    }
    return new Generator();
  }

  /**
   * Generates one code for `data`: its `svg`, its `matrix`, `toPng()` and
   * what the encoder chose for it. Throws when the message cannot be encoded.
   */
  generate(data: QrData, options: GenerateOptions & WithDetails): DetailedQrCode;
  generate(data: QrData, options?: GenerateOptions): QrCode;
  generate(data: QrData, options: GenerateOptions = {}): QrCode {
    const [image, imageBytes] = toWasmImage(options.image);
    return new QrCode(generateQrCode(toBuilder(data, options), image, imageBytes, options.details ?? false));
  }

  /**
   * Splits `data` over `count` QR codes (at most 16) of the same version.
   * Each code says where it sits in the message with `structuredAppend`, and
   * a `ScannedSequence` from `oqr/scan` puts the scanned codes back
   * together.
   */
  generateSequence(data: QrData, count: number, options: SequenceOptions & WithDetails): DetailedQrCode[];
  generateSequence(data: QrData, count: number, options?: SequenceOptions): QrCode[];
  generateSequence(data: QrData, count: number, options: SequenceOptions = {}): QrCode[] {
    const [image, imageBytes] = toWasmImage(options.image);
    return generateQrCodeSequence(toBuilder(data, options), count, image, imageBytes, options.details ?? false).map(
      (code) => new QrCode(code),
    );
  }
}
