try {
  throw new Error("x");
} catch (problem) {
  const problem = 1;
  console.log(problem);
}

try {
  throw new Error("y");
} catch ({ message, ...rest }) {
  let message = "";
  console.log(rest);
}

try {
  throw new Error("z");
} catch ([first]) {
  console.log(first);
}

interface Counter {
  n: number;
}

const counter = {
  n: 1,
  get value(this: Counter): number {
    return this.n;
  },
  set value(this: Counter, next: number) {
    this.n = next;
  },
};

class Holder {
  constructor(readonly self: this, other: Array<this>) {}
  get size(this: Holder): number {
    return 1;
  }
}

export { counter, Holder };
