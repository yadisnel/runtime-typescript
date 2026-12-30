// The way of an exception: `finally`, the values it replaces, the classes of the errors and their causes.

const log: string[] = [];

class NotFound extends Error {
  override name = "NotFound";
  constructor(readonly id: number, options?: { cause?: Error }) {
    super(`no ${id}`, options);
  }
}

function replaced(way: number): string {
  try {
    log.push(`try ${way}`);
    if (way === 0) {
      return "returned";
    }
    if (way === 1) {
      throw new Error("thrown");
    }
    log.push("end");
  } catch (error) {
    log.push(`catch ${error}`);
    return "from catch";
  } finally {
    log.push("finally");
    if (way === 2) {
      return "from finally";
    }
  }
  return "after";
}

function loops(): string {
  const out: number[] = [];
  outer: for (let i = 0; i < 4; i += 1) {
    for (let j = 0; j < 4; j += 1) {
      try {
        if (j === 1) {
          continue outer;
        }
        if (i === 2) {
          break outer;
        }
        out.push(i * 10 + j);
      } finally {
        out.push(-1);
      }
    }
  }
  return out.join();
}

function kindOf(run: () => unknown): string {
  try {
    return `gave ${run()}`;
  } catch (error) {
    if (error instanceof NotFound) {
      return `${error.name} ${error.id} ${error.cause instanceof Error ? error.cause.message : "-"}`;
    }
    return error instanceof Error ? `${error.name}: ${error instanceof RangeError}` : "no error";
  }
}

function deep(level: number): number {
  if (level === 0) {
    throw new NotFound(7, { cause: new Error("the cause") });
  }
  try {
    return deep(level - 1) + 1;
  } finally {
    log.push(String(level));
  }
}

export function run(): string {
  const lines = [0, 1, 2, 3].map(replaced);
  lines.push(log.splice(0).join(), loops(), kindOf(() => deep(4)), log.splice(0).join());
  lines.push(kindOf(() => "x".repeat(-1)), kindOf(() => (1).toFixed(200)), kindOf(() => JSON.parse("{")));
  lines.push(kindOf(() => new Date(NaN).toISOString()), kindOf(() => decodeURIComponent("%")), kindOf(() => BigInt(1.5)));
  lines.push(kindOf(() => 1n / BigInt(0)), kindOf(() => new Intl.NumberFormat("x-y-z-1")), kindOf(() => [].reduce((a) => a)));
  const both = new AggregateError([new Error("a"), new TypeError("b")], "both");
  lines.push(`${both} ${both.errors.map(String).join()}`, String(new NotFound(1)), String(new Error()));
  return lines.join("\n");
}

console.log(run());
