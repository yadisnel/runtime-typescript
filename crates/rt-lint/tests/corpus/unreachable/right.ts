export function a(n: number): number {
  return twice(n);
  function twice(m: number): number {
    return m * 2;
  }
}
export function b(n: number): number {
  if (n > 1) {
    return 1;
  }
  return 2;
}
export function c(run: () => number): number {
  try {
    return run();
  } catch {
    console.log("failed");
  }
  return 1;
}
export function d(n: number): number {
  switch (n) {
    case 1:
      return 1;
    default:
      break;
  }
  return 2;
}
