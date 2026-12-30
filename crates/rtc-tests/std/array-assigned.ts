// A new list that several places get from one assignment is one list (009 FR-001).

interface Cache {
  names?: string[];
  pairs?: [string, number];
  either?: string[] | number[];
}

/** `x = y = []`, with places of one type. */
function chained(): string {
  let first: number[] = [1, 2];
  let second: number[] = [3];
  const before = first.length + second.length;
  first = second = [];
  second.push(4);
  first.push(5);
  return `${before} ${first.join()} ${second.join()} ${first === second}`;
}

/** The same with elements, and with the type of a place wider than the other. */
function filled(): string {
  let wide: (number | string)[] | undefined;
  let own: (number | string)[] = [];
  const empty = `${wide === undefined} ${own.length}`;
  wide = own = [1, "a"];
  own.push("b");
  return `${empty} ${wide.join()} ${wide === own}`;
}

/** Places whose type is one of two lists. */
function either(): string {
  let first: string[] | number[] = ["a"];
  let second: string[] | number[] = [1];
  const before = first.length + second.length;
  first = second = [];
  (second as number[]).push(1);
  return `${before} ${first.length} ${second.length} ${first === second}`;
}

/** What `??=` and `||=` give is the list that they put in the place. */
function kept(): string {
  const cache: Cache = {};
  const names = cache.names ??= [];
  names.push("a");
  (cache.names ??= []).push("b");
  const again = cache.names ||= [];
  again.push("c");
  const pairs = cache.pairs ??= ["d", 1];
  pairs[1] += 1;
  const one = cache.either ??= [];
  return `${cache.names.join()} ${names === cache.names} ${cache.pairs.join()} ${one === cache.either}`;
}

class Queue {
  waiting: string[];
  all: string[];

  constructor() {
    this.waiting = this.all = [];
    this.all.push("first");
  }
}

function given(list: string[]): string[] {
  list.push("given");
  return list;
}

/** An assignment as an argument, and one in a condition. */
function used(): string {
  let list: string[] = ["x"];
  const had = list.length;
  const same = given(list = []) === list;
  const queue = new Queue();
  let other: string[] | undefined;
  const size = (other = []).length;
  other.push("later");
  return `${had} ${list.join()} ${same} ${queue.waiting.join()} ${size} ${other.join()}`;
}

export function run(): Promise<string> {
  return Promise.resolve([chained(), filled(), either(), kept(), used()].join("\n"));
}
