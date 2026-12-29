// The fields of the messages of a schema, from the text that the compiler gives (`crates/rtc-analysis/src/proto/`).

/** How the bytes of a value end: a varint, eight bytes, a length before them or four bytes. */
export const VARINT = 0;
export const FIXED64 = 1;
export const LENGTH = 2;
export const FIXED32 = 5;

/** The type of a value: a word of the language, or `message` with its place. */
export interface Kind {
  readonly name: string;
  /** The place of a message in the schema. */
  readonly message: number;
  readonly wire: number;
}

export interface Field {
  readonly number: number;
  readonly name: string;
  /** `one`, `optional`, `list`, `packed` or `of` and the place of a `oneof`. */
  readonly label: string;
  readonly kind: Kind;
  /** The type of the keys of a map, whose values have the type `kind`. */
  readonly key: Kind | null;
}

export interface Message {
  /** The fields in the order of their numbers. */
  readonly fields: readonly Field[];
  readonly byNumber: ReadonlyMap<number, Field>;
  readonly byName: ReadonlyMap<string, Field>;
}

export interface Schema {
  readonly root: Message;
  readonly messages: readonly Message[];
}

function wireOf(name: string): number {
  switch (name) {
    case "double":
    case "fixed64":
    case "sfixed64":
      return FIXED64;
    case "float":
    case "fixed32":
    case "sfixed32":
      return FIXED32;
    case "string":
    case "bytes":
    case "message":
      return LENGTH;
    default:
      return VARINT;
  }
}

function kindOf(name: string, message: string | undefined): Kind {
  return { name, message: Number(message ?? -1), wire: wireOf(name) };
}

function fieldOf(line: string): Field {
  const [number = "", label = "", kind = "", ...name] = line.split(" ");
  const [first = "", second = "", third = "", fourth] = kind.split(":");
  const isMap = first === "map";
  return {
    number: Number(number),
    name: name.join(" "),
    label,
    kind: isMap ? kindOf(third, fourth) : kindOf(first, second === "" ? undefined : second),
    key: isMap ? kindOf(second, undefined) : null,
  };
}

function messageOf(lines: string): Message {
  const fields = lines.split("\n").filter((line) => line !== "").map(fieldOf);
  return {
    fields,
    byNumber: new Map(fields.map((field): [number, Field] => [field.number, field])),
    byName: new Map(fields.map((field): [string, Field] => [field.name, field])),
  };
}

/** The message at a place of the schema. */
export function messageAt(schema: Schema, place: number): Message {
  return schema.messages[place] ?? schema.root;
}

export function schemaOf(text: string): Schema {
  const end = text.indexOf("\n");
  // Each message ends in an empty line, also the one that has no fields.
  const messages: Message[] = [];
  let lines = "";
  for (const line of text.slice(end + 1).split("\n").slice(0, -1)) {
    if (line === "") {
      messages.push(messageOf(lines));
      lines = "";
    } else {
      lines += `${line}\n`;
    }
  }
  const root = messages[Number(text.slice(0, end))] ?? messageOf("");
  return { root, messages };
}
