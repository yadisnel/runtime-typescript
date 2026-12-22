export function pick(list: string[], index: number): string | undefined { // finds lint::number-for-index
  return list[index];
}
export const repeat = (text: string, count: number): string => text.repeat(count); // finds lint::number-for-index
export class Page {
  rows(startIndex: number, len: number): number { // finds lint::number-for-index // finds lint::number-for-index
    return startIndex + len;
  }
}
function late(i: number): number { // finds lint::number-for-index
  return i;
}
export { late };
