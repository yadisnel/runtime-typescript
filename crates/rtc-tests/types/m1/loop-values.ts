// What a loop assigns to a variable says what it holds at each turn.
declare let more: boolean;
declare function next(value: number): number;
declare function find(value: number): number | undefined;

export function steady() {
  let value: number | undefined;
  value = 1;
  while (more) {
    while (more) {
      value = next(value);
    }
  }
  return value.toFixed();
}
export function lost() {
  let value: number | undefined;
  value = 1;
  while (more) {
    value = find(value); // It may be missing from the second turn on.
  }
}
export function cleared() {
  let value: number | undefined;
  value = 1;
  for (;;) {
    next(value); // It is cleared below.
    value = undefined;
  }
}
export function written() {
  let value: number | string = 1;
  for (const item of [1, 2]) {
    next(value); // Its last value was a string.
    [value] = ["a"];
    next(item);
  }
  for (value of ["a"]) {
    value;
  }
}
export function shadowed() {
  let value: number | string = 1;
  while (more) {
    const other = "a";
    next(value); // `other` is a string.
    value = other;
  }
}
