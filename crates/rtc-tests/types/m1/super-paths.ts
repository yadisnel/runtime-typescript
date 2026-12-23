// A derived constructor reads `this` only where every path before has called `super()` (TS17009, TS17011, 007 T006).

class Base {
  size = 1;
}

class OneBranch extends Base {
  constructor(large: boolean) {
    if (large) {
      super();
      this.size = 2;
    } else {
      this.size = 3;
    }
    this.size = 4;
  }
}

class EachBranch extends Base {
  constructor(large: boolean) {
    if (large) {
      super();
    } else {
      super();
    }
    this.size = 5;
  }
}

class Leaves extends Base {
  constructor(kind: number) {
    if (kind === 0) {
      throw new Error("none");
    } else if (kind === 1) {
      super();
    } else {
      const made = kind === 2 ? super() : super();
      void made;
    }
    this.size = 6;
  }
}

class Clauses extends Base {
  constructor(kind: number) {
    switch (kind) {
      case 0:
        super();
        break;
      case 1:
        this.size = 7;
        super();
        break;
      default:
        super();
    }
    this.size = 8;
  }
}

class Operands extends Base {
  constructor(large: boolean) {
    const made = large && super();
    void made;
    super.toString();
  }
}

class Turns extends Base {
  constructor(times: number) {
    for (let turn = 0; turn < times; turn += 1) {
      super();
    }
    this.size = 9;
  }
}

class Tries extends Base {
  constructor() {
    try {
      super();
    } catch {
      this.size = 10;
    } finally {
      this.size = 11;
    }
    const later = (): number => this.size;
    void later;
  }
}

void [OneBranch, EachBranch, Leaves, Clauses, Operands, Turns, Tries];
