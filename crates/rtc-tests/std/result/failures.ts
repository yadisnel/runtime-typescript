import { err, none, ok, Option, Result, some } from "rt:result";

function thrown(f: () => void): string {
  try {
    f();
    return "nothing";
  } catch (error) {
    if (!(error instanceof Error)) {
      return "no error";
    }
    const cause = error.cause instanceof Error ? ` <- ${error.cause.message}` : "";
    return `${error.name} ${error.code ?? "-"} ${error.message}${cause}`;
  }
}

function risky(text: string): number {
  if (text === "") {
    throw new RangeError("empty");
  }
  return text.length;
}

async function later(text: string): Promise<number> {
  return risky(text);
}

export async function run(): Promise<string> {
  const failed: Result<number, string> = err("no");
  const broken: Result<number> = err(new RangeError("out"));
  const absent: Option<number> = none;
  const lines = [
    thrown(() => {
      failed.unwrap();
    }),
    thrown(() => {
      failed.expect("a number");
    }),
    thrown(() => {
      broken.unwrap();
    }),
    thrown(() => {
      broken.expect("a number");
    }),
    thrown(() => {
      absent.unwrap();
    }),
    thrown(() => {
      ok(1).unwrap();
      some(1).unwrap();
      ok(1).expect("a number");
    }),
  ];
  for (const text of ["abc", ""]) {
    const tried = Result.try(() => risky(text));
    lines.push(tried.match({ ok: (v) => `${v}`, err: (e) => e.message }));
    const waited = await Result.fromPromise(later(text));
    lines.push(waited.match({ ok: (v) => `${v}`, err: (e) => e.message }));
  }
  lines.push(`${Option.from<string>(null).isNone()} ${Option.from("a").unwrap()}`);
  return lines.join("\n");
}
