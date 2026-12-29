// A method of an object literal takes the type of its `this` from the function type expected there, and the type
// parameters of a function are found in the `this` of the ones it is given.
class Box {
  held = 1;
  name = "box";
}
interface Access<T> {
  read?(this: T): number;
  write?(this: T, value: number): void;
}
const boxed: Access<Box> = {
  read() {
    return this.held;
  },
  write(value) {
    this.held = value;
    this.closed = value;
  },
};
function access<T>(): Access<T> {
  return {
    write(value) {
      const text: string = this;
      return text.length > value ? undefined : undefined;
    },
  };
}
const generic: Access<Box> = {
  read<U>() {
    return this.held;
  },
};
const own: Access<Box> = {
  read(this: { held: number }) {
    return this.held;
  },
};
function run<T>(self: T, all: ((this: T) => void)[]): void {
  for (const one of all) one.call(self);
}
function first<T>(one: (this: T, value: number) => void): T | undefined {
  return undefined;
}
const starts: ((this: Box) => void)[] = [];
run(new Box(), starts);
const found: string = first(function (this: Box, value) {
  this.held = value;
});
run("text", starts);
const kept = {
  size: 1,
  grow() {
    this.size += 1;
    this.missing = 1;
  },
};
export const all = [boxed, access, generic, own, found, kept];
