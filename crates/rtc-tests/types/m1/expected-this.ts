// A function expression takes the type of its `this` from the function type expected where it is, and a function in it
// has none.
class Box {
  protected held = 1;
  private hidden = 2;
  open = 3;
  sum(): number {
    return this.held + this.hidden;
  }
}
type Reader = (this: Box, extra: number) => number;
const reads: Reader = function (extra) {
  return extra;
};
const pries: Reader = function () {
  return this.hidden;
};
const lacks: Reader = function () {
  return this.closed;
};
const nested: Reader = function () {
  const inner = function () {
    return this.open;
  };
  return inner();
};
const free = function () {
  return this.open;
};
export const all = [reads, pries, lacks, nested, free];
