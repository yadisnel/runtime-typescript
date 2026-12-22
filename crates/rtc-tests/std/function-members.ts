function add(a: number, b: number): number {
  return a * 10 + b;
}

function join(first: string, ...more: (string | number)[]): string {
  return `${first}:${more.join("+")}`;
}

function same<T>(value: T): T {
  return value;
}

class Counter {
  static made = 7;
  static twice(by: number): number {
    return this.made * by;
  }
  constructor(public count: number) {}
  more(by: number): number {
    this.count += by;
    return this.count;
  }
  plain(text: string): string {
    return `<${text}>`;
  }
}

class Doubled extends Counter {
  static override made = 100;
  override more(by: number): number {
    return super.more(by * 2);
  }
}

function failure(work: () => number): string {
  try {
    return `${work()}`;
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "other";
  }
}

function methods(): string {
  const counter = new Counter(1);
  const doubled = new Doubled(5);
  const more = counter.more;
  const bound = more.bind(counter);
  const again = bound.bind(doubled);
  const own = doubled.more.bind(doubled, 3);
  const parts = [
    bound(2),
    again(2),
    counter.count,
    own(),
    own(),
    more.call(doubled, 1),
    doubled.more.call(doubled, 1),
    more.apply(counter, [4]),
    counter.plain.call(undefined, "p"),
    counter.plain.bind(null, "q")(),
  ];
  return parts.join();
}

function statics(): string {
  const twice = Counter.twice.bind(Counter);
  const other = Counter.twice.bind(Doubled, 3);
  return `${twice(2)} ${other()} ${Counter.twice.call(Doubled, 1)} ${Counter.twice.apply(Counter, [1])}`;
}

function local<T>(value: T, times: number): string {
  let calls = 0;
  function count(by: number): number {
    calls += by;
    return calls;
  }
  const listed = (more: number): T[] => [value, value, value].slice(0, more);
  const four = count.bind(undefined, 4);
  four();
  count.call(undefined, times);
  return `${calls} ${listed.apply(undefined, [2]).join()}`;
}

function maybe(counter: Counter | undefined): string {
  const { more } = new Counter(0);
  return failure(() => more.call(counter, 1));
}

function order(): string {
  const seen: string[] = [];
  const note = (name: string, value: number): number => {
    seen.push(name);
    return value;
  };
  const bound = add.bind(note("this", 0), note("a", 1));
  const total = bound(note("b", 2)) + add.call(note("this", 0), note("a", 3), note("b", 4));
  return `${total} ${seen.join()}`;
}

const halved = (n: number): number => n / 2;

class Unnamed {}

function constants(): string {
  const counter = new Counter(0);
  const inner = function (a: string, b = 1, c?: number): string {
    return a + b + c;
  };
  const names = [add.name, halved.name, Counter.name, Counter.twice.name, counter.more.name, inner.name];
  const lengths = [add.length, join.length, inner.length, Counter.length, Unnamed.length, counter.plain.length];
  return `${names.join()} ${lengths.join()} ${((a: number): number => a).length}`;
}

export function run(): string {
  const pair: [number, number] = [1, 2];
  const words = ["x", "y"];
  const five = add.bind(undefined, 5);
  const joined = join.bind(undefined, "a", "b", 3);
  const lines = [
    [add.call(undefined, 1, 2), add.apply(undefined, pair), add(...pair), five(3), add.bind(null, 6, 7)()].join(),
    [join.call(null, "k", ...words), join.apply(null, ["k", 1, "z"]), join("t", ...pair)].join(),
    [joined(), joined("c"), joined(4, ...words), joined.bind(null, "d")("e")].join(),
    [same.bind(undefined)("s") === "s", same.call(undefined, 4) === 4, words.map((word) => join.bind(null, "m")(word)).join("|")].join(),
    methods(),
    statics(),
    [maybe(new Counter(1)), maybe(undefined)].join(),
    order(),
    constants(),
    `${local("t", 1)} ${local(7, 2)}`,
  ];
  return lines.join("\n");
}
