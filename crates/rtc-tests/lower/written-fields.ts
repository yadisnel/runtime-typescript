interface Meta { items?: number; title?: string; count?: number }
class Held { items = 1 }

function named(meta: Meta, title: string): void {
  meta.title = title;
}

function shown(meta: Meta): string {
  return `${meta.title ?? "none"}:${meta.count ?? 0}`;
}

function merged(outer: Meta, own: Meta): Meta {
  const all: Meta = { ...outer, ...own };
  const later = (): void => { all.count = (all.count ?? 0) + 1; };
  if (own.title === undefined) {
    all.title = "merged";
  }
  later();
  return all;
}

function filled<T>(value: T): { value: T; title?: string } {
  const made: { value: T; title?: string } = { value };
  made.title = "filled";
  return made;
}

export function run(): string {
  const held = new Held();
  named(held, "held");
  const small = { items: 2 };
  named(small, "small");
  let one: Meta = {};
  const first = one;
  one = held;
  one.count = 7;
  const parts = [shown(held), shown(small), shown(first), shown(merged({ count: 3 }, {})), shown(merged(held, { title: "own" }))];
  return `${parts.join(" ")} ${filled(1).title ?? ""} ${filled("a").title ?? ""} ${held.items + small.items}`;
}
