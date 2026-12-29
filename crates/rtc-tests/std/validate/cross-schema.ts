import {
  type Email,
  type Integer,
  is,
  type Iso8601,
  jsonSchema,
  type Max,
  type MaxLength,
  type Min,
  type MinLength,
  type Pattern,
  type Url,
  type Uuid,
} from "rt:validate";

// The verdicts of `is<T>` beside those of a reference validator that reads the schema `jsonSchema<T>` gives (048 SC-003).
// Each type prints its schema and one mark for each value it tries: `y` when it takes it and `n` when not. The marks of
// `cross-schema.out` are written by `scripts/schema-verdicts.mjs`, which runs Ajv over those schemas and the values below.

interface Address {
  street: string & MinLength<1>;
  code: string & Pattern<"^\\d{5}$">;
}

interface Person {
  name: string & MinLength<2> & MaxLength<5>;
  age?: i32 & Min<18> & Max<99>;
  tags: string[] & MaxLength<2>;
  address: Address | null;
}

interface Tree {
  value: number;
  children: Tree[];
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };

const values: readonly string[] = [
  // values
  "null",
  "true",
  "false",
  "0",
  "-0",
  "1",
  "-1",
  "1.5",
  "17",
  "18",
  "99",
  "100",
  "255",
  "256",
  "2147483647",
  "2147483648",
  "-2147483648",
  "1e3",
  "1e-3",
  '""',
  '"a"',
  '"ab"',
  '"on"',
  '"off"',
  '"12345"',
  '"123456"',
  '"ñandú"',
  '"😀😀"',
  '"😀😀😀😀😀"',
  '"😀😀😀😀😀😀"',
  '"a@b.org"',
  '"a@"',
  '"https://rt.dev/a?b=c"',
  '"rt.dev"',
  '"123e4567-e89b-12d3-a456-426614174000"',
  '"123e4567-e89b-12d3-a456-42661417400"',
  '"2026-12-29T10:20:30Z"',
  '"2026-12-29T10:20:30.123+02:00"',
  '"2026-13-29T10:20:30Z"',
  '"2026-12-29"',
  "[]",
  '["a"]',
  '["a","b"]',
  '["a","b","c"]',
  '["a",true]',
  "[true,1]",
  "[1,2,3]",
  "[1,2.5]",
  "[null]",
  "{}",
  '{"a":1}',
  '{"a":1,"b":2}',
  '{"a":"1"}',
  '{"name":"Ada","tags":[],"address":null}',
  '{"name":"Ada","tags":[],"address":null,"other":1}',
  '{"name":"Ada","age":20,"tags":["x"],"address":{"street":"s","code":"28001"}}',
  '{"name":"Ada","age":17,"tags":["x"],"address":{"street":"s","code":"28001"}}',
  '{"name":"Ada","age":20.5,"tags":[],"address":null}',
  '{"name":"Ada","age":null,"tags":[],"address":null}',
  '{"name":"A","tags":[],"address":null}',
  '{"name":"Ada","tags":["1","2","3"],"address":null}',
  '{"name":"Ada","tags":[1],"address":null}',
  '{"name":"Ada","tags":[],"address":{"street":"","code":"28001"}}',
  '{"name":"Ada","tags":[],"address":{"street":"s","code":"2800"}}',
  '{"name":"Ada","tags":[]}',
  '{"value":1,"children":[]}',
  '{"value":1,"children":[{"value":2,"children":[{"value":3,"children":[]}]}]}',
  '{"value":1,"children":[{"value":2,"children":[{"value":"3","children":[]}]}]}',
  '{"kind":"circle","radius":1}',
  '{"kind":"circle","side":1}',
  '{"kind":"square","side":1}',
  '{"kind":"other"}',
  // end of the values
];

function told(name: string, takes: (value: unknown) => boolean, schema: unknown): string {
  const marks = values.map((text) => (takes(JSON.parse(text)) ? "y" : "n"));
  return `${name} ${JSON.stringify(schema)}\n${marks.join("")}`;
}

export function run(): string {
  return [
    told("string", (value) => is<string>(value), jsonSchema<string>()),
    told("number", (value) => is<number>(value), jsonSchema<number>()),
    told("boolean", (value) => is<boolean>(value), jsonSchema<boolean>()),
    told("null", (value) => is<null>(value), jsonSchema<null>()),
    told("i32", (value) => is<i32>(value), jsonSchema<i32>()),
    told("u8", (value) => is<u8>(value), jsonSchema<u8>()),
    told("whole", (value) => is<number & Integer>(value), jsonSchema<number & Integer>()),
    told("range", (value) => is<number & Min<0> & Max<100>>(value), jsonSchema<number & Min<0> & Max<100>>()),
    told("literal", (value) => is<"on" | "off" | 1 | null>(value), jsonSchema<"on" | "off" | 1 | null>()),
    told(
      "length",
      (value) => is<string & MinLength<2> & MaxLength<5>>(value),
      jsonSchema<string & MinLength<2> & MaxLength<5>>(),
    ),
    told("pattern", (value) => is<string & Pattern<"^\\d{5}$">>(value), jsonSchema<string & Pattern<"^\\d{5}$">>()),
    told("email", (value) => is<Email>(value), jsonSchema<Email>()),
    told("url", (value) => is<Url>(value), jsonSchema<Url>()),
    told("uuid", (value) => is<Uuid>(value), jsonSchema<Uuid>()),
    told("date", (value) => is<Iso8601>(value), jsonSchema<Iso8601>()),
    told("either", (value) => is<string | number>(value), jsonSchema<string | number>()),
    told("texts", (value) => is<string[]>(value), jsonSchema<string[]>()),
    told(
      "some",
      (value) => is<number[] & MinLength<1> & MaxLength<2>>(value),
      jsonSchema<number[] & MinLength<1> & MaxLength<2>>(),
    ),
    told("pair", (value) => is<[string, boolean]>(value), jsonSchema<[string, boolean]>()),
    told("partial", (value) => is<{ a?: number; b?: number }>(value), jsonSchema<{ a?: number; b?: number }>()),
    told("person", (value) => is<Person>(value), jsonSchema<Person>()),
    told("tree", (value) => is<Tree>(value), jsonSchema<Tree>()),
    told("shape", (value) => is<Shape>(value), jsonSchema<Shape>()),
  ].join("\n");
}
