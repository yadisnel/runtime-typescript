// `console` (019 T038, T039): what each method writes, those of the standard error after a `!`, is what Node writes.
const KEY: unique symbol = Symbol("s");

interface Link {
  name: string;
  next?: Link;
}

function texts(): void {
  console.log();
  console.log("a", 1, true, null, undefined, 5n, -0, NaN);
  console.log("%s is %d of %i, %f", "x", 5.5, 5.5, "2.5", "rest", [1]);
  console.log("%% %j %O %o %c|", { a: [1] }, { b: { c: { d: {} } } }, [1], "color: red");
  console.log("%s %s", { a: { b: 1 } });
  console.log("100%", "%s", KEY);
  console.info("info");
  console.debug("debug %s", "x");
  console.warn("warn");
  console.error("error", { code: 1 });
}

function values(): void {
  console.log(["it's", 'say "x"', "a\nb", "\u0007"]);
  console.log({ a: 1, "b-c": [1, [2, [3, [4]]]], d: { e: { f: { g: 1 } } }, h: undefined });
  console.log(new Map<string, unknown>([["a", 1], ["b", { c: [] }]]), new Set([1, 2]), new Map<string, number>(), new Set<string>());
  console.log([new Date(0)], new Date(0), [[], {}]);
  console.log(Array.from({ length: 120 }, (_, i) => i * 3));
  console.log(Array.from({ length: 27 }, (_, i) => "x".repeat(i % 7)));
  console.log({ long: "x".repeat(60), other: "y".repeat(20) });
  const link: Link = { name: "own" };
  link.next = link;
  console.log(link, [link]);
}

function counters(): void {
  console.count();
  console.count("x");
  console.count();
  console.countReset();
  console.count();
  console.countReset("none");
  console.assert(true, "no");
  console.assert(false);
  console.assert(false, "it is %s", "wrong");
  console.assert(false, { a: 1 });
}

function groups(): void {
  console.group("first", 1);
  console.log("in\nside");
  console.group();
  console.warn({ a: 1 });
  console.groupEnd();
  console.log("back");
  console.groupEnd();
  console.groupEnd();
  console.log("out");
}

function tables(): void {
  console.table([{ a: 1, b: "x" }, { a: 2, c: true }]);
  console.table([1, "a", { z: 1 }]);
  console.table({ x: { v: 1 }, y: { v: 2 } });
  console.table([{ a: 1, b: 2 }], ["b"]);
  console.table(new Map([["k", 1], ["l", 2]]));
  console.table(new Set([1, 2]));
  console.table(5);
  console.dir({ a: { b: { c: { d: 1 } } } }, { depth: 0 });
  console.dir({ a: { b: { c: { d: { e: 1 } } } } }, { depth: null });
  console.dir("text");
}

function timers(): void {
  console.time();
  console.time();
  console.timeLog();
  console.timeLog("default", "and", { a: 1 });
  console.timeEnd();
  console.timeEnd();
  console.timeLog("none");
  console.trace("here %s", 1);
}

export function run(): string {
  texts();
  values();
  counters();
  groups();
  tables();
  timers();
  return "";
}
