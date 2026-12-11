import { isEven } from "./even";

export const label = "odd and even import each other";

export function isOdd(n: number): boolean {
  return n === 0 ? false : isEven(n - 1);
}
