import { loadWasm, type WasmSource } from "#load";
import initWasm, { svgAlpha as wasmSvgAlpha, svgToPng as wasmSvgToPng } from "./wasm/open_qr_raster.js";

/** The alpha channel of an image, one byte a pixel, row by row. */
export interface AlphaChannel {
  data: Uint8ClampedArray | Uint8Array;
  width: number;
  height: number;
}

interface Size {
  width: number;
  height: number;
}

/**
 * The longest side a canvas is trusted with. Some browsers draw nothing on a
 * larger one, without an error.
 */
const MAX_CANVAS_SIZE = 4096;
/** Pixels along the longer side of the rendering that says where an SVG image is opaque. */
const SVG_ALPHA_SIZE = 256;

let binary: Promise<unknown> | undefined;

/**
 * Loads the WebAssembly binary that draws SVG where the platform cannot:
 * outside browsers, in workers that cannot decode SVG, and for PNGs wider
 * than 4096 pixels. `toPng` and `svgAlpha` load it themselves when they need
 * it, so call this only to load it ahead of time or from somewhere else. It
 * is loaded once, so later calls ignore `source`. A load that failed can be
 * tried again.
 *
 * Without an argument the binary is loaded from next to this file. Otherwise
 * pass its URL (the package exports it as `oqr/raster.wasm`), its bytes, or
 * a compiled module.
 */
export async function loadRasterizer(source?: WasmSource | Promise<WasmSource>): Promise<void> {
  binary ??= initWasm({
    module_or_path: source ?? loadWasm(new URL("./wasm/open_qr_raster_bg.wasm", import.meta.url)),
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
}

/** An SVG document as something a canvas can draw, with its own size. */
async function decodeSvg(svg: string): Promise<{ image: CanvasImageSource; size: Size }> {
  const blob = new Blob([svg], { type: "image/svg+xml" });
  if (typeof Image === "undefined") {
    // in a worker, where only some browsers decode SVG
    const image = await createImageBitmap(blob);
    return { image, size: image };
  }
  const image = new Image();
  const url = URL.createObjectURL(blob);
  try {
    image.src = url;
    await image.decode();
  } finally {
    URL.revokeObjectURL(url);
  }
  return { image, size: { width: image.naturalWidth, height: image.naturalHeight } };
}

/**
 * Draws `svg` on a canvas of the size `fit` gives for the SVG's own size,
 * and returns what `read` makes of it. Returns `undefined` where the
 * platform cannot do that, for the WebAssembly renderer to take over.
 */
async function onCanvas<T>(
  svg: string,
  fit: (size: Size) => Size,
  read: (context: OffscreenCanvasRenderingContext2D) => T | Promise<T>,
): Promise<T | undefined> {
  if (typeof OffscreenCanvas === "undefined") {
    return undefined;
  }
  try {
    const { image, size } = await decodeSvg(svg);
    if (!(size.width > 0 && size.height > 0)) {
      return undefined;
    }
    const { width, height } = fit(size);
    const context = new OffscreenCanvas(width, height).getContext("2d");
    if (!context) {
      return undefined;
    }
    context.drawImage(image, 0, 0, width, height);
    return await read(context);
  } catch {
    return undefined;
  }
}

/** The SVG of a code as a PNG of `size` by `size` pixels. */
export async function svgToPng(svg: string, size: number): Promise<Uint8Array> {
  if (Number.isInteger(size) && size >= 1 && size <= MAX_CANVAS_SIZE) {
    // browsers disagree about the size of an SVG that has only a viewBox
    const sized = svg.replace("<svg ", `<svg width="${size}" height="${size}" `);
    const png = await onCanvas(
      sized,
      () => ({ width: size, height: size }),
      async (context) => {
        const blob = await context.canvas.convertToBlob({ type: "image/png" });
        return new Uint8Array(await blob.arrayBuffer());
      },
    );
    if (png) {
      return png;
    }
  }
  await loadRasterizer();
  return wasmSvgToPng(svg, size);
}

/**
 * Renders an SVG image to learn where it is opaque, for the `alpha` of an
 * `SvgCenterImage`. Throws when the SVG cannot be drawn or draws nothing.
 *
 * Browsers draw it on a canvas. Elsewhere the rendering has no fonts, so
 * convert text to paths.
 */
export async function svgAlpha(svg: string): Promise<AlphaChannel> {
  const alpha = await onCanvas(
    svg,
    ({ width, height }) => {
      const scale = SVG_ALPHA_SIZE / Math.max(width, height);
      return {
        width: Math.max(1, Math.round(width * scale)),
        height: Math.max(1, Math.round(height * scale)),
      };
    },
    (context) => {
      const { width, height } = context.canvas;
      const { data: rgba } = context.getImageData(0, 0, width, height);
      const data = new Uint8Array(width * height);
      let drawn = false;
      for (let pixel = 0; pixel < data.length; pixel++) {
        data[pixel] = rgba[pixel * 4 + 3];
        drawn ||= data[pixel] !== 0;
      }
      // an empty rendering gets its error from the WebAssembly renderer
      return drawn ? { data, width, height } : undefined;
    },
  );
  if (alpha) {
    return alpha;
  }
  await loadRasterizer();
  const rendered = wasmSvgAlpha(svg);
  try {
    return { data: rendered.data, width: rendered.width, height: rendered.height };
  } finally {
    rendered.free();
  }
}
