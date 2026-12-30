// The stand-in of the functions of the compiler for `rt:result` (020 FR-003).

export function textOf(value: unknown): string {
  return `${value}`;
}

export function retyped<T, U>(value: T): U {
  return value as unknown as U;
}

export function listOf<T, Made>(values: readonly T[]): Made {
  return values as unknown as Made;
}
