import { err, ok, type Result } from "rt:result";

interface Problem {
  readonly at: number;
  readonly text: string;
}

function digits(text: string): Result<number, Problem> {
  for (let i = 0; i < text.length; i += 1) {
    const unit = text.charCodeAt(i);
    if (unit < 48 || unit > 57) {
      return err({ at: i, text: text.charAt(i) });
    }
  }
  return ok(Number(text));
}

function half(value: number): Result<number, string> {
  return value % 2 === 0 ? ok(value / 2) : err(`${value} is odd`);
}

function told(result: Result<unknown, unknown>): string {
  return result.ok ? "ok" : "err";
}

export function run(): string {
  const lines: string[] = [];
  for (const text of ["42", "7", "4x"]) {
    const read = digits(text);
    const halved = read.mapErr((problem) => `${problem.text} at ${problem.at}`).andThen(half);
    lines.push(halved.match({ ok: (value) => `half ${value}`, err: (error) => error }));
    const kept = read.orElse((problem) => (problem.at > 0 ? ok(problem.text) : err("start")));
    lines.push(kept.match({ ok: (value) => `kept ${value}`, err: (error) => error }));
    lines.push(`${read.toOption().isSome()} ${halved.toOption().isNone()} ${told(read)} ${told(halved)}`);
    const size = read.map((value) => value * 2).mapErr((problem) => problem.at);
    lines.push(`${size.unwrapOr(-1)} ${size.unwrapOrElse((at) => at + 100)}`);
    if (read.isErr()) {
      lines.push(`error ${read.error.text}`);
    } else {
      lines.push(`value ${read.value}`);
    }
    if (halved.isOk()) {
      lines.push(`half ${halved.value + 1}`);
    }
  }
  const lists: Result<number[], Problem> = ok([1, 2, 3]);
  lines.push(lists.map((values) => values.map((value) => value * 2).join("-")).unwrapOr("none"));
  const flags: Result<boolean, bigint> = err(5n);
  lines.push(`${flags.unwrapOr(true)} ${flags.unwrapOrElse((error) => error > 5n)}`);
  const nested: Result<Result<number, string>, string> = ok(half(3));
  lines.push(nested.andThen((inner) => inner).match({ ok: (value) => `${value}`, err: (error) => error }));
  return lines.join("\n");
}
