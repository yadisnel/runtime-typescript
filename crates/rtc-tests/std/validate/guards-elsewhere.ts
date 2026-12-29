import { type Custom, custom, is, tryValidate } from "rt:validate";

// Type guards given to other functions, over optional chains and over unions (048 FR-007).

interface User {
  name: string;
}

interface Held {
  value?: unknown;
}

function isUser(value: unknown): value is User {
  return typeof value === "object" && value !== null && "name" in value;
}

function isShort(value: string | number): value is string {
  return typeof value === "string" && value.length < 3;
}

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name} ${error.code}` : "?";
}

function inChain(held: Held | null): string {
  return isUser(held?.value) ? "user" : "no";
}

function kind(value: string | number): string {
  if (isShort(value)) {
    return `short ${value.toUpperCase()}`;
  }
  try {
    return `number ${value.toFixed(1)}`;
  } catch (error) {
    return errorText(error);
  }
}

// A guard that refuses some of its values is right as long as nothing reads them.
function isShortText(value: string | number): string {
  return isShort(value) ? "short" : "other";
}

interface Circle {
  kind: "circle";
  radius: number;
}

interface Label {
  text: string;
  kind: "label";
}

function isBig(shape: Circle | Label): shape is Circle {
  return shape.kind === "circle" && shape.radius > 9;
}

function shape(of: Circle | Label): string {
  try {
    return isBig(of) ? `big ${of.radius}` : of.text;
  } catch (error) {
    return errorText(error);
  }
}

function isFilled(value: string): value is string {
  return value !== "";
}

function filled(value: string): string {
  try {
    return isFilled(value) ? value : `empty ${value}`;
  } catch (error) {
    return errorText(error);
  }
}

function wrong(values: unknown[]): string {
  try {
    return `${values.filter(isUser).length}`;
  } catch (error) {
    return errorText(error);
  }
}

interface Range {
  from: number;
  to: number;
}

function ordered(value: unknown): string {
  const result = tryValidate<{ range: Range & Custom<"in order"> }>(value);
  return result.ok ? `${result.value.range.to}` : result.error.message;
}

export function run(): string {
  const values: unknown[] = [JSON.parse('{"name":"a"}'), 1, JSON.parse('{"other":1}'), { name: "b" }, null];
  const users = values.filter(isUser);
  const lines = [users.map((user) => user.name).join("+"), values.find(isUser)?.name ?? "none"];
  lines.push(values.filter((value) => is<User>(value)).map((user) => user.name).join("+"));
  lines.push(values.values().filter(isUser).map((user) => user.name).toArray().join("+"));
  lines.push(values.values().find(isUser)?.name ?? "none", values.findLast(isUser)?.name ?? "none");
  lines.push(["ab", "abc", 2].filter(isShort).join("+"), wrong([JSON.parse('{"name":1}')]));
  // One loop, which has no call of `filter`.
  const named = values.map((value) => value).filter((value): value is User => isUser(value));
  lines.push(named.map((user) => user.name).join("+"));
  lines.push(inChain({ value: JSON.parse('{"name":"a"}') }), inChain({}), inChain(null));
  lines.push(kind("ab"), kind("abc"), kind(2), isShortText("abc"), isShortText("a"));
  lines.push(shape({ kind: "circle", radius: 10 }), shape({ text: "t", kind: "label" }), shape({ kind: "circle", radius: 1 }));
  lines.push(filled("a"), filled(""));
  custom<Range>("in order", (range) => (range.from <= range.to ? null : `${range.from} is after ${range.to}`));
  lines.push(ordered(JSON.parse('{"range":{"from":1,"to":2}}')), ordered(JSON.parse('{"range":{"from":3,"to":2}}')));
  return lines.join("\n");
}
