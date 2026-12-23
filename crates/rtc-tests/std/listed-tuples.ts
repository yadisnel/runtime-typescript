interface Stack {
  push(value: string): number;
}

interface Turned {
  reverse(): string[];
}

interface Read {
  indexOf(value: string): number;
  join(by: string): string;
  readonly length: number;
}

function tried(change: () => void): string {
  try {
    change();
    return "changed";
  } catch (error) {
    return error instanceof TypeError ? `refused ${error.code}` : "other";
  }
}

// A tuple has a fixed size: what changes a list throws (JD-054), and what reads it does not.
export function run(): string {
  const pair: [string, string] = ["a", "b"];
  const stack: Stack = pair;
  const turned: Turned = pair;
  const read: Read = pair;
  return [
    tried(() => {
      stack.push("c");
    }),
    tried(() => {
      turned.reverse();
    }),
    `${read.indexOf("b")} ${read.join("-")} ${read.length}`,
  ].join("|");
}
