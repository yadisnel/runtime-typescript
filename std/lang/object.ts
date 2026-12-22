// The members of `Object` that need nothing of the type of the object (019 `contracts/api-object-function-symbol.md`).

export function is<T>(first: T, second: T): boolean {
  if (typeof first === "number" && typeof second === "number") {
    // The inverses tell 0 from -0, and only a NaN differs from itself.
    return first === second
      ? first !== 0 || 1 / first === 1 / second
      : first !== first && second !== second;
  }
  return first === second;
}
