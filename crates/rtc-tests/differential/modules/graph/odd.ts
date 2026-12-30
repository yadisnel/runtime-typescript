import { isEven } from "./even.ts";
import { loaded } from "./log.ts";

loaded("odd");

export function isOdd(n: number): boolean {
  return n !== 0 && isEven(n - 1);
}
