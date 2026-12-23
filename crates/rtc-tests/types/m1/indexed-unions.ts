// `items[0]` of a union of lists reads the element of any of them, and a write must fit all of them.
function read(items: number[] | string[], pair: [number, string] | boolean[], at: number): void {
  const first: number | string | undefined = items[0];
  const any: number = items[at];
  const one: string = items?.[1];
  const left: number | boolean | undefined = pair[0];
  const right: number = pair[1];
  const dynamic: boolean = pair[at];
  console.log(first, any, one, left, right, dynamic);
}

function write(items: number[] | string[], wide: (number | string)[] | number[], fixed: readonly number[] | string[]): void {
  items[0] = 1;
  wide[0] = 1;
  wide[1] = "a";
  fixed[0] = "b";
}

// What a write leaves in an element is what the next read of the same index gives.
function narrowed(list: (number | string)[], numbers: number[], pair: [number | string, number], at: number): void {
  list[0] = 9;
  list[0] += 1;
  const nine: number = list[0];
  const other: number = list[1];
  numbers[2] = 4;
  const four: number = numbers[2];
  numbers[at] = 5;
  const five: number = numbers[at];
  pair[0] = "x";
  const text: string = pair[0];
  list[0] = "z";
  const wrong: number = list[0];
  console.log(nine, other, four, five, text, wrong);
}

function lost(list: (number | string)[]): number {
  let at = 0;
  list[at] = 9;
  at++;
  return list[at];
}

// What a condition tells of an element or a property holds for a pattern too.
function parts(pair: [number, string] | null[], object: { a?: number; b?: { c: string | number } }): void {
  if (pair[0] && pair[1] && object.a && object.b && typeof object.b.c === "string") {
    let first = pair[0];
    let second = pair[1];
    [first, second] = pair;
    const { a } = object;
    const { c } = object.b;
    const { c: d, ...rest } = object.b;
    const sum: number = a + first;
    const joined: string = c + d.length + second.length;
    const wrong: null = rest;
    console.log(sum, joined, wrong);
  }
  const [zero] = pair;
  const number: number = zero;
}

function short(list: [string, number] | [boolean]): void {
  list[1] = 4;
  const [, one] = list;
}
