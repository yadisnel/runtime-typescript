// The member of a union that an object literal makes is the one that takes its literals, not the first with its names,
// and a test of the type leaves out the values whose own members have the same names (008 FR-001, 009 FR-010).
type Result<T> = { done: false; value: T } | { done: true; value: T | undefined };
type Shape = { kind: "text"; size: string } | { kind: "number"; size: number } | { kind: 0; size: null };

function result<T>(value: T, isLast: boolean): Result<T> {
  return isLast ? { done: true, value: undefined } : { done: false, value };
}

interface Parts {
  search?: string;
  hash?: string;
}

function searched(input: string | Parts): string {
  if (typeof input === "string") {
    return input;
  }
  return `${input.search}${input.hash}`;
}

export function run(): string {
  const lines: string[] = [];
  for (const [value, isLast] of [["a", false], ["b", true]] as const) {
    const { done, value: given } = result<string>(value, isLast);
    lines.push(`${done} ${given}`);
  }
  const list = result<number[]>([1, 2], true);
  lines.push(`${list.done} ${list.value}`);
  const shapes: Shape[] = [{ kind: "number", size: 2 }, { kind: "text", size: "two" }, { kind: 0, size: null }];
  lines.push(...shapes.map(({ kind, size }) => `${kind} ${typeof size} ${size}`));
  lines.push(searched("text"), searched({ search: "?a" }), searched({ hash: "#b" }));
  return lines.join("\n");
}
