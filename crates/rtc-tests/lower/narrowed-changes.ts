// @filename: main.ts
// Places that a condition narrows and that the code of another function changes: the read of the variable of another
// module throws, and the test of a property does not ask its type.
import { drop, held, restore } from "./held.ts";
class Box {
  item: string | undefined = "item";
  change(): void {
    this.item = "changed";
  }
  tested(): string {
    this.item = undefined;
    this.change();
    return this.item !== undefined ? "changed" : "undefined";
  }
  asked(): number {
    if (this.item === undefined) {
      return 0;
    }
    this.change();
    return this.item.length;
  }
  sure(): number {
    return this.item === undefined ? 0 : this.item.length;
  }
}
function now(): string {
  return String(held);
}
function lost(): string {
  try {
    if (held !== undefined) {
      drop();
      return String(held.length);
    }
  } catch {
    return "thrown";
  }
  return "";
}
export function run(): string {
  if (held === undefined) {
    return "";
  }
  const upper = String(held.length);
  drop();
  const box = new Box();
  const left = now();
  restore();
  return `${upper} ${left} ${lost()} ${box.tested()} ${box.asked()} ${box.sure()}`;
}
// @filename: held.ts
export let held: string | undefined = "held";
export function drop(): void {
  held = undefined;
}
export function restore(): void {
  held = "again";
}
