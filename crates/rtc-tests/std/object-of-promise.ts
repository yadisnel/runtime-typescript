// A promise has no property to list, also when its type is `object`.
function keys(of: object): number {
  return Object.keys(of).length;
}

export function run(): string {
  const all: object[] = [Promise.resolve(1), { x: 1 }, new Map([["k", 1]])];
  return all.map((one) => `${keys(one)}${Object.values(one).length}${Object.entries(one).length}`).join();
}
