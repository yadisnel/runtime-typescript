// `throw`, `catch` and `finally`, with every way out of them.
class NotFound extends Error {
  readonly key: string;
  constructor(key: string) {
    super(`no ${key}`);
    this.name = "NotFound";
    this.key = key;
  }
}

const lines: string[] = [];
const note = (text: string): void => {
  lines.push(text);
};

function risky(value: number): number {
  if (value < 0) {
    throw new RangeError(`negative ${value}`);
  }
  if (value === 7) {
    throw new NotFound("seven");
  }
  return value * 2;
}

function caught(value: number): string {
  let seen = "start";
  try {
    seen = "before";
    const double = risky(value);
    seen = `after ${double}`;
  } catch (error) {
    if (error instanceof NotFound) {
      return `${seen}, key ${error.key}`;
    }
    seen += error instanceof Error ? `, ${error.name}: ${error.message}` : ", another value";
  }
  return seen;
}

function returns(value: number): number {
  try {
    return risky(value);
  } catch {
    return -1;
  } finally {
    note(`finally ${value}`);
  }
}

function overrides(value: number): number {
  try {
    risky(value);
    return 1;
  } finally {
    if (value === 7) {
      return 2;
    }
    note("goes on");
  }
}

function nested(value: number): string {
  let out = "";
  try {
    try {
      out += "a";
      risky(value);
      out += "b";
    } finally {
      out += "c";
      try {
        risky(value - 1);
        out += "d";
      } catch (inner) {
        out += inner instanceof Error ? `(${inner.message})` : "?";
      } finally {
        out += "e";
      }
    }
    out += "f";
  } catch (error) {
    out += error instanceof Error ? `[${error.message}]` : "?";
  }
  return out;
}

function jumps(): string {
  let out = "";
  outer: for (let i = 0; i < 5; i++) {
    for (const step of [0, 1, 2]) {
      try {
        try {
          if (step === 1 && i === 1) {
            continue outer;
          }
          if (i === 3) {
            break outer;
          }
          if (step === 2) {
            continue;
          }
          out += `${i}${step} `;
        } finally {
          out += "x";
        }
      } finally {
        out += "y ";
      }
    }
  }
  return out;
}

function labelled(value: number): string {
  let out = "";
  whole: try {
    if (value === 1) {
      break whole;
    }
    out += "end";
  } finally {
    out += "!";
  }
  return out;
}

function swallows(): string {
  for (const value of [-1, 7]) {
    try {
      risky(value);
    } finally {
      note(`dropped ${value}`);
      continue;
    }
  }
  return "swallowed";
}

function rethrows(value: number): number {
  try {
    return risky(value);
  } catch (error) {
    note("rethrow");
    throw error;
  }
}

function replaces(): never {
  try {
    throw new Error("first");
  } finally {
    throw new TypeError("second");
  }
}

function captured(): () => string {
  try {
    throw new NotFound("closure");
  } catch (error) {
    const kept = (): string => (error instanceof NotFound ? error.key : "none");
    return kept;
  } finally {
    const last = (): string => "in finally";
    note(last());
  }
}

function text(run: () => string | number): string {
  try {
    return `${run()}`;
  } catch (error) {
    return error instanceof Error ? `${error.name}/${error.message}` : "another value";
  }
}

function retry(limit: number): number {
  let tries = 0;
  while (true) {
    try {
      tries++;
      if (tries < limit) {
        throw new Error("again");
      }
      return tries;
    } catch {
      continue;
    }
  }
}

export function run(): string {
  note(caught(2));
  note(caught(-2));
  note(caught(7));
  note(`${returns(3)} ${returns(-3)}`);
  note(`${overrides(1)} ${overrides(7)} ${text(() => overrides(-1))}`);
  note(`${nested(3)} ${nested(-1)} ${nested(0)} ${nested(8)}`);
  note(jumps());
  note(`${labelled(1)} ${labelled(2)}`);
  note(swallows());
  note(`${text(() => rethrows(4))} ${text(() => rethrows(7))}`);
  note(text(() => replaces()));
  note(captured()());
  note(`${retry(4)}`);
  let out = "";
  for (const line of lines) {
    out += `${line}\n`;
  }
  return out;
}
