// What `typeof` leaves of a type parameter that another test says is not `null` or `undefined`.
export function a<T>(value: T): void {
  if (value === undefined || value === null) {
    return;
  }
  if (typeof value === "number" || typeof value === "bigint") {
    const n: never = value;
  }
  if (typeof value === "number") {
    const n: never = value;
  } else if (typeof value === "bigint") {
    const n: never = value;
  } else {
    const n: never = value;
  }
}
export function b<T>(value: T): void {
  if (typeof value === "number" || typeof value === "bigint") {
    const n: never = value;
  }
}
export function c(value: {}): void {
  if (typeof value === "undefined") {
    const n: string = value;
  }
  if (typeof value === "function") {
    return;
  }
  if (typeof value !== "object") {
    const n: never = value;
  }
}
export function d<T>(value: T & {}): number {
  switch (typeof value) {
    case "object":
      return 1;
  }
}
