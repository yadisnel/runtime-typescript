// @throws: rt_cast_fail: string
interface User {
  id: number;
  nick?: string;
}

function write<T, K extends keyof T>(object: T, key: K, value: T[K]): T {
  object[key] = value;
  return object;
}

export function run(): string {
  const user: User = { id: 1 };
  const other: User = { id: 2 };
  const held = `${write(user, "nick", "ann").nick}${write(user, "id", 3).id}`;
  return `${held}${write(user, "nick", other.nick).id}`;
}
