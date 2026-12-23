/** The elements of an array. */
export class Items<T> implements Iterator<T> {
  private at = 0;

  constructor(private readonly items: readonly T[]) {}

  next(): IteratorResult<T> {
    const value = this.items[this.at];
    if (value === undefined) {
      return { done: true, value: undefined };
    }
    this.at += 1;
    return { done: false, value };
  }
}
