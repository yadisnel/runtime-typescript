// Results with objects that their methods write: each evaluation gives other objects.
class Counter {
  #count = 0;
  readonly seen: string[] = [];
  constructor(readonly name: string, readonly parent?: Counter) {}
  next(): number { this.seen.push(this.name + this.#count); this.parent?.next(); return ++this.#count; }
}

const counter = comptime(() => new Counter("child", new Counter("parent")));
const held = comptime(() => ({ days: [new Date(0)], tags: new Map([["a", ["x"]]]), big: 2n ** 70n, both: 1.5 }));
const home = comptime(() => new URL("/shop?page=2", "https://example.com"));
const read = comptime(() => {
  const url = new URL("https://example.com/?a=1");
  url.searchParams.append("b", "2");
  return url;
});
const bytes = comptime(() => new Uint8Array([1, 2, 3]));

function made(): Counter {
  try {
    return comptime(() => new Counter("local"));
  } catch {
    return counter;
  }
}

export function run(): string {
  counter.next();
  const second = counter.next();
  const [first, other] = [made(), made()];
  first.next();
  held.days[0]?.setUTCFullYear(2000);
  held.days.push(new Date(1));
  held.tags.get("a")?.push("y");
  held.tags.set("b", []);
  home.searchParams.set("page", "3");
  read.searchParams.delete("a");
  read.hash = "end";
  bytes[1] = 9;
  bytes.reverse();
  let churn = "";
  for (let i = 0; i < 20_000; i++) churn = `${i}${churn.slice(0, 20)}`;
  return [
    `${second} ${counter.seen.join()} ${counter.parent?.seen.length} ${counter.parent?.next()}`,
    `${first === other} ${first.next()} ${other.next()} ${other.name} ${churn.length}`,
    `${held.days.map((day) => day.toISOString()).join()} ${held.big} ${held.both}`,
    `${[...held.tags].map(([key, values]) => key + values.join("")).join()} ${held.tags.size}`,
    `${bytes.join()} ${bytes.length}`,
    `${home.href} ${home.pathname} ${read.href}`,
  ].join("\n");
}
