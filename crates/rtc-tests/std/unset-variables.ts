// A variable declared without a value, that a function reads before and after something gives it one.
function one(): number {
  return 1;
}

const early = one();
let make: () => number;
let text: string;
let count: number;
let maybe: string | undefined;

function told(read: () => string): string {
  try {
    return read();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "other";
  }
}

const size = (): string => `${text.length}`;
const before = [told(size), told(() => `${count}`), told(() => `${make()}`), told(() => `${maybe}`)];
make = () => 7;
text = "abc";
count = 2;

function inside(): string {
  let own: string;
  let given!: string;
  const read = (): string => own;
  const first = told(read);
  const set = (value: string): void => {
    given = value;
  };
  const second = told(() => given);
  const third = told(() => {
    return `${given}!`;
  });
  own = "own";
  set("given");
  return [first, second, third, read(), given].join(", ");
}

function looped(): string {
  const reads: (() => string)[] = [];
  for (let i = 0; i < 3; i++) {
    let item: string;
    reads.push(() => told(() => item));
    if (i !== 1) {
      item = `item ${i}`;
    }
  }
  return reads.map((read) => read()).join(", ");
}

export function run(): string {
  return [early, ...before, size(), make(), count, maybe, inside(), looped()].join("\n");
}
