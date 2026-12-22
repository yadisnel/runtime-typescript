/** Whether two values are the same key: a NaN is equal to itself. */
export function sameKey<K>(one: K, other: K): boolean {
  return one === other || (one !== one && other !== other);
}

/** The order of two numbers. A NaN comes after any other, so the order is total. */
function orderOfNumbers(one: number, other: number): i32 {
  if (one < other) {
    return -1;
  }
  if (one > other) {
    return 1;
  }
  if (one === other || (one !== one && other !== other)) {
    return 0;
  }
  return one !== one ? 1 : -1;
}

/** The natural order of two values: less than 0, 0 or more than 0. */
export function orderOf<T>(one: T, other: T): i32 {
  if (typeof one === "number" && typeof other === "number") {
    return orderOfNumbers(one, other);
  }
  if (typeof one === "string" && typeof other === "string") {
    return one < other ? -1 : one > other ? 1 : 0;
  }
  if (typeof one === "bigint" && typeof other === "bigint") {
    return one < other ? -1 : one > other ? 1 : 0;
  }
  if (typeof one === "boolean" && typeof other === "boolean") {
    return one === other ? 0 : other ? -1 : 1;
  }
  throw new TypeError("These values have no natural order: give the function that compares them");
}
