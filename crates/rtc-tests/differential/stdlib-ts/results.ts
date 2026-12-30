// `rt:result` with the values that may be missing or be errors.
import { Err, err, none, Ok, ok, type Option, Result, some } from "rt:result";

function digit(text: string): Result<number, string> {
  return /^\d$/.test(text) ? ok(Number(text)) : err(`"${text}" is no digit`);
}

function half(n: number): Option<number> {
  return n % 2 === 0 ? some(n / 2) : none;
}

function told<T, E>(result: Result<T, E>): string {
  return result.match({ ok: (value) => `ok ${value}`, err: (error) => `err ${error}` });
}

export function run(): string {
  const lines = ["7", "x", ""].map((text) => told(digit(text).map((n) => n + 1).mapErr((why) => why.length)));
  lines.push(["4", "3", "?"].map((text) => digit(text).unwrapOr(-1)).join());
  lines.push([8, 6, 5].map((n) => half(n).andThen(half).unwrapOr(-1)).join());
  lines.push(told(Result.all([digit("1"), digit("2")]).map((all) => all.join("+"))));
  lines.push(told(Result.all([digit("1"), digit("b"), digit("c")]).map((all) => all.join("+"))));
  lines.push(`${digit("1") instanceof Ok} ${digit("a") instanceof Err} ${digit("1").isOk()} ${half(3).isNone()}`);
  try {
    digit("z").unwrap();
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "another");
  }
  return lines.join("\n");
}

console.log(run());
