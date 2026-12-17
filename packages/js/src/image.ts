/** Pixels of 4 bytes each, red, green, blue, then alpha, row by row, such as an `ImageData`. */
export interface ImageDataLike {
  data: Uint8ClampedArray | Uint8Array;
  width: number;
  height: number;
}
