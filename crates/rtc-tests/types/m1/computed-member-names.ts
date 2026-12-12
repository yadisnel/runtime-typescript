class Base {
  name(): string {
    return "base";
  }
}

class Uses extends Base {
  label(): string {
    return "uses";
  }
  [this.label()](): void {}
  [super.name()](): void {}
}

class Calls extends Base {
  [(super(), "prop")](): void {}
}

class Typed {
  [{ a: 1 }.a](): void {}
  [true ? "a" : "b"]: number = 1;
  [[1]](): void {}
}

class Outer extends Base {
  make(): number {
    class Inner {
      [super.name()](): number {
        return 1;
      }
    }
    return new Inner().base();
  }
}

export { Uses, Calls, Typed, Outer };
