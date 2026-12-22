export function scale(factor: number, discount: number): number {
  return own(factor) * discount;
}
function own(index: number): number {
  return index;
}
export class Page {
  private at(index: number): number {
    return index;
  }
  first(): number {
    return this.at(0);
  }
}
