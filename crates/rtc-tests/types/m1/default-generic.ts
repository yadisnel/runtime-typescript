// @filename: tools.ts
export default function pick<T>(value: T, test: (one: T) => boolean): T[] {
  return test(value) ? [value] : [];
}
// @filename: use.ts
import pick from "./tools";
const numbers: number[] = pick(1, (one: number) => one > 0);
const texts: string[] = pick("a", (one) => one.length > 0);
const wrong: string[] = pick(1, (one) => one > 0);
