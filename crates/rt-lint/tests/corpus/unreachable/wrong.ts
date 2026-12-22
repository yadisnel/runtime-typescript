export function a(n: number): number {
  return n;
  n += 1; // finds lint::unreachable
  n += 2;
}
export function b(n: number): number {
  if (n > 1) {
    return 1;
  } else {
    throw new Error("small");
  }
  return 2; // finds lint::unreachable
}
export function c(list: number[]): number {
  let sum = 0;
  for (const n of list) {
    if (n > 3) {
      continue;
      sum += 1; // finds lint::unreachable
    }
    sum += n;
    break;
    sum += 2; // finds lint::unreachable
  }
  return sum;
}
export function d(n: number): number {
  switch (n) {
    case 1:
      return 1;
      n += 1; // finds lint::unreachable
    default:
      return n;
  }
}
export function e(run: () => number): number {
  try {
    return run();
  } catch {
    return 0;
  }
  return 1; // finds lint::unreachable
}
