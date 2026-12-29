interface User {
  id: number;
  name: string;
}
function names<T>(given?: Partial<Record<keyof T & string, string>>): string {
  return Object.entries(given ?? {}).map(([key, value]) => key + "=" + String(value)).join();
}
export function run(): string {
  const user: User = { id: 1, name: "a" };
  return `${JSON.stringify(user)} ${names<User>()} ${names<User>({ id: "x" })}`;
}
