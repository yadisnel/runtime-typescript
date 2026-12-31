import {
  type Custom,
  type Email,
  type Integer,
  jsonSchema,
  type Max,
  type MaxLength,
  type Min,
  type MinLength,
  type Pattern,
  type Trim,
  type Url,
} from "rt:validate";
import type { Duration, PlainDate, PlainTime, Timestamp } from "rt:time";

// The JSON Schema 2020-12 of a type.

interface Tree {
  value: string;
  children: Tree[];
}

interface All {
  email: Email;
  site?: Url;
  age: i32 & Min<18>;
  rate: number & Min<0> & Max<1>;
  count: number & Integer;
  code: string & Pattern<"^a\"\\d$"> & MinLength<1> & MaxLength<9> & Trim & Custom<"x">;
  tags: string[] & MaxLength<5>;
  pair: [string, boolean];
  state: "on" | "off" | null;
  one: 1;
  either: string | number;
  any: unknown;
  maybe: string | undefined;
  tree: Tree;
}

/** The classes whose objects a text of JSON writes. */
interface Times {
  born: Date;
  at: Timestamp;
  day: PlainDate;
  hour?: PlainTime;
  lasts: Duration;
}

export function run(): string {
  const lines = [JSON.stringify(jsonSchema<All>(), null, 1), JSON.stringify(jsonSchema<Tree>())];
  lines.push(JSON.stringify(jsonSchema<u8 | null>()));
  lines.push(JSON.stringify(jsonSchema<Times>()));
  // A limit out of the range of the type says nothing.
  lines.push(JSON.stringify(jsonSchema<u32 & Min<-5> & Max<1e12>>()));
  lines.push(JSON.stringify(jsonSchema<string & Pattern<"^a"> & Pattern<"b$">>()));
  return lines.join("\n");
}
