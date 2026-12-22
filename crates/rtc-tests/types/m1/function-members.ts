// `call`, `apply` and `bind` have the parameters and the result of the function; its `name` and `length` are read-only.
function add(a: number, b: string): string {
  return b + a;
}

function join(separator: string, ...parts: number[]): string {
  return separator + parts.length;
}

function first<T extends { id: number }>(items: T[], from?: number): T | undefined {
  return items[from ?? 0];
}

class Account {
  static made = 0;
  static open(count: number): number {
    this.made += count;
    return this.made;
  }
  constructor(readonly owner: string) {}
  greet(word: string): string {
    return word + this.owner;
  }
}

const one: string = add.call(null, 1, "a");
const two: string = add.apply(null, [1, "a"]);
const three: (b: string) => string = add.bind(null, 1);
const four: () => string = add.bind(null, 1, "a");
const five: (...parts: number[]) => string = join.bind(null, "-", 1, 2);
const six: string = join.apply(null, ["-", 1, 2]);
const account = new Account("me");
const seven: string = account.greet.call(account, "hi ");
const eight: number = Account.open.call(Account, 1);
const nine: string = add.name;
const ten: number = Account.length + add.length;
const generic: { id: number } | undefined = first.call(null, [{ id: 1 }]);

add.call(null, "1", "a");
add.call(null, 1);
add.call(null, 1, "a", 2);
add.apply(null, [1]);
add.apply(null);
join.bind(null, 1);
const wrong: number = add.bind(null, 1)("a");
const rest: string = join.bind(null, "-")("2");
account.greet.name = "other";
account.greet.length = 1;
Account.open.apply(Account, ["1"]);

export { one, two, three, four, five, six, seven, eight, nine, ten, generic, wrong, rest };
