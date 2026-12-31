// What a call infers when its values are of several types, and a function without a value where `undefined` goes.
function reduced(): string {
  const wide = [1, 2, 3].reduce((before: unknown, value) => typeof before === "boolean" && value > 1, true);
  const text = ["a", "b"].reduce((before: string | undefined, value) => `${before ?? "none"}${value}`, undefined);
  const plain = [1, 2].reduce((before, value) => before + value, 0);
  return `${String(wide)} ${String(text)} ${plain}`;
}

function nothing(): string {
  const given: string | undefined = (() => {})();
  const none: (() => string | undefined)[] = [() => {}, () => "one"];
  return `${String(given)} ${none.map((one) => String(one())).join()}`;
}

function change(value: number, index: number): number {
  return value * (index + 1);
}

async function likes(): Promise<string> {
  const like = { length: 2, 0: 3, 1: Promise.resolve(2) };
  const plain = { length: 2, 0: 3, 1: 2 };
  return `${(await Array.fromAsync(like, change)).join()} ${Array.from(plain, change).join()}`;
}

function parts(): string {
  const entries = [Object.entries(1).length, Object.entries(true).length, Object.entries(2n).length];
  const values = [Object.values(1).length, Object.values(false).length, Object.values(2n).length];
  return `${entries.join()} ${values.join()}`;
}

function places(): string {
  const list = [1, 2];
  const word = new String("hello");
  return `${list["1"]} ${list["-1"]} ${list["NaN"]} ${"abc"["1.5"]} ${"abc"["2"]} ${word[1]} ${word[-1]} ${word[11]}`;
}

function scripts(): string {
  const old = /\p{Script=Vithkuqi}\p{sc=Toto}\p{scx=Old_Uyghur}/u;
  return `${old.test("\u{10570}\u{1E290}\u{10F70}")} ${/^\p{Dash}+$/u.test("-\u2014")} ${/\p{Dash}/u.test("a")}`;
}

export async function run(): Promise<string> {
  return [reduced(), nothing(), await likes(), parts(), places(), scripts()].join("\n");
}
