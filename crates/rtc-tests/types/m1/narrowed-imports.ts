// @filename: main.ts
import { drop, fixed, held } from "./held.ts";
export function tested(): number {
  if (held) {
    drop();
    return held.length;
  }
  return held.length;
}
export function returned(): string {
  if (held === undefined) {
    return "";
  }
  return held.toUpperCase();
}
export function captured(): (() => number)[] {
  if (held === undefined || fixed === undefined) {
    return [];
  }
  return [() => held.length, () => fixed.length];
}
// @filename: held.ts
export let held: string | undefined = "held";
export const fixed: string | undefined = [1].length > 0 ? "fixed" : undefined;
export function drop(): void {
  held = undefined;
}
