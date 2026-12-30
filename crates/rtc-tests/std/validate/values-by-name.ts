// @filename: rt:router/mod.ts
export { madeOfValues, requiredNames } from "../web/texts.ts";
// @filename: main.ts
import { madeOfValues, requiredNames } from "rt:router";

// An object of values of any type, by the names of its properties (048 FR-008, contracts/texts.md).

interface User {
  name: string;
  tags: string[];
}

class Session {
  readonly id: string;
  #uses = 0;
  constructor(id: string) {
    this.id = id;
  }
  use(): number {
    this.#uses += 1;
    return this.#uses;
  }
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };

/** What the steps of a request have set, as the context of the router keeps it. */
class Held<S extends object, A extends object> {
  readonly #names: string[];
  readonly #values: unknown[];

  constructor(names: string[] = [], values: unknown[] = []) {
    this.#names = names;
    this.#values = values;
  }

  set<K extends keyof A & string>(key: K, value: A[K]): void {
    const at = this.#names.indexOf(key);
    if (at < 0) {
      this.#names.push(key);
      this.#values.push(value);
    } else {
      this.#values[at] = value;
    }
  }

  next<B extends object>(): Held<S & A, B> {
    return new Held<S & A, B>(this.#names, this.#values);
  }

  get state(): S {
    return madeOfValues<S>(this.#names, this.#values);
  }

  missing(): string {
    return requiredNames<S>().filter((name) => !this.#names.includes(name)).join();
  }
}

interface Everything {
  session: Session;
  greet: (name: string) => string;
  counts: Map<string, number>;
  seen: Set<i64>;
  small: u8;
  ratio: number;
  on: boolean;
  shape: Shape;
  pair: [string, number];
  many: User[];
  when: Date;
  none: null;
  maybe: string | undefined;
  either: string | number | null;
  later: Promise<string>;
  any: unknown;
  left?: User;
  after?: () => string;
}

function shape(value: Shape): string {
  return value.kind === "circle" ? `circle ${value.radius}` : `square ${value.side}`;
}

function fill(held: Held<object, Everything>, session: Session): void {
  held.set("session", session);
  held.set("greet", (name: string) => `hello ${name}`);
  held.set("counts", new Map([["a", 1], ["b", 2]]));
  held.set("seen", new Set<i64>([9_007_199_254_740_993]));
  held.set("small", 255);
  held.set("ratio", 0.5);
  held.set("on", false);
  held.set("shape", { kind: "square", side: 3 });
  held.set("pair", ["x", 7]);
  held.set("many", [{ name: "ann", tags: ["p", "q"] }]);
  held.set("when", new Date(0));
  held.set("none", null);
  held.set("either", "text");
  held.set("later", Promise.resolve("done"));
  held.set("any", 5);
  held.set("after", () => session.id);
}

async function shown(state: Everything): Promise<string> {
  const first = `${state.session.id} ${state.session.use()} ${state.greet("bo")} ${state.counts.get("b")} ${state.seen.size}`;
  const second = `${state.small} ${state.ratio} ${state.on} ${shape(state.shape)} ${state.pair[0]}${state.pair[1]}`;
  const third = `${state.many[0]?.tags.join()} ${state.when.toISOString()} ${state.none} ${state.maybe} ${state.either}`;
  return `${first}\n${second}\n${third} ${await state.later} ${state.any} ${state.left === undefined} ${state.after?.()}`;
}

export async function run(): Promise<string> {
  const out: string[] = [];
  const session = new Session("s1");
  const start = new Held<object, Everything>();
  fill(start, session);
  const all = start.next<{ user: User }>();
  out.push(await shown(all.state), `${session.use()} ${all.state.session === session} [${all.missing()}]`);

  const first = new Held<object, { user: User }>();
  first.set("user", { name: "ann", tags: ["x"] });
  const second = first.next<{ roles: string[] }>();
  second.set("roles", ["admin", "editor"]);
  const third = second.next<{ trace?: string }>();
  const { user, roles } = third.state;
  out.push(`${user.name} ${user.tags.length} ${roles.join()} [${third.missing()}]`);
  user.tags.push("y");
  out.push(`${second.state.user.tags.join()} ${Object.keys(third.state).join()} ${JSON.stringify(third.state)}`);
  const fourth = third.next<{ late: string }>();
  out.push(`${fourth.state.trace} ${"trace" in fourth.state} [${fourth.next<object>().missing()}]`);
  try {
    out.push(fourth.next<object>().state.late);
  } catch (error) {
    out.push(error instanceof TypeError ? `${error.code}` : "another error");
  }
  const counts = new Held<object, { total: i64; most: u64; few: i32 }>();
  counts.set("total", 9007199254740993);
  counts.set("most", 18446744073709551615);
  counts.set("few", -3);
  const { total, most, few } = counts.next<object>().state;
  out.push(`${total} ${most} ${few}`);
  return out.join("\n");
}
