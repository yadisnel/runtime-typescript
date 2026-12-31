// @environment
// `globalThis.name` is the global of that name, and `"name" in globalThis` says whether there is one.
function max(): number {
  const Math = { max: (): number => 7 };
  return Math.max() + globalThis.Math.max(1, 2);
}

export function run(): string {
  const file = new globalThis.File(["a"], "n");
  const sizes = new globalThis.Map<string, number>([["a", 1]]);
  const failure = new globalThis.TypeError("no");
  const encode = globalThis.encodeURIComponent;
  const known: unknown = sizes;
  return [
    "File" in globalThis,
    "Array" in globalThis,
    "undefined" in globalThis,
    "globalThis" in globalThis,
    "TypeError" in globalThis,
    "nothing" in globalThis,
    "document" in globalThis,
    typeof globalThis,
    typeof globalThis === "undefined",
    typeof globalThis.File,
    typeof globalThis.structuredClone,
    typeof globalThis.crypto,
    typeof globalThis.Math,
    typeof Math,
    typeof JSON,
    typeof Array,
    typeof Promise,
    typeof Object,
    file.name,
    sizes.size,
    failure.message,
    failure instanceof globalThis.TypeError,
    known instanceof globalThis.Map,
    encode("a b"),
    globalThis.parseInt("4"),
    globalThis.crypto.randomUUID().length,
    globalThis.URL.canParse("http://a.b"),
    globalThis.Array.isArray([]),
    globalThis.Object.keys({ a: 1 }),
    max(),
  ].join();
}
