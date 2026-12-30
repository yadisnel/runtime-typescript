// The values that go through the network and that JSON does not have: `crates/rtc-client/src/props.rs` writes the calls.

/** What a number that JSON would change is there: its text, under this name. */
const NUMBER = "$n";

interface Special {
  readonly $n: string;
}

export function number(value: number | Special | null): number {
  if (typeof value === "number") {
    return value;
  }
  return value === null ? NaN : Number(value.$n);
}

export function isNumber(value: unknown): boolean {
  return typeof value === "number" ||
    typeof value === "bigint" ||
    typeof value === "object" && value !== null && NUMBER in value;
}

/** A number as `JSON.stringify` takes it. */
export function plain(value: number): number | Special {
  return Number.isFinite(value) && !Object.is(value, -0)
    ? value
    : { $n: Object.is(value, -0) ? "-0" : String(value) };
}

/** An integer of 64 bits, or a `bigint`, from what `digits` or the server writes. */
export function integer(value: number | string | Special): bigint {
  return BigInt(typeof value === "object" ? value.$n : value);
}

/** An integer of 64 bits, or a `bigint`: a number when it has the same value, and else its digits. */
export function digits(value: bigint): number | string {
  const near = Number(value);
  return Number.isSafeInteger(near) ? near : String(value);
}

/** A date from its text; `null` is one that is not valid. */
export function date(value: string | null): Date {
  return new Date(value ?? NaN);
}

export function address(value: string): URL {
  return new URL(value);
}

export function bytes(value: string): Uint8Array {
  return Uint8Array.from(atob(value), (one) => one.charCodeAt(0));
}

export function base64(value: Uint8Array): string {
  let text = "";
  for (const one of value) {
    text += String.fromCharCode(one);
  }
  return btoa(text);
}
