// @threw: Error: no table for 3
function table(size: number): number[] {
  if (size === 3) throw new Error(`no table for ${size}`);
  return [size];
}

export const values = comptime(() => table(3));
