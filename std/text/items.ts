/** The elements of an array. */
export class Items<T> extends Iterator<T> {
  private at = 0;

  constructor(private readonly items: readonly T[]) {
    super();
  }

  next(): IteratorResult<T> {
    const value = this.items[this.at];
    if (value === undefined) {
      return { value: undefined, done: true };
    }
    this.at += 1;
    return { value, done: false };
  }
}
