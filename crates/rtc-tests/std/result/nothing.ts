// `ok()` is the result of what gives no value: `Result<void, E>`.
import { err, ok, Result } from "rt:result";

function saved(name: string): Result<void, string> {
  if (name === "") {
    return err("no name");
  }
  return ok();
}

function told(result: Result<void, string>): string {
  return result.match({ ok: () => "saved", err: (error) => error });
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const name of ["a", ""]) {
    const result = saved(name);
    lines.push(told(result), `${result.ok} ${result.isOk()} ${result.isErr()}`);
    lines.push(told(result.andThen(() => saved(""))), told(result.orElse(() => ok())));
    lines.push(result.map(() => name.length).match({ ok: (length) => `${length}`, err: (error) => error }));
    lines.push(`${result.toOption().isSome()}`);
  }
  let calls = 0;
  const count = (): void => {
    calls += 1;
  };
  lines.push(`${Result.try(count).ok} ${calls}`);
  const waited = await Result.fromPromise(Promise.resolve());
  lines.push(`${waited.isOk()}`);
  const all = Result.all([saved("a"), saved("b")]);
  lines.push(all.match({ ok: (values) => `${values.length}`, err: (error) => error }));
  return lines.join("\n");
}
