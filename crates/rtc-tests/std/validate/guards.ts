// A type guard of the program over values that `JSON.parse` made: the value it accepts is one of its type from then on
// (048 FR-007, JD-058).

interface User {
  name: string;
  tags: string[];
  home: { city: string };
}

interface Held {
  value: unknown;
}

function isUser(value: unknown): value is User {
  return typeof value === "object" && value !== null && "name" in value;
}

function isText(value: unknown): value is string {
  return value !== null;
}

function assertUser(value: unknown): asserts value is User {
  if (!isUser(value)) {
    throw new Error("no user");
  }
}

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name} ${error.code}` : "?";
}

function shown(value: unknown): string {
  try {
    return isUser(value) ? `${value.name} ${value.tags.length} ${value.home.city}` : "no";
  } catch (error) {
    return errorText(error);
  }
}

function asserted(value: unknown): string {
  try {
    assertUser(value);
    return value.home.city;
  } catch (error) {
    return errorText(error);
  }
}

function text(value: unknown): string {
  try {
    return isText(value) ? value.toUpperCase() : "null";
  } catch (error) {
    return errorText(error);
  }
}

function pick<T>(value: unknown, test: (v: unknown) => v is T): T | null {
  return test(value) ? value : null;
}

function inProperty(held: Held): string {
  return isUser(held.value) ? held.value.tags.join("+") : "no";
}

function captured(value: unknown): () => string {
  return () => (isUser(value) ? value.home.city : "no");
}

let global: unknown = null;

function inGlobal(): string {
  return isUser(global) ? global.name : "no";
}

export function run(): string {
  const text1 = '{"name":"b","tags":["y","z"],"home":{"city":"d"},"more":1}';
  const made: User = { name: "a", tags: ["x"], home: { city: "c" } };
  const parsed: unknown = JSON.parse(text1);
  const lines = [shown(made), shown(parsed), shown(JSON.parse('{"name":1}')), shown(JSON.parse("[1]")), shown(null)];
  lines.push(asserted(JSON.parse(text1)), asserted(3), asserted(JSON.parse('{"name":"a"}')));
  lines.push(text("a"), text(null), text(4));
  lines.push(pick(parsed, isUser)?.name ?? "null", pick(3, isUser)?.name ?? "null");
  const held: Held = { value: JSON.parse(text1) };
  lines.push(inProperty(held), inProperty({ value: 1 }));
  const later = captured(JSON.parse(text1));
  lines.push(later(), later(), captured(1)());
  lines.push(inGlobal());
  global = JSON.parse(text1);
  lines.push(inGlobal(), inGlobal());
  return lines.join("\n");
}
