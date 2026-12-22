// The accessors of an object literal: a property with only a getter is read-only, one with only a setter has the type
// of its parameter, and copies hold a plain writable value, `undefined` where nothing gives one.

const kept = 0;

const both = {
  get size() {
    return kept + 0;
  },
  set size(value) {
    void value;
  },
};
both.size = 1;
both.size = "a";

const given = {
  get size() {
    return "a";
  },
  set size(value: number) {
    void value;
  },
};
const read: string = given.size;

const only = {
  set size(value: number) {
    void value;
  },
  name: "a",
};
only.size = 2;
only.size = "b";
const back: number = only.size;
const copied = { ...only };
const none: undefined = copied.size;
const wrong: number = copied.size;
const { name, ...rest } = only;
const left: number = rest.size;

const fixed = {
  get size() {
    return 1;
  },
};
fixed.size = 2;
const free = { ...fixed };
free.size = 3;
const { ...loose } = fixed;
loose.size = 4;
free.size = "c";

interface Frozen {
  readonly size: number;
}
const frozen: Frozen = { size: 1 };
const thawed = { ...frozen };
thawed.size = 2;

const bare = {
  set size(value) {
    void value;
  },
};

export { read, back, none, wrong, name, left, bare };
