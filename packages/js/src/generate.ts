import { loadWasm } from "#load";
import initWasm, { type InitInput } from "./wasm/oqr_generate.js";

export * from "./wasm/oqr_generate.js";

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
