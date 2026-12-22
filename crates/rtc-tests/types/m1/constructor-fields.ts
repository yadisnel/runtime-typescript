// Fields without a type or a value take what the constructor, or a static block, leaves in them.
class Assigned {
  text;
  #count;
  either;
  sometimes;
  last;
  accessor kept;

  constructor(flag: boolean, count: number) {
    this["text"] = "a";
    this.#count = count;
    if (flag) {
      this.either = 1;
      this.sometimes = count;
    } else {
      this.either = "b";
    }
    this.last = 1;
    this.last = "c";
    this.kept = count;
  }

  read(): number {
    const text: number = this.text;
    const last: number = this.last;
    const sometimes: number = this.sometimes;
    const either: string | number = this.either;
    const kept: string = this.kept;
    return this.#count + text + last + sometimes + String(either).length + kept.length;
  }
}
console.log(new Assigned(true, 1).read());

class Unassigned {
  never;
  empty;
  later;
  accessor missing;
  constructor() {
    this.empty = null;
    const set = (): void => {
      this.later = 1;
    };
    set();
  }
}
console.log(new Unassigned());

class Statics {
  static {
    this.early = 1;
    this.#hidden = 2;
    this.turned = 3;
  }
  static early;
  static #hidden;
  static accessor turned;
  static after;
  static {
    this.after = "d";
  }
  static read(): number {
    const after: number = this.after;
    return after + this.#hidden;
  }
}
console.log(Statics.read());

class Checked {
  value: number;
  other: number;
  third: number;
  constructor(flag: boolean) {
    if (flag) {
      this.value = 1;
      this.other = 1;
    } else {
      this.value = 2;
    }
    if (flag) {
      this.third = 1;
    } else {
      throw new Error("no");
    }
  }
}
console.log(new Checked(true).value);
