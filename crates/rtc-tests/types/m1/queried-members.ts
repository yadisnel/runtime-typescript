// `typeof` of a member that is not there, and an index that names no member of a primitive or a list (007 T005).

class Meter {
  known = 1;
  read: typeof this.known = 2;
  lost: typeof this.gone;
  deep: typeof this.known.nothing;
  take(value: typeof this.absent): void {
    void value;
  }
}

const place = { row: 1 };
let row: typeof place.row = 2;
let column: typeof place.column;
let inside: typeof place.row.inside;

class Scale {
  static unit = "kg";
}
let unit: typeof Scale.unit = "g";
let factor: typeof Scale.factor;

declare const text: string;
const fixed = (12)["toFixed"](1);
const byText = 12[text];
const ofTruth = true[text];
const letter = "abc"[0];
const letterByText = "abc"[text];
const itemByText = [1, 2][text];

class Late {
  static nested = class {
    [Late.name2](): void {}
    static copy = Late.name2;
    later(): string {
      return Late.name2;
    }
  };
  static listed = { [Late.name2]: 1, read: (): string => Late.name2 };
  static name2 = "late";
}

void [row, column, inside, unit, factor, fixed, byText, ofTruth, letter, letterByText, itemByText, Meter, Late];

// A private getter gives the function that `new` cannot call, and the key of an accessor is read with its literal.
class Maker {
  static get #make() {
    return function (): void {};
  }
  static build(): void {
    new this.#make();
    new Maker.#make();
  }
}
class Early {
  static listed = {
    ...{
      get [Early.name3](): number {
        return 0;
      },
    },
  };
  static name3 = "early";
}
void [Maker, Early];
