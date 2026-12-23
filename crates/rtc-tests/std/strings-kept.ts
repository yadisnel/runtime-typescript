// The strings that `split` and `Object.keys` make outlive the list they come in.
class Items<T> {
  constructor(readonly items: readonly T[]) {}
}
let all: string[] = [];
let one: string[] = [];
let words = new Items<string>([]);
let names: string[] = [];

function keep(text: string): void {
  all = text.split(" ").filter((word) => word !== "");
  one = [text.split(" ")[1]!];
  words = new Items(text.split(" ").filter((word) => word.length > 2));
  names = [Object.keys({ first: 1, second: 2 })[1]!];
}

export function run(): string {
  keep("aaa bb  ccc");
  return [all.join("|"), one.join("|"), words.items.join("|"), names.join("|")].join("\n");
}
