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

// The JSON Schema 2020-12 of a type (048 FR-006).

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

export function run(): string {
  const lines = [JSON.stringify(jsonSchema<All>(), null, 1), JSON.stringify(jsonSchema<Tree>())];
  lines.push(JSON.stringify(jsonSchema<u8 | null>()));
  return lines.join("\n");
}
