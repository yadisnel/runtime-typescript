// A utility type over a type parameter is worked out in each copy of the function that names it.
interface User {
  id: number;
  name: string;
  nick?: string;
}

interface Named {
  name: string;
}

function read<T, K extends keyof T>(object: T, key: K): T[K] {
  const value: T[K] = object[key];
  return value;
}

function column<T, K extends keyof T>(rows: T[], key: K): T[K][] {
  const out: T[K][] = [];
  for (const row of rows) out.push(row[key]);
  return out;
}

function write<T, K extends keyof T>(object: T, key: K, value: T[K]): T {
  object[key] = value;
  return object;
}

function keep<T>(keys: (keyof T)[], object: T): number {
  let found = 0;
  for (const key of keys) if (object[key] !== undefined) found += 1;
  return found;
}

function present<T>(value: T, other: NonNullable<T>): NonNullable<T> {
  return value ?? other;
}

function fill<T extends Named>(patch: Partial<T>, name: string): string {
  return patch.name ?? name;
}

function first<T>(items: Readonly<T>[]): Readonly<T> {
  return items[0]!;
}

type Entry<T, K extends keyof T> = { key: K; value: T[K] };

function entry<T, K extends keyof T>(object: T, key: K): Entry<T, K> {
  return { key, value: object[key] };
}

class Cell<T, K extends keyof T> {
  readonly held: T[K];
  constructor(object: T, readonly key: K) {
    this.held = object[key];
  }
  get(): T[K] {
    return this.held;
  }
}

export function run(): string {
  const user: User = { id: 1, name: "ann" };
  let out = `${read(user, "id") + 1}${read(user, "name").length}${read(user, "nick") ?? "-"}`;
  out += ` ${column([user, { id: 5, name: "bo", nick: "b" }], "id").length}`;
  for (const name of column([user, { id: 5, name: "bo" }], "name")) out += name;
  write(user, "nick", "a");
  write(user, "id", 7);
  out += ` ${user.nick}${user.id}${keep<User>(["id", "nick"], user)}`;
  out += ` ${present<string | null>(null, "x")}${present<number | undefined>(3, 4)}`;
  out += ` ${fill<User>({ id: 3 }, "none")}${fill<User>({ name: "given" }, "none")}`;
  out += ` ${first<User>([user]).name}`;
  const made = entry(user, "name");
  const cell = new Cell(user, "id");
  return `${out} ${made.key}=${made.value.length} ${cell.key}${cell.get() * 2}`;
}
