// Functions and members without a written return type, called before their bodies and by themselves.
const first = twice(4);
function twice(n: number) {
  const doubled = n * 2;
  return doubled;
}
function sum(n: number) {
  if (n === 0) {
    return 0;
  }
  const rest: number = n;
  return sum(rest - 1);
}
const count = (n: number) => {
  if (n > 3) {
    return count(n - 1);
  }
  return n;
};
class Box<T> {
  constructor(readonly item: T) {}
  again() {
    return this.first();
  }
  first() {
    return this.item;
  }
  #hidden() {
    return this.item;
  }
  shown() {
    return this.#hidden();
  }
}
const box = new Box(7);
export function run(): string {
  return `${first} ${sum(5)} ${count(9)} ${box.again()} ${box.shown()}`;
}
