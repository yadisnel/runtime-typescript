function kind(value: unknown): string {
  return `${typeof value} ${Array.isArray(value)}`;
}

export function run(): string {
  const list = [1, 2, 3];
  const seen: Iterable<number> = list;
  let out = `${kind(seen)} ${Object.isFrozen(seen)}`;
  Object.freeze(seen);
  out += ` ${Object.isFrozen(seen)} ${Object.isFrozen(list)}`;
  return out;
}
