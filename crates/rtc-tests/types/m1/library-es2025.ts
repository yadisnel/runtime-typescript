const empty: Set<string> = new Set();
const letters = new Set(["a", "b"]);
const digits = new Set([1, 2]);
const both: Set<string | number> = letters.union(digits);
const wrong: Set<string> = letters.union(digits);
const shared: boolean = letters.isDisjointFrom(empty);
letters.union([1]);

const doubled = digits.values().map((digit) => digit * 2);
const kept: number[] = doubled.filter((digit) => digit > 2).toArray();
const text: string = doubled.reduce((sum, digit) => sum + digit, 0);
const from = Iterator.from([1n]).take(1);
for (const item of from) {
  const big: bigint = item;
  const small: number = item;
  export_(big, small);
}
function* count() {
  yield 1;
}
count().drop(1).forEach((value) => value.nope);

const half = new Float16Array(2);
half[0] = "x";
new DataView(half.buffer).setFloat16(0, 1.5, true);
const rounded: number = Math.f16round(1.1);
const escaped: number = RegExp.escape("a.b");
const bytes = Uint8Array.fromBase64("AA==", { alphabet: "base64url" });
Uint8Array.fromBase64("AA==", { alphabet: "base32" });
const hex: string = bytes.toHex();
const tried: Promise<string> = Promise.try(() => "a");
const length: string = new Intl.DurationFormat("en").format({ hours: 1 });
new Intl.DurationFormat("en").format({ hours: "1" });
function export_(...all: unknown[]): void {
  all.length;
}
export_(both, wrong, shared, kept, text, rounded, escaped, hex, tried, length);
