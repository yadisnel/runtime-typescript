interface User {
  id: number;
  name: string;
  email?: string;
}
type Keys = keyof User;
const key: Keys = "age";
const draft: Partial<User> = {};
const filled: Required<User> = { id: 1, name: "ada" };
const frozen: Readonly<User> = { id: 1, name: "ada" };
frozen.id = 2;
const summary: Pick<User, "id" | "name"> = { id: 1, name: "ada", email: "x" };
const rest: Omit<User, "email"> = { id: 1 };
const scores: Record<"a" | "b", number> = { a: 1 };
type Id = User["id"];
const id: Id = "1";
const user: User = { id: 1, name: "ada" };
type Copy = typeof user;
const copy: Copy = { id: "x", name: "y" };
type Flags = { [K in "read" | "write"]: boolean };
const flags: Flags = { read: true };
type Mutable<T> = { -readonly [K in keyof T]: T[K] };
type IsString<T> = T extends string ? "yes" : "no";
const yes: IsString<string> = "no";
type Greeting = `hello ${string}`;
const greeting: Greeting = "hello there";
function make(): User {
  return user;
}
const made: ReturnType<typeof make> = { id: 1 };
const args: Parameters<(a: number, b: string) => void> = [1, 2];
const defined: NonNullable<string | null> = null;
const only: Exclude<"a" | "b" | "c", "a"> = "a";
type Strings<T> = T extends string ? T : never;
const picked: Strings<"a" | 1 | "b"> = "c";
export { picked, key, draft, filled, frozen, summary, rest, scores, id, copy, flags, yes, greeting, made, args, defined, only };
export type { Mutable };
