import { err, ok, type Result } from "rt:result";

function parsed(text: string): Result<number, string> {
  const value = Number(text);
  return value === value ? ok(value) : err(`not a number: ${text}`);
}

function told(result: Result<number, string>): string {
  return result.match({ ok: (v) => `ok ${v}`, err: (e) => `err ${e}` });
}

export function run(): string {
  const lines: string[] = [];
  for (const text of ["12", "x"]) {
    const result = parsed(text);
    lines.push(told(result));
    lines.push(`${result.isOk()} ${result.isErr()} ${result.ok}`);
    lines.push(told(result.map((v) => v * 2)));
    lines.push(`${result.unwrapOr(7)} ${result.unwrapOrElse((e) => e.length)}`);
  }
  return lines.join("\n");
}
