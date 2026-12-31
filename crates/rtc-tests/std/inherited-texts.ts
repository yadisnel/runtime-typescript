// An interface may declare a member that every object inherits, and an object without one of its own is of it.
interface Shown {
  toString(): string;
}

interface Local {
  size?: number;
  toLocaleString(): string;
}

class Plain {
  n = 1;
}

class Own {
  toString(): string {
    return "own";
  }
}

class Tagged {
  get [Symbol.toStringTag](): string {
    return "Tag";
  }
}

function texts(shown: Shown): string {
  return `${shown.toString()} ${shown} ${String(shown)}`;
}

export function run(): string {
  const empty: Shown = {};
  const written: Shown = { toString: () => "written" };
  const sized: Local = { size: 1 };
  const local: Local = { toLocaleString: () => "local" };
  const all = [empty, new Plain(), new Own(), new Tagged(), written, 5, "text", [1, 2]];
  const lines = all.map((shown) => texts(shown));
  return [
    ...lines,
    sized.toLocaleString(),
    local.toLocaleString(),
    Object.keys(sized).join(),
    Object.keys(empty).length,
    JSON.stringify(sized),
    "toString" in empty,
  ].join("\n");
}
