// A clause of a `switch` tells which literals its value may be.
type Part = { kind: "a" | "b"; n: number } | { kind: "c" };

export function part(kind: string): Part | undefined {
  switch (kind) {
    case "a":
    case "b":
      return { kind, n: 1 };
    case "c":
      return { kind };
    default:
      return undefined;
  }
}

export function level(n: number | boolean): 1 | 2 | undefined {
  switch (n) {
    case 1:
    case 2:
      return n;
    default:
      return undefined;
  }
}

export function wrong(kind: string, other: string): "a" | undefined {
  switch (kind) {
    case "a":
      return kind;
    case "b":
      return kind;
    case other:
      return kind;
    default:
      return undefined;
  }
}

function read(): string {
  return "a";
}

// A property that is only a name keeps the literal as one with its value does.
export function named(): Part {
  const kind = read();
  if (kind === "a") {
    return { kind, n: 1 };
  }
  switch (kind) {
    case "b":
      return { kind, n: 2 };
    default:
      return { kind: "c" };
  }
}

export function widened(): { kind: string } {
  const kind = "a";
  const made = { kind };
  made.kind = "other";
  return made;
}
