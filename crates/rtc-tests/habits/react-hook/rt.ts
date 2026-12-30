import { computed } from "rt:ui";
export function useTotal(prices: number[]): () => number {
  return computed(() => prices.length * 2);
}
