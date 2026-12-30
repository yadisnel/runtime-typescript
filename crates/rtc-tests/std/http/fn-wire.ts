// How the values of each type go through the network (044 `contracts/wire.md`): what a function gets is what the client
// sent, and what it gives comes back when the client sends it again.
// @filename: a.server.ts
import { HashMap, HashSet } from "rt:collections";
import { type Ctx, formAction, query } from "rt:http";
import { decimal } from "rt:num";
import type { Min, MinLength } from "rt:validate";

export enum Color {
  Red = "red",
  Blue = "blue",
}

export interface Tree {
  weight: number;
  children: Tree[];
}

interface Circle {
  kind: "circle";
  radius: number;
}
interface Square {
  kind: "square";
  side: i32;
}

interface Everything {
  whole: i32;
  real: number;
  single: f32;
  long: i64;
  unsigned: u64;
  big: bigint;
  price: decimal;
  at: Date;
  site: URL;
  data: Uint8Array;
  pair: [string, Date];
  ages: Map<string, i64>;
  days: Set<string>;
  named: HashMap<string, Date>;
  marks: HashSet<i64>;
  gaps: (number | undefined)[];
  maybe?: Date;
  missing: i64 | undefined;
  "a key": Date | null;
}

export const numbers = query((_: Ctx, values: number[]) => values);
export const everything = query((_: Ctx, value: Everything) => value);
export const trees = query((_: Ctx, tree: Tree) => tree);
export const shapes = query((_: Ctx, all: (Circle | Square | null)[]) => all);
export const mixed = query((_: Ctx, all: (Date | string | i64[] | boolean)[]) => all);
export const placed = query((_: Ctx, all: (Date | number | string)[]) => all);
export const texts = query((_: Ctx, all: (number | "auto")[]) => all);
export const colors = query((_: Ctx, all: { color: Color; at: Date }[]) =>
  all.filter(({ color }) => color === Color.Blue));
export const plain = query((_: Ctx, all: { color: Color; id: i32 }[]) => all);
export const limited = query(
  (
    _: Ctx,
    value: { count: i64 & Min<2>; days: Date[] & MinLength<1>; ids?: i64[] & MinLength<1> },
  ) => value.count,
);
export const optional = query((_: Ctx, value: Date | undefined) => value);
export const made = query((_: Ctx) => ({
  zero: -0,
  time: new Date(NaN),
  price: decimal.from("1.50"),
}));
export const form = formAction(async (_: Ctx, { count, ratio }: { count: i64; ratio: number }) => ({
  count,
  ratio,
  at: new Date(0),
}));

// @filename: main.ts
import { Ctx } from "rt:http";
import { withFunctions } from "rt:http/functions";

import * as all from "./a.server.ts";

const TOKEN = "t".repeat(43);
const HOST = "https://a.example";

const app = withFunctions(
  [
    { name: "numbers", label: "numbers", of: all.numbers },
    { name: "everything", label: "everything", of: all.everything },
    { name: "trees", label: "trees", of: all.trees },
    { name: "shapes", label: "shapes", of: all.shapes },
    { name: "mixed", label: "mixed", of: all.mixed },
    { name: "placed", label: "placed", of: all.placed },
    { name: "texts", label: "texts", of: all.texts },
    { name: "colors", label: "colors", of: all.colors },
    { name: "plain", label: "plain", of: all.plain },
    { name: "limited", label: "limited", of: all.limited },
    { name: "optional", label: "optional", of: all.optional },
    { name: "made", label: "made", of: all.made },
    { name: "form", label: "form", of: all.form },
  ],
  { fetch: () => new Response("page") },
);

export default app;

async function asked(name: string, input: string): Promise<string> {
  const query = input === "" ? "" : `?i=${encodeURIComponent(input)}`;
  const ctx = Ctx.of(new Request(`${HOST}/_rt/fn/${name}${query}`), {});
  const answer = await app.fetch(ctx.req, ctx);
  const text = await answer.text();
  return `${name} ${answer.status} ${text === input ? "the same" : text}`;
}

async function sent(fields: string): Promise<string> {
  const headers: [string, string][] = [
    ["content-type", "application/x-www-form-urlencoded"],
    ["cookie", `__Host-rt-csrf=${TOKEN}`],
    ["x-rt-csrf", TOKEN],
    ["origin", HOST],
  ];
  const ctx = Ctx.of(
    new Request(`${HOST}/_rt/fn/form`, { method: "POST", headers, body: fields }),
    {},
  );
  const answer = await app.fetch(ctx.req, ctx);
  return `form ${answer.status} ${await answer.text()}`;
}

const EVERYTHING = `{"whole":1,"real":"NaN","single":1.5,"long":"-9223372036854775808",\
"unsigned":"18446744073709551615","big":"123456789012345678901234567890","price":"1.50","at":86400000,\
"site":"https://a.example/x?y=1","data":"AAH/","pair":["a",1],"ages":[["a","1"],["b","2"]],"days":["m","t"],\
"named":[["x",5]],"marks":["7"],"gaps":[1,null,"-0"],"a key":[1,null]}`;

export async function run(): Promise<string> {
  const lines = [
    await asked("numbers", "[1,\"NaN\",\"Infinity\",\"-Infinity\",\"-0\",2.5]"),
    await asked("numbers", "[\"1\"]"),
    await asked("everything", EVERYTHING),
    await asked("everything", EVERYTHING.replace("-9223372036854775808", "-9223372036854775809")),
    await asked(
      "everything",
      EVERYTHING.replace("1.50", "x").replace("AAH/", "*").replace("https:", ""),
    ),
    await asked("trees", "{\"weight\":1,\"children\":[{\"weight\":\"NaN\",\"children\":[]}]}"),
    await asked(
      "shapes",
      "[{\"kind\":\"circle\",\"radius\":\"Infinity\"},{\"kind\":\"square\",\"side\":2},null]",
    ),
    await asked("mixed", "[0,\"a\",[\"5\"],true]"),
    await asked("placed", "[[2,1],[1,\"NaN\"],[0,\"x\"]]"),
    await asked("placed", "[1]"),
    await asked("texts", "[1,\"auto\",\"NaN\"]"),
    await asked("colors", "[{\"color\":\"red\",\"at\":1},{\"color\":\"blue\",\"at\":2}]"),
    await asked("plain", "[{\"color\":\"red\",\"id\":1}]"),
    await asked("plain", "[{\"color\":\"pink\",\"id\":1}]"),
    await asked("limited", "{\"count\":\"2\",\"days\":[1]}"),
    await asked("limited", "{\"count\":\"1\",\"days\":[1]}"),
    await asked("limited", "{\"count\":\"2\",\"days\":[]}"),
    await asked("limited", "{\"count\":\"2\",\"days\":[1],\"ids\":[\"9007199254740993\"]}"),
    await asked("limited", "{\"count\":\"2\",\"days\":[1],\"ids\":[]}"),
    await asked("optional", "5"),
    await asked("optional", ""),
    await asked("numbers", ""),
    await asked("made", ""),
    await sent("count=5&ratio=0.5"),
  ];
  return lines.join("\n");
}
