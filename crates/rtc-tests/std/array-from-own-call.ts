// An array that a function of the same module gives, read as one of a wider element right there. The reads go through the
// conversion of the element also when the code of `map` or of `for` is inlined in the function that makes the call.
type Value = string | number | Value[];

function list(reply: Value): Value[] {
  if (Array.isArray(reply)) {
    return reply;
  }
  throw new Error(`no list: ${typeof reply}`);
}

function lists(reply: Value): Value[] {
  return list(reply).map((item) => list(item));
}

function pairs(reply: Value): [string, number][] {
  return list(reply).map((item) => {
    const [name, entries] = list(item);
    return [String(name), list(entries ?? []).length];
  });
}

function added(reply: Value, item: Value): number {
  const all: Value[] = list(reply);
  all.push(item);
  const last = all[all.length - 1];
  return Array.isArray(last) ? last.length : -1;
}

function names(): string[] {
  return ["a", "b"];
}

function wide(): string {
  const all: (string | number | undefined)[] = names();
  return all.map((item) => typeof item).join();
}

export function run(): string {
  const one = lists([["a", 2], ["c"]]);
  const two = lists([[["d"]]]);
  const three = pairs([["log", ["x", "y"]], ["other"]]);
  const four = pairs([]);
  return [
    JSON.stringify(one),
    JSON.stringify(two),
    JSON.stringify(three),
    JSON.stringify(four),
    `${added([1], [1, 2, 3])} ${added(["a"], "b")}`,
    wide(),
  ].join("\n");
}
