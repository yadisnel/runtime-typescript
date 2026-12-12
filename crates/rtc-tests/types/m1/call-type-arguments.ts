function pair<T, U extends { value: T }>(first: T, second: U): U {
  return second;
}

function ordered<T extends U, U>(child: T, parent: U): T {
  return child;
}

function lengthOf<T extends { length: number }>(value: T): number {
  return value.length;
}

const good = pair<string, { value: string }>("a", { value: "b" });
const bad = pair<string, { value: number }>("a", { value: 1 });
const late = ordered<string, number>("a", 1);
const fits = lengthOf<string>("abc");
const misses = lengthOf<number>(1);

export { good, bad, late, fits, misses };
