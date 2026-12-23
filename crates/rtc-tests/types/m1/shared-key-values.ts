// Members of two enums with one value name one property of a mapped type, whose template reads both (007 T006).

enum Land {
  Cat = "cat",
  Dog = "dog",
}
enum Space {
  Cat = "cat",
}
type ByKind = { [Kind in Land | Space]: Kind[] };
const both: ByKind = { cat: [Land.Cat, Space.Cat], dog: [Land.Dog] };
const wrong: ByKind = { cat: [Land.Dog], dog: [] };

class Hidden {
  static #count = 0;
  static read(): number {
    return Hidden.#count;
  }
}
const alike: typeof Hidden = class {
  static read(): number {
    return 1;
  }
};
const unlike: typeof Hidden = class {};

void [both, wrong, alike, unlike];
