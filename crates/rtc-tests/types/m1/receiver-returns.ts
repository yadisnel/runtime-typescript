// What a method gives when it is read from a type parameter: only one that returns `this` gives the parameter.
interface Chain {
  link(): Chain;
  self(): this;
}

function linked<T extends Chain>(chain: T): T {
  const same: T = chain.self().self();
  const other: T = chain.link();
  void other;
  return same;
}

function texts<K extends string>(key: K): K {
  const lower: K = key.toLowerCase();
  void lower;
  return key.trim();
}

function counts<N extends number>(count: N): N {
  return count.valueOf();
}

function lists<T extends string[]>(list: T): T {
  const sorted: T = list.sort();
  const filled: T = list.fill("a").copyWithin(0, 1);
  const copied: T = list.slice();
  void [sorted, filled, copied];
  return list.reverse();
}

class Stack extends Array<number> {
  readonly name = "stack";
}
const stack = new Stack();
stack.sort().name;
stack.fill(1).name;
stack.reverse().name;

const pair: [number, string] = [1, "a"];
const turned: null = pair.sort();
const plain: string = [2, 1].sort();

class Builder {
  set() {
    return this;
  }
  fresh() {
    return new Builder();
  }
}
function built<T extends Builder>(builder: T): T {
  const same: T = builder.set();
  void same;
  return builder.fresh();
}

void [linked, texts, counts, lists, turned, plain, built];
