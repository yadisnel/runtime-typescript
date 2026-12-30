import { useMemo } from "react";
export function useTotal(prices: number[]): number {
  return useMemo(() => prices.length * 2, [prices]);
}
