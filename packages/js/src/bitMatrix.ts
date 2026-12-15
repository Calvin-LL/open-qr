/**
 * The modules of a code, one bit each, row by row: module `i` is bit
 * `i % 8`, counted from the lowest, of byte `i / 8`. A set bit is a dark
 * module.
 */
export interface BitMatrix {
  /** Number of modules along one side. */
  readonly dimension: number;
  readonly data: Uint8Array;
}

/** Whether the module in column `x` of row `y` is dark. Modules outside the matrix are light. */
export function isDark(matrix: BitMatrix, x: number, y: number): boolean {
  const { dimension, data } = matrix;
  if (x < 0 || y < 0 || x >= dimension || y >= dimension) {
    return false;
  }
  const index = y * dimension + x;
  return ((data[index >> 3]! >> (index & 7)) & 1) === 1;
}
