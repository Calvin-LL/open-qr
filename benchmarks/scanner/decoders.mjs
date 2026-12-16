import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { Worker } from "node:worker_threads";
import { binarize, Decoder, Detector, grayscale } from "@nuintun/qrcode";
import { scanImageData, ZBarConfigType, ZBarScanner, ZBarSymbolType } from "@undecaf/zbar-wasm";
import zxing from "@zxing/library";
import jsQR from "jsqr";
import decodeQR from "qr/decode.js";
import { ready, scan as scanOpenCV } from "qr-scanner-wechat";
import QrCode from "qrcode-reader";
import initQuircs, { read_qrcodes_from_image_data } from "quircs-wasm/quircs_wasm.js";
import { prepareZXingModule, readBarcodes } from "zxing-wasm/reader";
import { Scanner } from "../../packages/js/dist/scan.js";

function one(text) {
  return typeof text === "string" ? [text] : [];
}

export async function createDecoders() {
  const scanner = await Scanner.load();
  await ready();
  await initQuircs(await readFile(new URL(import.meta.resolve("quircs-wasm/quircs_wasm_bg.wasm"))));
  const wasmBinary = await readFile(new URL(import.meta.resolve("zxing-wasm/reader/zxing_reader.wasm")));
  await prepareZXingModule({ overrides: { wasmBinary }, fireImmediately: true });

  const zbar = await ZBarScanner.create();
  zbar.setConfig(ZBarSymbolType.ZBAR_NONE, ZBarConfigType.ZBAR_CFG_ENABLE, 0);
  zbar.setConfig(ZBarSymbolType.ZBAR_QRCODE, ZBarConfigType.ZBAR_CFG_ENABLE, 1);
  zbar.enableCache(false);
  const reader = new zxing.QRCodeReader();
  const hints = new Map([[zxing.DecodeHintType.TRY_HARDER, true]]);
  function zxingJS({ width, height, data }) {
    const gray = new Uint8ClampedArray(width * height);
    for (let i = 0; i < gray.length; i++) {
      gray[i] = (data[4 * i] + 2 * data[4 * i + 1] + data[4 * i + 2]) >>> 2;
    }
    const source = new zxing.RGBLuminanceSource(gray, width, height);
    try {
      return [reader.decode(new zxing.BinaryBitmap(new zxing.HybridBinarizer(source)), hints).getText()];
    } catch (error) {
      if (error instanceof zxing.NotFoundException || error instanceof zxing.FormatException ||
        error instanceof zxing.ChecksumException) return [];
      throw error;
    }
  }

  const detector = new Detector();
  const decoder = new Decoder();
  function nuintun(frame) {
    const candidates = detector.detect(binarize(grayscale(frame), frame.width, frame.height));
    const texts = [];
    let candidate = candidates.next();
    while (!candidate.done) {
      let decoded = false;
      try {
        texts.push(decoder.decode(candidate.value.matrix).content);
        decoded = true;
      } catch {
        // This API signals an undecodable candidate by throwing.
      }
      candidate = candidates.next(decoded);
    }
    return texts;
  }

  function paulmillr(frame) {
    try {
      return [decodeQR(frame, { effort: Infinity, timeLimit: Infinity })];
    } catch (error) {
      if (["finder", "alignment", "dimension", "format", "timing", "version", "rs", "data"].includes(error.message)) return [];
      throw error;
    }
  }

  const legacy = new QrCode();
  const utf8 = new TextDecoder();
  const worker = new Worker(new URL("nimiq-worker.mjs", import.meta.url));
  async function nimiq(frame) {
    const reply = once(worker, "message");
    worker.postMessage(frame, [frame.data.buffer]);
    const [message] = await reply;
    return one(message.data);
  }

  return {
    readers: {
      "open-qr": async frame => (scanner.scan(frame)).map(code => code.text),
      "qr-scanner-wechat": async frame => one((await scanOpenCV(frame)).text),
      "zxing-wasm": async frame => (await readBarcodes(frame, { formats: ["QRCode"], textMode: "Plain" })).map(code => code.text),
      "@undecaf/zbar-wasm": async frame => (await scanImageData(frame, zbar)).map(code => code.decode()),
      "quircs-wasm": frame => read_qrcodes_from_image_data(frame, true)
        .filter(code => code.data.content).map(code => utf8.decode(Uint8Array.from(code.data.content.payload))),
      "@zxing/library": zxingJS,
      "@nuintun/qrcode": nuintun,
      qr: paulmillr,
      jsqr: frame => one(jsQR(frame.data, frame.width, frame.height)?.data),
      "qr-scanner": nimiq,
      "qrcode-reader": frame => {
        legacy.decode(frame);
        return one(legacy.result?.result);
      },
    },
    async close() {
      await worker.terminate();
      zbar.destroy();
    },
  };
}
