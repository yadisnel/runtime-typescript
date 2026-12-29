// The program of `fuzz/targets/json_typed.rs`: reads a text as a type with the decoder that the compiler makes, and also
// with `JSON.parse` and the validator of the type. It tells how they differ, and nothing when they do not.
import { json } from "rt:json";
import { tryValidate, ValidationError } from "rt:validate";

interface Leaf {
  kind: "leaf";
  value: f64;
}

interface Branch {
  kind: "branch";
  left: Tree;
  right?: Tree;
}

type Tree = Leaf | Branch;

interface Everything {
  id: i32;
  name: string;
  small?: u8;
  tags: (string | boolean | null)[];
  pair: [f64, string];
  level: "low" | "high" | 3;
  tree: Tree | null;
  "a/b~c"?: { deep: unknown };
}

/** The issues of an error, or its code for one of syntax. */
function told(error: unknown): string {
  if (error instanceof ValidationError) {
    return error.issues.map(({ path, code }) => `${path} ${code}`).sort().join("\n");
  }
  return error instanceof SyntaxError ? `${error.code} ${error.message}` : "another error";
}

/** What the two ways give for a text: the value as JSON, or the error. */
function decoded(text: string): string {
  const read = json.tryParse<Everything>(text);
  return read.isOk() ? JSON.stringify(read.value) : told(read.error);
}

function validated(text: string): string {
  try {
    const read = tryValidate<Everything>(JSON.parse(text));
    return read.isOk() ? JSON.stringify(read.value) : told(read.error);
  } catch (error) {
    return told(error);
  }
}

/** Whether a number of `value` is over the largest one: `JSON.parse` takes it and `rt:json` does not. */
function isEndless(value: unknown): boolean {
  if (typeof value === "number") {
    return !Number.isFinite(value);
  }
  return typeof value === "object" && value !== null && Object.values(value).some(isEndless);
}

function hasEndless(text: string): boolean {
  try {
    return isEndless(JSON.parse(text));
  } catch {
    return false;
  }
}

/** The harness gives two texts to every program. */
export function run(text: string, _: string): string {
  const [one, other] = [decoded(text), validated(text)];
  return one === other || hasEndless(text) ? "" : `the decoder gives:\n${one}\nand the validator:\n${other}`;
}
