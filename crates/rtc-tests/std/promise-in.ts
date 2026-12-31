// `in` on a promise, known by its type or not.
function has(value: unknown, key: string): boolean {
  return typeof value === "object" && value !== null && key in value;
}

function isThenable(value: unknown): boolean {
  return typeof value === "object" && value !== null && "then" in value;
}

function kindOfThen(value: unknown): string {
  return typeof value === "object" && value !== null && "then" in value ? typeof value.then : "none";
}

function hasMethod(value: unknown): boolean {
  return typeof value === "object" && value !== null && "then" in value && typeof value.then === "function";
}

function readThen(value: unknown): string {
  return typeof value === "object" && value !== null && "then" in value ? String(value.then) : "none";
}

export function run(): string {
  const promise = Promise.resolve(1);
  const names = ["then", "catch", "finally", "toString", "value", "length"];
  const unknown = names.map((name) => has(promise, name));
  const known = names.map((name) => name in promise);
  const others = [isThenable(promise), isThenable({ then: 1 }), isThenable({ next: 1 }), isThenable([1])];
  const kinds = [kindOfThen(promise), kindOfThen({ then: 1 }), kindOfThen([1])];
  const methods = [hasMethod(promise), hasMethod({ then: 1 }), hasMethod({ then: () => 1 }), readThen({ then: 1 })];
  const tag = [Symbol.toStringTag in promise, "then" in promise];
  return [unknown, known, others, kinds, methods, tag].map((list) => list.join()).join(" ");
}
