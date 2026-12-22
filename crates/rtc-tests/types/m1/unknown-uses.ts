// Every use of an `unknown` value needs a guard first: TS18046 at the value for a name or a property read, TS2571 for
// any other expression. Comparing it for equality, testing it, joining it to a string and passing it on are allowed.
export function numbers(value: unknown): void {
  value * 2;
  value / 2;
  value % 2;
  2 - value;
  value ** 2;
  (value) & 1;
  value | 1;
  value ^ 1;
  value << 1;
  value >> 1;
  value >>> 1;
  value + 1;
  value + value;
  -value;
  +value;
  ~value;
}

export function comparisons(value: unknown): void {
  value < 2;
  2 >= value;
  value > value;
  value <= "b";
}

export function writes(value: unknown, total: number): number {
  value++;
  --value;
  value += 1;
  value -= 1;
  total *= value;
  total += value;
  return total;
}

export function objects(value: unknown, key: string, box: { held: unknown }, make: () => unknown): void {
  value.name;
  value[0];
  value[key];
  value.name = 1;
  value();
  value.run();
  new value();
  "name" in value;
  value in box;
  box.held * 2;
  box.held();
  box.held.name;
  make() * 2;
  make().name;
  make()();
  for (const item of value) {
    void item;
  }
}

export function removed(value: unknown): void {
  value!.name;
  value! * 2;
  value?.name;
  value?.();
}

export function allowed(value: unknown, box: { held: unknown }): unknown {
  value === 2;
  value !== null;
  value + "a";
  !value;
  typeof value;
  void value;
  value && box;
  value ?? 1;
  if (typeof value === "number") {
    return value * 2;
  }
  if (typeof value === "string") {
    return value.length + 1;
  }
  if (Array.isArray(value)) {
    return value.length < 2;
  }
  if (typeof box.held === "bigint") {
    return -box.held;
  }
  return value;
}
