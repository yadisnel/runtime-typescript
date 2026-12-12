class Conflicts {
  value(): number {
    return 1;
  }
  get value(): number {
    return 2;
  }
  get twice(): number {
    return 1;
  }
  get twice(): number {
    return 2;
  }
  get pair(): number {
    return 1;
  }
  set pair(next: number) {}
}

class Keys {
  static readonly first = "a";
  static readonly [Keys.first] = 0;
  [Keys.first]() {}
}

const one = 1;
class Exported {}
export { one, Exported, Exported, Conflicts, Keys };
