// A number that is the key of a property gives it the name that JavaScript writes for it, also with an exponent.

type Keys = { [K in 1e21 | 1e-7 | -1.5 | 3]: string };
function pick<K extends keyof Keys>(from: Keys, key: K): string {
  return from[key];
}
export function run(): string {
  const out: string[] = [];
  const held = { 1e21: "big", 1e-7: "small", 0x10: "hex", 5e-324: "least" };
  out.push(held[1e21], held[1e-7], held[16], held["1e+21"], held["1e-7"], held[5e-324]);
  out.push(Object.keys(held).sort().join());
  const mapped: Keys = { 1e21: "a", 1e-7: "b", [-1.5]: "c", 3: "d" };
  out.push(
    mapped[1e21],
    mapped[1e-7],
    mapped[-1.5],
    mapped[3],
    pick(mapped, 1e21),
    Object.keys(mapped).sort().join(),
  );
  const { 1e21: big, ...rest } = held;
  out.push(big, rest[16], rest[1e-7]);
  type Only = Omit<typeof held, 1e21>;
  const only: Only = rest;
  out.push(Object.keys(only).sort().join());
  return out.join("\n");
}
