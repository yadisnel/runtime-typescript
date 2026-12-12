class Plain {
  constructor() {
    super();
  }
}

class Nothing extends null {
  constructor() {
    super();
  }
}

class Pair<A, B> {
  constructor(readonly first: A, readonly second: B) {}
}
class Missing extends Pair {}
class Wrong extends Pair<number> {}
class Right extends Pair<number, string> {}
class NotGeneric extends Plain<number> {}

class Twice {
  run(): number {
    return 1;
  }
  run(): number {
    return 2;
  }
  static run(): number {
    return 3;
  }
}

export { Plain, Nothing, Missing, Wrong, Right, NotGeneric, Twice };
