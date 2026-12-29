// The copy of an array or a tuple that a predicate or `Array.isArray` takes as an array that can be written (JD-043,
// JD-065): a write throws.
function isTexts(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((one) => typeof one === "string");
}
function isMixed(value: unknown): value is (string | number)[] {
  return Array.isArray(value);
}
function told(write: () => void): string {
  try {
    write();
    return "written";
  } catch (error) {
    return error instanceof TypeError ? `${error.code}` : "other";
  }
}
function texts(list: readonly string[]): string {
  if (!isTexts(list)) {
    return "none";
  }
  const writes = [
    () => void list.push("n"),
    () => {
      list[0] = "n";
    },
    () => {
      list.length = 1;
    },
    () => void list.pop(),
    () => void list.shift(),
    () => void list.unshift("n"),
    () => void list.splice(0, 1),
    () => void list.reverse(),
    () => void list.sort((a, b) => (a < b ? 1 : -1)),
    () => void list.fill("n"),
    () => void list.copyWithin(0, 1),
  ];
  return `${writes.map(told).join()} ${list.join()} ${Object.isFrozen(list)}`;
}
function held(value: unknown): string {
  const push = (): void => {
    if (Array.isArray(value)) {
      value.push("n");
    }
  };
  const shorten = (): void => {
    if (Array.isArray(value)) {
      value.length = 0;
    }
  };
  return `${told(push)} ${told(shorten)} ${Array.isArray(value) ? value.length : -1}`;
}
function mixed(list: readonly (string | number)[]): string {
  const push = (): void => {
    if (isMixed(list)) {
      list.push(3);
    }
  };
  return `${told(push)} ${list.join()}`;
}
function here(pair: [string, string]): string {
  const list: readonly string[] = pair;
  try {
    if (isTexts(list)) {
      list.push("n");
    }
    return "written";
  } catch {
    return `refused ${list.length}`;
  }
}

export function run(): string {
  const pair: [string, string] = ["a", "b"];
  const either: [string, number] = ["c", 1];
  const wide: readonly string[] = pair;
  const own = ["x", "y"];
  const copy = [...wide];
  copy.push("z");
  return [
    texts(pair),
    held(wide),
    mixed(either),
    here(pair),
    held(own),
    own.length,
    mixed(["d", 2]),
    copy.join(),
    wide.map((one) => `${one}!`).join(),
    pair.join(),
  ].join("\n");
}
