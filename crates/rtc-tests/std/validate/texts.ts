// @filename: rt:router/mod.ts
export { madeOfTexts, requiredNames, ValidationError } from "../web/texts.ts";
// @filename: main.ts
import { custom, type Custom, type Max, type MaxLength, type Min, type MinLength, type Pattern, type Trim } from "rt:validate";
import { madeOfTexts, requiredNames, ValidationError } from "rt:router";

// The values that a path, a query and a form give (048 FR-008, contracts/texts.md).

enum Colour {
  Red = "red",
  Blue = "blue",
}

enum Level {
  Low = 1,
  High = 2,
}

interface Every {
  name: string;
  small: u8;
  int: i32;
  count: u32;
  id: i64;
  mask: u64;
  ratio: number;
  half: f32;
  on: boolean;
  state: "open" | "closed" | 3;
  colour: Colour;
  level: Level;
}

interface Lists {
  tags: string[];
  ids?: i64[];
  some: string | u8[];
  marks?: (boolean | i32)[];
  late: u64 | undefined;
}

interface Mixed {
  page?: number & Min<1> & Max<9>;
  key: i64 | "all" | string;
  size?: i64 | "auto";
  code?: string & Trim & Pattern<"^[a-z]+$">;
  few?: string[] & MinLength<2> & MaxLength<3>;
  "a/b"?: i32 | boolean;
  far?: 1e21 | 0.5;
}

interface Ends {
  from: i64;
  to: i64;
}

type Range = Ends & Custom<"range">;

/** Pairs of names and texts written as in a query, without its encoding. */
function read<T>(query: string): T {
  const pairs = query === "" ? [] : query.split("&").map((pair) => pair.split("="));
  return madeOfTexts<T>(pairs.map((pair) => pair[0] ?? ""), pairs.map((pair) => pair[1] ?? ""));
}

function shown<T>(query: string, show: (value: T) => string): string {
  try {
    return show(read<T>(query));
  } catch (error) {
    if (!(error instanceof ValidationError)) {
      return "another error";
    }
    return error.issues.map((i) => `${i.path} ${i.code} [${i.params.expected}] [${i.params.received}]`).join("; ");
  }
}

function every(v: Every): string {
  const numbers = `${v.small} ${v.int} ${v.count} ${v.id} ${v.mask} ${v.ratio} ${v.half}`;
  return `${v.name} ${numbers} ${v.on} ${v.state} ${v.colour === Colour.Blue} ${v.level === Level.High}`;
}

const ALL = "name=a b&small=255&int=-2147483648&count=4294967295&id=-9223372036854775808&mask=18446744073709551615"
  + "&ratio=-1.5e2&half=0.5&on=true&state=3&colour=blue&level=2";

function lists(v: Lists): string {
  const some = typeof v.some === "string" ? `text ${v.some}` : `list ${v.some.join()}`;
  return `${v.tags.length}:${v.tags.join()} ${v.ids?.join() ?? "none"} ${some} ${v.marks?.join() ?? "none"} ${v.late ?? "none"}`;
}

function mixed(v: Mixed): string {
  const key = typeof v.key === "string" ? `text ${v.key}` : `whole ${v.key}`;
  return `${v.page ?? "-"} ${key} ${v.size ?? "-"} ${v.code ?? "-"} ${v.few?.length ?? "-"} ${v["a/b"] ?? "-"} ${v.far ?? "-"}`;
}

/** Whether each text is one of the type of `value`. */
function taken<T>(texts: readonly string[]): string {
  return texts.map((text) => shown<T>(`value=${text}`, () => "yes").startsWith("yes") ? "1" : "0").join("");
}

class Session {
  readonly id: string = "s";
  #secret = 1;
  close(): number {
    return this.#secret;
  }
}

interface State {
  user: { name: string };
  done?: boolean;
  log: (line: string) => void;
  session: Session;
  maybe: string | undefined;
  any: unknown;
  none: null;
}

/** The names that a generic function asks for, as the router does. */
function asked<In, Out>(): string {
  return `${requiredNames<In>().join()}|${requiredNames<Out>().join()}|${requiredNames<In & Out>().join()}`;
}

const WHOLES = ["0", "7", "-1", "007", "+7", "7.0", " 7", "7 ", "", "-", "-0", "1e3", "0x1", "255", "256", "-129"];
const LONGS = ["2147483647", "2147483648", "-2147483648", "-2147483649", "4294967295", "4294967296"]
  .concat("9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809")
  .concat("18446744073709551615", "18446744073709551616", "99999999999999999999");
const NUMBERS = ["0", "-0", "1.5", "-2.25e-3", "1E+5", "01", ".5", "1.", "1e", "1e+", "NaN", "Infinity", "", "-", "1 ", "1.2.3"];

export function run(): string {
  custom<Ends>("range", (range) => range.from <= range.to ? null : "from after to");
  return [
    shown(ALL, every),
    shown(ALL.split("255&").join("256&").split("true").join("yes").split("blue").join("green"), every),
    shown("name=x&name=y&int=1.5&count=-1&id=&mask=1&ratio=x&half=1&on=TRUE&state=4&level=3", every),
    shown("tags=a&other=1&tags=b&ids=9007199254740993&some=x&marks=true&marks=-4&late=18446744073709551615", lists),
    shown("some=1&some=2&ids=1&ids=9223372036854775807&ids=-3", lists),
    shown("tags=one&some=1&some=300&ids=1&ids=x&marks=2.5&late=-1", lists),
    shown("", lists),
    shown("key=9007199254740993&size=auto&page=9&code= ab &few=a&few=b&a/b=false", mixed),
    shown("key=all&size=12&a/b=12", mixed),
    shown("key=1.0&page=0&code=A1&few=a&size=big&a/b=no", mixed),
    shown("page=10", mixed),
    shown("key=&far=1e+21", mixed),
    shown("key=1&far=0.50", mixed),
    shown("from=1&to=2", (range: Range) => `${range.from}-${range.to}`),
    shown("from=9007199254740993&to=3", (range: Range) => `${range.from}-${range.to}`),
    shown("from=a&to=3", (range: Range) => `${range.from}-${range.to}`),
    asked<State, { zone: string; done: boolean; at?: i64 }>(),
    asked<object, Session>(),
    asked<object, Record<"b" | "a", i32>>(),
    `${taken<{ value: u8 }>(WHOLES)} ${taken<{ value: i32 }>(WHOLES)} ${taken<{ value: i64 }>(WHOLES)}`,
    `${taken<{ value: i32 }>(LONGS)} ${taken<{ value: u32 }>(LONGS)}`,
    `${taken<{ value: i64 }>(LONGS)} ${taken<{ value: u64 }>(LONGS)}`,
    `${taken<{ value: number }>(NUMBERS)} ${taken<{ value: f32 }>(NUMBERS)}`,
  ].join("\n");
}
