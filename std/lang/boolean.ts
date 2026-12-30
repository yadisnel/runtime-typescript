// The members of `Boolean` (`contracts/language/api-number-math.md`). The rules for the names are those of `array.ts`.

import { textOf } from "./native.ts";

export function toString(self: boolean): string {
  return textOf(self);
}

export function valueOf(self: boolean): boolean {
  return self;
}

export function toLocaleString(self: boolean): string {
  return textOf(self);
}
