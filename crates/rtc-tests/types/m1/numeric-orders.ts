// The order of a number and a bigint, also when a type parameter says that a value is one of them.
export function below<T extends number>(value: T, limit: bigint): boolean {
  return value < limit;
}

export function either<T extends number | bigint, U extends bigint>(value: T, other: U): boolean {
  return value >= other || other > 0;
}

export function text<T extends string>(value: T, limit: bigint): boolean {
  return value < limit;
}

export function maybe<T extends number | string>(value: T, limit: bigint): boolean {
  return value > limit;
}
