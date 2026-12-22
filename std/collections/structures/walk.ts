/** The elements of a structure by place, from the first. It sees those that the structure gets on the way. */
export class Walk<T> implements Iterator<T> {
  private at: i64 = 0;

  constructor(
    private readonly has: (at: i64) => boolean,
    private readonly read: (at: i64) => T,
  ) {}

  next(): IteratorResult<T> {
    if (!this.has(this.at)) {
      return { done: true, value: undefined };
    }
    const value = this.read(this.at);
    this.at += 1;
    return { done: false, value };
  }
}
