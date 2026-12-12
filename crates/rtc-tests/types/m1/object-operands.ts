class Record {
  constructor(
    public visible: string,
    private hidden: string,
    protected guarded: string,
  ) {}
  get size(): number {
    return 1;
  }
  method(): string {
    const { visible: _, ...rest } = this;
    const { ...all } = this;
    const copy = { ...this };
    return rest.visible + all.hidden + all.guarded + all.size + copy.hidden + this.hidden + this.guarded;
  }
}

function inObject<T extends object>(thing: T, key: string): boolean {
  return key in thing;
}
function inAnything<T>(thing: T, key: string): boolean {
  return key in thing;
}
function inPrimitive<T extends string | number>(thing: T, key: string): boolean {
  return key in thing;
}
function narrowed<T extends object, U extends string>(thing: T | U): boolean {
  if (typeof thing === "object") {
    return "key" in thing;
  }
  return false;
}

class Returns {
  size = 1;
  constructor(empty: boolean) {
    if (empty) {
      return { size: 2 };
    }
    return null;
  }
}

export { Record, inObject, inAnything, inPrimitive, narrowed, Returns };
