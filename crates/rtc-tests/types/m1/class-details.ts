class Secret {
  #count = 0;
  #bump(): number {
    return ++this.#count;
  }
  static #instances = 0;
  static #make(): Secret {
    Secret.#instances++;
    return new Secret();
  }
  run(): number {
    return this.#bump() + Secret.#instances;
  }
}
class Lonely {
  override run(): void {}
}
class Root {
  protected depth = 1;
  speak(): string {
    return "root";
  }
}
class Middle extends Root {
  override shout(): string {
    return "!";
  }
}
class Leaf extends Middle {
  constructor(public extra = 2) {
    {
      super();
    }
  }
  measure(other: Leaf): number {
    return other.depth + this.extra;
  }
  word(): string {
    return super["speak"]();
  }
}
class NoSuper extends Root {
  constructor() {
    console.log("no super");
  }
}
class Plain {
  read(): string {
    return super.toString();
  }
}
const key = "k";
class Computed {
  [key + "1"]: number;
}
class Getters {
  get a(): number {
    try {
      return 1;
    } catch {
      return 2;
    }
  }
  get b(): number {
    switch (1) {
      case 1:
        return 1;
    }
    return 0;
  }
  get c(): number {
    for (;;) {
      return 1;
    }
  }
  get d(): number {
    while (true) {
      throw new Error("never");
    }
  }
}
export { Secret, Lonely, Leaf, NoSuper, Plain, Computed, Getters };
