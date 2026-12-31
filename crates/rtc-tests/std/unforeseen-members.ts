// A method, a getter or a setter of an object that the types do not foresee does not run, so nothing of the request stays
// in a variable of the module without the analysis of what outlives it. A value of another kind is not kept either.
// @requests: 3
type Given = { n: number; name: string };
type Runs = { run(given: Given): number };
type Shows = { shown: string };

const kept: Given[] = [];
let last: { x: string } | undefined;
let runs = 0;

class Quiet {
  // Only an object of the class has it, so the types tell another class with the same members from this one.
  #plus = 0;
  run(given: Given): number {
    return given.n + this.#plus;
  }
  get size(): number {
    return 1;
  }
  set size(_: number) {}
}

class Keeper {
  readonly other = "keeper";
  run(given: Given): number {
    runs++;
    kept.push(given);
    return given.n;
  }
  get size(): number {
    runs++;
    return 2;
  }
  set size(_: number) {
    runs++;
  }
}

class Base {
  n = 1;
}

class Grown extends Base {
  size = 5;
  grow(): number {
    return this.size;
  }
}

function attempt(name: string, action: () => unknown): string {
  try {
    return `${name} ${String(action())}`;
  } catch (error) {
    return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
  }
}

function methods(): string[] {
  const of: { d: Quiet } = { d: new Quiet() };
  const wide: { d: Quiet | Shows } = of;
  const hidden = { shown: "a", run: (given: Given) => kept.push(given), size: "text" };
  wide.d = hidden;
  const object: { d: Runs } = { d: { run: (given) => given.n } };
  const wideObject: { d: Runs | Shows } = object;
  wideObject.d = hidden;
  const keeper: { d: Quiet } = { d: new Quiet() };
  const wideKeeper: { d: Quiet | { other: string } } = keeper;
  wideKeeper.d = new Keeper();
  const grown: { d: Grown } = { d: new Grown() };
  const base: { d: Base } = grown;
  base.d = new Base();
  const name = `n${kept.length}`;
  return [
    attempt("method", () => of.d.run({ n: 3, name })),
    attempt("function", () => object.d.run({ n: 3, name })),
    attempt("class", () => keeper.d.run({ n: 3, name })),
    attempt("getter", () => keeper.d.size),
    attempt("setter", () => keeper.d.size = 4),
    attempt("subclass", () => grown.d.grow()),
    attempt("subclass-field", () => grown.d.size),
    attempt("subclass-write", () => grown.d.size = 9),
  ];
}

function keeps(): string[] {
  const texts: { d: { x: string } } = { d: { x: "a" } };
  const wideTexts: { d: { x: string } | { x: { deep: string } } } = texts;
  wideTexts.d = { x: { deep: `object of ${kept.length}` } };
  const objects: { d: { x: { deep: string } } } = { d: { x: { deep: "a" } } };
  const wideObjects: { d: { x: string } | { x: { deep: string } } } = objects;
  wideObjects.d = { x: `text of ${kept.length}` };
  return [
    attempt("object-as-text", () => {
      last = { x: texts.d.x };
      return last.x;
    }),
    attempt("text-as-object", () => {
      last = { x: objects.d.x.deep };
      return last.x;
    }),
    `${kept.length} ${runs} ${last === undefined}`,
  ];
}

export function run(): string {
  return [...methods(), ...keeps()].join("\n");
}
