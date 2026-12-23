/** A type parameter narrowed by a condition of two parts goes where the union of both is taken. */
function plain(value: number | bigint): string {
  return typeof value === "number" ? `n${value}` : `b${value}`;
}

function either<T>(value: T): string {
  if (typeof value === "number" || typeof value === "bigint") {
    return plain(value);
  }
  return "x";
}

/** The same where another test says before that it is not `null` or `undefined`. */
function present<T>(value: T): string {
  if (value === undefined || value === null) {
    return "none";
  }
  if (typeof value === "number" || typeof value === "bigint") {
    return plain(value);
  }
  return typeof value === "string" ? value : "x";
}

function neither<T>(value: T): string {
  if (typeof value !== "number" && typeof value !== "bigint") {
    return "x";
  }
  return plain(value);
}

function chosen<T extends string | number | bigint>(value: T): string {
  return typeof value === "string" ? value : plain(value);
}

export function run(): string {
  const mixed: (number | string)[] = [3, "c"];
  return [
    either(1),
    either(2n),
    either("a"),
    either({ a: 1 }),
    mixed.map((value) => either(value)).join("+"),
    present(1),
    present(2n),
    present("a"),
    present(null),
    present<number | undefined>(undefined),
    present({ a: 1 }),
    mixed.map((value) => present(value)).join("+"),
    neither(1),
    neither(2n),
    neither("a"),
    mixed.map((value) => neither(value)).join("+"),
    chosen(1),
    chosen(2n),
    chosen("a"),
  ].join();
}
