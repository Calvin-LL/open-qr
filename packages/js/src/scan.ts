import { loadWasm } from "#load";
import { createScanner } from "./wasm/open_qr_scan.js";

/** Where the WebAssembly binary comes from: its URL, its bytes, or a compiled module. */
export type WasmSource = string | URL | Request | Response | BufferSource | WebAssembly.Module;

export interface ImageDataLike {
  data: Uint8ClampedArray | Uint8Array;
  width: number;
  height: number;
}

export type ImageSource =
  | ImageDataLike
  | ImageData
  | HTMLCanvasElement
  | HTMLImageElement
  | CanvasImageSource;

interface ScratchCanvas {
  canvas: OffscreenCanvas;
  ctx: OffscreenCanvasRenderingContext2D;
}

function getImageData(input: ImageSource, getScratch?: () => ScratchCanvas | undefined): ImageDataLike {
  // If it's already ImageData or ImageDataLike, return it directly
  if (typeof ImageData !== "undefined" && input instanceof ImageData) {
    return {
      data: input.data,
      width: input.width,
      height: input.height,
    };
  } else if ("data" in input && "width" in input && "height" in input) {
    return {
      data: input.data,
      width: input.width,
      height: input.height,
    };
  } else if (
    (typeof HTMLCanvasElement !== "undefined" && input instanceof HTMLCanvasElement) ||
    (typeof OffscreenCanvas !== "undefined" && input instanceof OffscreenCanvas)
  ) {
    const ctx = input.getContext("2d");
    if (!ctx) {
      throw new Error("Cannot get 2D context from canvas");
    }
    // @ts-ignore
    const imageData = ctx.getImageData(0, 0, input.width, input.height);
    return {
      data: imageData.data,
      width: imageData.width,
      height: imageData.height,
    };
  } else {
    try {
      // @ts-ignore
      const width = input.naturalWidth || input.videoWidth || input.width;
      // @ts-ignore
      const height = input.naturalHeight || input.videoHeight || input.height;
      let canvas: OffscreenCanvas;
      let ctx: OffscreenCanvasRenderingContext2D | null;
      const scratch = getScratch ? getScratch() : undefined;
      if (scratch) {
        canvas = scratch.canvas;
        ctx = scratch.ctx;
        if (canvas.width !== width || canvas.height !== height) {
          canvas.width = width;
          canvas.height = height;
        } else {
          ctx.clearRect(0, 0, width, height);
        }
      } else {
        canvas = new OffscreenCanvas(width, height);
        ctx = canvas.getContext("2d", { willReadFrequently: true });
      }
      if (!ctx) {
        throw new Error("Cannot get 2D context from canvas");
      }
      ctx.drawImage(input, 0, 0);
      const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
      return {
        data: imageData.data,
        width: imageData.width,
        height: imageData.height,
      };
    } catch (error) {
      throw new Error(`Unsupported image source type ${input}`, {
        cause: error,
      });
    }
  }
}

/** Pixels of one byte each, such as the Y plane of a camera frame. */
export interface GrayImage {
  data: Uint8ClampedArray | Uint8Array;
  width: number;
  height: number;
  /**
   * How many bytes after a row the next one starts. Defaults to `width`,
   * for rows without padding. The last row may stop after its `width`
   * pixels.
   */
  rowStride?: number;
}

export const MODULE_ROLE = {
  unset: 0,
  finder: 1,
  timing: 2,
  alignment: 3,
  format: 4,
  version: 5,
  darkModule: 6,
  terminator: 7,
  padding: 8,
  errorCorrection: 9,
  remainder: 10,
  segmentBase: 1000,
} as const;

export interface ModuleRoles {
  readonly dimension: number;
  readonly data: Uint16Array;
}

/** A position in the scanned image, in pixels from its top left corner. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

export type ErrorCorrectionLevel = "low" | "medium" | "quartile" | "high";

/** One QR code found in an image. */
export interface Code {
  /** The message as text. Bytes in Shift JIS, GB18030 and other charsets are converted. */
  readonly text: string;
  /** The message as the bytes the code holds, before any charset conversion. */
  readonly bytes: Uint8Array;
  /**
   * The corners of the code: top left, top right, bottom right and bottom
   * left, as the code itself is oriented.
   */
  readonly corners: Point[];
  /** The version of the code, 1 to 40, which sets its size. */
  readonly version: number;
  readonly errorCorrectionLevel: ErrorCorrectionLevel;
  /** The mask the code was written with, 0 to 7. */
  readonly maskPattern: number;
  /**
   * Set when the code is one part of a message split over several codes.
   * Codes of the same message share `total` and `parity`. Join their `text`
   * in `index` order to get the message back.
   */
  readonly structuredAppend?: StructuredAppend;
  /** Set when the code marks its message as GS1 or AIM formatted data. */
  readonly fnc1?: Fnc1;
  /** Only when the scan asked for details. */
  readonly details?: CodeDetails;
}

/** A code scanned with `details: true`. */
export interface DetailedCode extends Code {
  readonly details: CodeDetails;
}

/**
 * The modules of a code, one byte each, row by row: the module in column `x`
 * of row `y` is `data[y * dimension + x]`, 1 when dark and 0 when light.
 */
export interface BitMatrix {
  /** Number of modules along one side. */
  readonly dimension: number;
  readonly data: Uint8Array;
}

/** What `details: true` adds to a scanned code. */
export interface CodeDetails {
  /** The stretches of the data bit stream, in order. */
  readonly segments: Segment[];
  /** The modules as they were sampled from the image. */
  readonly bitMatrix: BitMatrix;
  /** What each module is for: a `MODULE_ROLE` value per module. */
  readonly moduleRoles: ModuleRoles;
  /** The RGBA pixels the code was found in. Not set by `scanGray`. */
  readonly imageData?: ImageDataLike;
}

/**
 * The FNC1 marker of a code. `"gs1"` is FNC1 in first position. `aim` is the
 * application indicator of FNC1 in second position: 0 to 99 for a two digit
 * number, or 100 plus the ASCII code of a letter.
 */
export type Fnc1 = "gs1" | { readonly aim: number };

export interface StructuredAppend {
  /** Position of this code in the sequence, starting at 0. */
  readonly index: number;
  /** How many codes the sequence has, up to 16. */
  readonly total: number;
  /** Every byte of the whole message XORed together. */
  readonly parity: number;
}

export type SegmentMode =
  | "numeric"
  | "alphanumeric"
  | "byte"
  | "kanji"
  | "hanzi"
  | "eci"
  | "fnc1"
  | "structured-append";

/**
 * One stretch of the data bit stream, from its mode indicator to its last
 * bit. The headers that carry no text (ECI, FNC1 and Structured Append) are
 * segments too, so together the segments cover every bit up to the
 * terminator, and `moduleRoles` marks the modules of each.
 */
export interface Segment {
  readonly mode: SegmentMode;
  /**
   * The text of a data segment or the charset name of an ECI. Empty for FNC1
   * and Structured Append, whose values are on the code.
   */
  readonly text: string;
  /** The first bit of the segment, which starts its mode indicator. */
  readonly startBit: number;
  /** The bit after the last one of the segment. */
  readonly endBit: number;
  /** The assignment number of an `eci` segment. */
  readonly eci?: number;
  /** The application indicator of an `fnc1` segment in second position. */
  readonly applicationIndicator?: number;
}

/**
 * How hard the scanner works on difficult, distorted, or empty frames.
 * Defaults to `"high"`.
 */
export type Effort = "low" | "medium" | "high";

export interface ScanOptions {
  /** How hard the scanner works before giving up on a frame. Defaults to `"high"`. */
  effort?: Effort;
  /**
   * Also report the segments, the sampled modules and the role of each
   * module, as `details` on every code. Off by default, because most apps
   * only need the message.
   */
  details?: boolean;
}

interface WithDetails {
  details: true;
}

/**
 * Collects the scanned codes of one message that was split over several
 * codes, in any order and from any number of scans, and joins them once
 * every part has been seen.
 */
export class ScannedSequence {
  private parts: (Code | undefined)[] = [];
  private sharedParity?: number;

  /** Starts with `codes`, as if each had been passed to `add`. */
  constructor(codes: Iterable<Code> = []) {
    for (const code of codes) {
      this.add(code);
    }
  }

  /**
   * Takes one scanned code and returns whether it is a part of this
   * message. That is `false` for a code that is not part of a split
   * message, and for a part of another message than the one the first part
   * belonged to. A part that was already added is kept as it was.
   */
  add(code: Code): boolean {
    const header = code.structuredAppend;
    if (!header || header.index < 0 || header.index >= header.total) {
      return false;
    }
    if (this.parts.length === 0) {
      this.sharedParity = header.parity;
      this.parts = new Array<Code | undefined>(header.total).fill(undefined);
    } else if (this.parts.length !== header.total || this.sharedParity !== header.parity) {
      return false;
    }
    this.parts[header.index] ??= code;
    return true;
  }

  /** How many codes the message was split over, once a part has arrived. */
  get total(): number | undefined {
    return this.parts.length || undefined;
  }

  /** The byte every part carries to identify the message, once a part has arrived. */
  get parity(): number | undefined {
    return this.sharedParity;
  }

  /** The positions, starting at 0, of the parts still to be scanned. */
  get missing(): number[] {
    return this.parts.flatMap((part, index) => (part ? [] : [index]));
  }

  /** Whether every part has arrived. */
  get isComplete(): boolean {
    return this.complete() !== undefined;
  }

  /** The whole message as text, once every part has arrived. */
  get text(): string | undefined {
    return this.complete()
      ?.map((part) => part.text)
      .join("");
  }

  /** The whole message as the bytes the codes hold, once every part has arrived. */
  get bytes(): Uint8Array | undefined {
    const parts = this.complete();
    if (!parts) {
      return undefined;
    }
    const bytes = new Uint8Array(parts.reduce((length, part) => length + part.bytes.length, 0));
    let offset = 0;
    for (const part of parts) {
      bytes.set(part.bytes, offset);
      offset += part.bytes.length;
    }
    return bytes;
  }

  /** Forgets every part, to collect another message. */
  clear(): void {
    this.parts = [];
    this.sharedParity = undefined;
  }

  private complete(): Code[] | undefined {
    const present = this.parts.filter((part) => part !== undefined);
    return present.length > 0 && present.length === this.parts.length ? present : undefined;
  }
}

export class Scanner {
  private scratch?: ScratchCanvas;

  private constructor(private wasm: Awaited<ReturnType<typeof createScanner>>) {}

  /**
   * Loads the scanner's WebAssembly binary, which includes its detector
   * and super-resolution networks. Every scanner has its own memory, so
   * several can run side by side, for example one per worker.
   *
   * Without an argument the binary is loaded from next to this file, which
   * works in Node and with bundlers that understand
   * `new URL(..., import.meta.url)`. Otherwise pass its URL (the package
   * exports it as `open-qr/scan.wasm`), its bytes, or a compiled module.
   */
  static async load(source?: WasmSource | Promise<WasmSource>): Promise<Scanner> {
    const wasm = await createScanner(
      source ?? loadWasm(new URL("./wasm/open_qr_scan_bg.wasm", import.meta.url)),
    );
    return new Scanner(wasm);
  }

  private getScratchCanvas(): ScratchCanvas | undefined {
    if (!this.scratch && typeof OffscreenCanvas !== "undefined") {
      const canvas = new OffscreenCanvas(1, 1);
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      if (ctx) {
        this.scratch = { canvas, ctx };
      }
    }
    return this.scratch;
  }

  /**
   * Finds and decodes every QR code in an image, a canvas, a video frame or
   * raw RGBA pixels.
   */
  scan(input: ImageSource, options: ScanOptions & WithDetails): DetailedCode[];
  scan(input: ImageSource, options?: ScanOptions): Code[];
  scan(input: ImageSource, options?: ScanOptions): Code[] {
    const imageData = getImageData(input, () => this.getScratchCanvas());
    const codes = this.wasm.scan(
      imageData.data,
      imageData.width,
      imageData.height,
      options?.effort,
      options?.details ?? false,
    );
    return codes.map((code) => (code.details ? { ...code, details: { ...code.details, imageData } } : code));
  }

  /** Finds and decodes every QR code in pixels of one byte each. */
  scanGray(image: GrayImage, options: ScanOptions & WithDetails): DetailedCode[];
  scanGray(image: GrayImage, options?: ScanOptions): Code[];
  scanGray(image: GrayImage, options?: ScanOptions): Code[] {
    return this.wasm.scanGray(
      image.data,
      image.width,
      image.height,
      image.rowStride ?? image.width,
      options?.effort,
      options?.details ?? false,
    );
  }
}
