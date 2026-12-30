// A default runs only when there is no value, so what it assigns may not have happened after it.

export function key(lists: (readonly [8, 9])[]): 0 | 8 {
  let at: 0 | 1 = 1;
  const [{ [at]: held } = [(at = 0), 9] as const] = lists;
  return held;
}

export function narrowed(sizes: (number | undefined)[]): number {
  let held: string | number = "text";
  const [size = (held = 1)] = sizes;
  return size + held;
}

export function property(options: { size?: number }): number {
  let held: string | number = 2;
  const { size = (held = "text").length } = options;
  return size + held;
}

export function unassigned(sizes: (number | undefined)[]): number {
  let held: number;
  const [size = (held = 1)] = sizes;
  return size + held;
}

export function inside(sizes: (number | undefined)[]): number {
  let held: number;
  const [size = (held = 1) + held] = sizes;
  return size;
}

export function parameter(held: string | number, size: number = (held = 1)): number {
  return size + held;
}
