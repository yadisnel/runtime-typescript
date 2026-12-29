import { loaded } from "./log.ts";
import { isOdd } from "./odd.ts";

loaded("even");

export function isEven(n: number): boolean {
  return n === 0 || isOdd(n - 1);
}
