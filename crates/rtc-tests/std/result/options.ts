import { none, Option, some } from "rt:result";

interface User {
  readonly name: string;
  readonly boss?: string;
}

const users: readonly User[] = [{ name: "ana", boss: "eva" }, { name: "eva" }, { name: "" }];

function named(name: string): Option<User> {
  return Option.from(users.find((user) => user.name === name));
}

function bossOf(name: string): Option<User> {
  return named(name).andThen((user) => (user.boss === undefined ? none : named(user.boss)));
}

export function run(): string {
  const lines: string[] = [];
  for (const name of ["ana", "eva", "leo"]) {
    const boss = bossOf(name).map((user) => user.name);
    lines.push(`${boss.isSome()} ${boss.isNone()} ${boss.some} ${boss.unwrapOr("nobody")}`);
    lines.push(boss.okOr(`${name} has no boss`).match({ ok: (text) => `ok ${text}`, err: (text) => text }));
    lines.push(`${boss.toNullable()} ${named(name).toNullable()?.name}`);
  }
  const size = some("four").map((text) => text.length);
  lines.push(`${size.filter((n) => n > 3).isSome()} ${size.filter((n) => n > 4).isSome()} ${size.unwrap()}`);
  const zero = Option.from<number>(0);
  const nothing = Option.from<number>(undefined);
  lines.push(`${zero.isSome()} ${nothing.isSome()} ${nothing.unwrapOr(9)} ${nothing.map((n) => n + 1).unwrapOr(1)}`);
  if (zero.isSome()) {
    lines.push(`${zero.value}`);
  }
  return lines.join("\n");
}
