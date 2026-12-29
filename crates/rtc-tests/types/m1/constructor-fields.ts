// The ways through a constructor that give a field a value (TS2564).
declare const some: boolean;
declare const list: number[];
declare const kind: "a" | "b";
declare function fails(): never;

class Tries {
  both: number;
  one: number;
  last: number;
  constructor() {
    try {
      this.both = 1;
      this.one = 1;
    } catch {
      this.both = 2;
    } finally {
      this.last = 3;
    }
  }
}

class Expressions {
  first: number;
  second: number;
  either: number;
  maybe: number;
  argument: number;
  test: number;
  other: number;
  constructor() {
    this.first = this.second = 1;
    this.other = some ? (this.either = 1) : (this.either = 2);
    if (some && (this.maybe = 1) > 0) {
      list.push((this.argument = 1));
    } else {
      this.argument = 1;
    }
    if ((this.test = 1) > 0) {
      list.push(1);
    }
  }
}

class Loops {
  once: number;
  never: number;
  forever: number;
  left: number;
  inner: number;
  constructor() {
    do {
      this.once = 1;
    } while (some);
    for (const one of list) {
      this.never = one;
    }
    while (true) {
      this.forever = 1;
      if (some) {
        this.left = 1;
        break;
      }
      if (list.length > 1) {
        this.inner = 1;
        continue;
      }
    }
  }
}

class Labels {
  out: number;
  after: number;
  constructor() {
    outer: {
      this.out = 1;
      if (some) {
        break outer;
      }
      this.after = 1;
    }
  }
}

class Clauses {
  all: number;
  none: number;
  every: number;
  constructor(text: string) {
    switch (text) {
      case "x":
        this.all = 1;
        this.none = 1;
        break;
      default:
        this.all = 2;
    }
    switch (kind) {
      case "a":
        this.every = 1;
        break;
      case "b":
        this.every = 2;
        break;
    }
  }
}

class Ends {
  early: number;
  thrown: number;
  gone: number;
  constructor() {
    if (list.length === 0) {
      throw new Error("empty");
    } else if (list.length === 1) {
      fails();
    } else {
      this.thrown = 1;
    }
    this.gone = 1;
    if (some) {
      return;
    }
    this.early = 1;
  }
}

class Fails {
  value: number;
  constructor() {
    throw new Error("always");
  }
}

class Inside {
  arrow: number;
  other: number;
  constructor() {
    list.forEach((one) => {
      this.arrow = one;
    });
    some && (this.other = 1);
  }
}

export { Clauses, Ends, Expressions, Fails, Inside, Labels, Loops, Tries };
