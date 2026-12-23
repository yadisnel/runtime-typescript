// The symbols of the registry (019 FR-001): one for each key, which no weak collection takes (019 FR-005).

const SHARED: unique symbol = Symbol.for("app.shared");
const AGAIN: unique symbol = Symbol.for("app.shared");
const OTHER: unique symbol = Symbol.for("app.other");
const OWN: unique symbol = Symbol("app.shared");
const NAMELESS: unique symbol = Symbol.for("");
const LIKE_KNOWN: unique symbol = Symbol.for("Symbol.iterator");

function asSymbol(value: symbol): symbol {
  return value;
}

/** What `work` throws. */
function thrown(work: () => void): string {
  try {
    work();
  } catch (error) {
    return error instanceof TypeError ? `TypeError: ${error.message}` : "another error";
  }
  return "nothing";
}

export function run(): string {
  const out: string[] = [];
  const shared = asSymbol(SHARED);
  out.push(`${shared === AGAIN} ${shared === OTHER} ${shared === OWN} ${asSymbol(LIKE_KNOWN) === Symbol.iterator}`);
  out.push(`${String(SHARED)} ${SHARED.description} [${NAMELESS.description}] ${typeof SHARED}`);
  out.push(`${Symbol.keyFor(SHARED)} ${Symbol.keyFor(OTHER)} [${Symbol.keyFor(NAMELESS)}]`);
  out.push(`${Symbol.keyFor(OWN)} ${Symbol.keyFor(Symbol.iterator)} ${Symbol.keyFor(LIKE_KNOWN)}`);

  const keys = [SHARED, OWN, OTHER].map(Symbol.keyFor);
  out.push(keys.map((key) => key ?? "none").join(" "));

  const byObject = new WeakMap<WeakKey, number>();
  const seen = new WeakSet<WeakKey>();
  const registry = new FinalizationRegistry<string>(() => undefined);
  const box = { a: 1 };
  byObject.set(OWN, 1).set(box, 2).set(Symbol.iterator, 3);
  out.push(`${byObject.get(OWN)} ${byObject.get(box)} ${byObject.get(Symbol.iterator)}`);
  out.push(`${byObject.get(SHARED)} ${byObject.has(SHARED)} ${byObject.delete(SHARED)}`);
  out.push(`${seen.has(SHARED)} ${seen.delete(SHARED)}`);
  out.push(thrown(() => {
    byObject.set(SHARED, 4);
  }));
  out.push(thrown(() => {
    new WeakMap<symbol, number>([[OWN, 1], [SHARED, 2]]);
  }));
  out.push(thrown(() => {
    seen.add(SHARED);
  }));
  out.push(thrown(() => {
    new WeakRef(SHARED);
  }));
  out.push(thrown(() => {
    registry.register(SHARED, "held");
  }));
  out.push(thrown(() => {
    registry.register(box, "held", SHARED);
  }));
  out.push(thrown(() => {
    registry.unregister(SHARED);
  }));
  return out.join("\n");
}
