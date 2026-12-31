// The last argument of the members that call a function is its `this`, when the function declares one.
interface Limit {
  readonly most: number;
}

function isBelow(this: Limit, value: number): boolean {
  return value < this.most;
}

const seen: string[] = [];
function note(this: string[], value: number, key: number): void {
  this.push(`${key}=${value}`);
}

function counted(): Limit {
  seen.push("limit");
  return { most: 2 };
}

export function run(): string {
  const limit: Limit = { most: 2 };
  const items = [1, 2, 3];
  const bytes = new Uint8Array(items);
  new Map([[1, 2]]).forEach(note, seen);
  new Set([7]).forEach(note, seen);
  items.forEach(note, seen);
  bytes.forEach(note, seen);
  return [
    items.filter(isBelow, limit).join(),
    `${items.some(isBelow, limit)} ${items.every(isBelow, limit)}`,
    `${items.find(isBelow, limit)} ${items.findIndex(isBelow, limit)}`,
    `${items.findLast(isBelow, limit)} ${items.findLastIndex(isBelow, limit)}`,
    items.map(function (this: Limit, value) {
      return value * this.most;
    }, limit).join(),
    items.flatMap(function (this: Limit, value) {
      return value < this.most ? [value, value] : [];
    }, limit).join(),
    ["a"].map(function (this: string, value) {
      return this + value;
    }, "text ").join(),
    bytes.filter(isBelow, limit).join(),
    bytes.map(function (this: Limit, value) {
      return value + this.most;
    }, limit).join(),
    Array.from(items, function (this: Limit, value: number): number {
      return value - this.most;
    }, limit).join(),
    items.map((value) => value + 1, counted()).join(),
    items.filter(isBelow, counted()).join(),
    seen.join(),
  ].join("\n");
}
