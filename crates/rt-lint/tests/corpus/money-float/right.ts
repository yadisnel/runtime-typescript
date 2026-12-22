export interface Line {
  unitPrice: string;
  priceList: number;
  totals: number[];
}
export function count(list: string[]): number {
  let total = 0;
  for (const text of list) {
    total += text.length;
  }
  return total;
}
