// What a function gives and what it throws when `finally` leaves it, in loops with labels.

const log: string[] = [];

function replaced(): string {
  try {
    return "try";
  } finally {
    log.push("finally");
  }
}

function kept(): number {
  let value = 1;
  try {
    return value;
  } finally {
    value = 2;
    log.push(`value ${value}`);
  }
}

function nested(depth: number): string {
  try {
    if (depth === 0) {
      throw new RangeError("deep");
    }
    return nested(depth - 1);
  } catch (error) {
    if (depth === 2) {
      return error instanceof RangeError ? `caught at ${depth}` : "another error";
    }
    throw error;
  } finally {
    log.push(`out ${depth}`);
  }
}

function labelled(): string {
  const seen: string[] = [];
  outer: for (let a = 0; a < 4; a += 1) {
    for (let b = 0; b < 4; b += 1) {
      try {
        if (b === 1) {
          continue;
        }
        if (b === 2) {
          continue outer;
        }
        if (a === 2) {
          break outer;
        }
        seen.push(`${a}${b}`);
      } finally {
        seen.push(".");
      }
    }
  }
  return seen.join("");
}

class NotFound extends Error {
  override readonly name = "NotFound";
  constructor(readonly id: number, cause: Error) {
    super(`no ${id}`, { cause });
  }
}

export function run(): string {
  log.push(replaced(), String(kept()), nested(4), labelled());
  try {
    try {
      throw new TypeError("first");
    } catch (error) {
      throw new NotFound(7, error instanceof Error ? error : new Error("none"));
    }
  } catch (error) {
    if (error instanceof NotFound && error.cause instanceof Error) {
      log.push(`${error} ${error.id} ${error.cause} ${error instanceof Error} ${error instanceof TypeError}`);
    }
  }
  switch (log.length % 3) {
    case 0:
    case 1:
      log.push("zero or one");
      break;
    default:
      log.push("other");
  }
  return log.join("\n");
}

console.log(run());
