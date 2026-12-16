/**
 * Both halves of the library as namespaces. An app that needs only one of
 * them should import `open-qr/generate` or `open-qr/scan` instead, so the other
 * half's WebAssembly binary is never referenced.
 */
export * as generate from "./generate.js";
export * as scan from "./scan.js";
