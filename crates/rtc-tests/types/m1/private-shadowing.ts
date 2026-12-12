class Outer {
  #value = 1;
  static #shared = 2;
  make(): number {
    class Inner {
      #value = 3;
      readOuter(other: Outer): number {
        return other.#value;
      }
      readInner(other: Inner): number {
        return other.#value + Outer.#shared;
      }
    }
    return new Inner().readInner(new Inner()) + this.#value;
  }
}

export { Outer };
