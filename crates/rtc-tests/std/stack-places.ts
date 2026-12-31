// The column of each form of call in a stack, which is the one that Node gives.
const f = (): string => /main.ts:(\d+:\d+)/.exec(new Error("x").stack?.split("\n")[2] ?? "")?.[1] ?? "none";

class Parent {
  m(): string {
    return "parent";
  }
}

class Child extends Parent {
  readonly named = { of: (): string => f() };
  #x(): string {
    return "private";
  }
  override m(): string {
    return super.m() + this.#x() + this.named.of();
  }
}

function deeper(make: () => string): () => string {
  return make;
}

const all = { b: f, c: { b: f }, k: { ["b"]: f } };

function tag(_texts: TemplateStringsArray): string {
  return f();
}

export function run(): string {
  const maybe: { b: () => string } | undefined = Math.random() < 2 ? all : undefined;
  return [
    all.b(),
    all.c.b(),
    all.k["b"](),
    maybe?.b() ?? "",
    all.b?.(),
    (all.b)(),
    f(),
    deeper(f)(),
    tag`x`,
    new Child().m(),
    [1].map(() => f())[0] ?? "",
  ].join("\n");
}
