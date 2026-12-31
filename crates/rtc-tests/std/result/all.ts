// `Result.all`: the values of a list of results, or the first error. A tuple of results gives a tuple.
import { err, ok, Result } from "rt:result";

class Refused extends Error {}

function positive(n: number): Result<number, string> {
  return n > 0 ? ok(n) : err(`low ${n}`);
}

function known(name: string): Result<string, Refused> {
  return name === "" ? err(new Refused("no name")) : ok(name);
}

function shown<T, E>(result: Result<T, E>, show: (value: T) => string): string {
  return result.match({ ok: show, err: (error) => `error ${error instanceof Error ? error.message : `${error}`}` });
}

export function run(): string {
  const out: string[] = [];
  const sum = (numbers: number[]) => `${numbers.length} ${numbers.reduce((a, b) => a + b, 0)}`;
  out.push(shown(Result.all([1, 2, 3].map(positive)), sum));
  out.push(shown(Result.all([1, -2, -3].map(positive)), sum));
  out.push(shown(Result.all([] as Result<number, string>[]), sum));
  const pair = (n: number, name: string) => Result.all([positive(n), known(name)] as const);
  const both: Result<readonly [number, string], string | Refused> = pair(4, "four");
  out.push(shown(both, ([n, name]) => `${n + 1} ${name.toUpperCase()}`));
  out.push(shown(pair(4, ""), ([n, name]) => `${n} ${name}`));
  out.push(shown(pair(0, ""), ([n, name]) => `${n} ${name}`));
  out.push(`${Result.all([]).unwrap().length}`);
  const errors = Result.all([ok(1), ok(2)]);
  out.push(errors.ok ? `${errors.value[1]}` : "never");
  return out.join("\n");
}
