const pairs = new Map([["", true], ["hello", true]]);
const [[k1, v1], [k2, v2]] = pairs;
for (const [key, value] of pairs) {
  const wrong: number = key;
  const right: boolean = value;
  export_(wrong, right);
}
function export_(...all: unknown[]): void {
  all.length;
}
export_(k1, v1, k2, v2);

const named = new Map<string, number>();
const got: string = named.get("a");
named.set(1, 2);
named.nope;
named.size = 1;
new Map<string>();
new Map<string, number, 1>();
new WeakMap<object>();
new Set<string, number>();
new Date<string>();

const unique = new Set([1, 2]);
unique.add("x");
for (const item of unique) {
  const text: string = item;
  export_(text);
}

let bytes = new Int8Array(1);
const words = new Uint8Array(2);
bytes = words;
const first: number = bytes[0];
bytes[0] = 1;
bytes[0] = "x";
bytes.nope;
export_(first, got);

BigInt(1n);
BigInt(true);
BigInt(Symbol());
BigInt({ e: 1 });
BigInt(null);
BigInt();
new DataView(new ArrayBuffer(3));
new DataView(new Uint8Array(32));
Atomics.pause();
RegExp.escape("x");
new Intl.DurationFormat("en");
new Intl.Locale();
new Intl.DisplayNames();
new Intl.DisplayNames("en");
new Intl.DisplayNames("en", {});
const [part] = new Intl.NumberFormat().formatToParts();
part.type;
const format: Intl.NumberFormat = new Intl.NumberFormat();
format.format(1);

function matches(match: RegExpMatchArray, exec: RegExpExecArray): void {
  match[0].length;
  match[9].length;
  match.index + 0;
  match.groups["a"].length;
  match.groups = undefined;
  exec.index + 0;
  match = exec;
  exec = match;
  const texts: string[] = exec;
  export_(texts, texts.length, exec.length.toFixed());
}
const all = [.../\w/g[Symbol.matchAll]("x")];
const { index, input } = all[0];
export_(index, input, matches);
const strings: TemplateStringsArray = {};
Array = function (n: number): number {
  return n;
};
export { strings };
