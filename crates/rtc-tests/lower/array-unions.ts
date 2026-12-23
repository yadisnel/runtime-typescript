function count(items: number[] | string[]): number {
  return items.length;
}

function first(items: number[] | string[]): string {
  const value = items[0];
  return `${typeof value} ${value}`;
}

function at(items: number[] | string[] | [boolean, string], index: number): string {
  return `${items[index]}`;
}

function clear(items: number[] | string[]): number {
  items.length = 0;
  return items.length;
}

function sum(items: readonly number[] | readonly (number | string)[]): string {
  let out = "";
  for (let i = 0; i < items.length; i++) out += items[i];
  return out;
}

function size(value: string | number[] | [string, string]): number {
  return value.length;
}

function maybe(items?: number[] | string[]): string {
  return `${items?.length} ${items?.[1]}`;
}

function empty(isEmpty: boolean): number[] | string[] {
  return isEmpty ? [] : ["x"];
}

function chosen(isEmpty: boolean): number {
  const list = isEmpty ? [] : [1.5, 2];
  list.push(4);
  return list.length;
}

function change(items: (number | string)[] | number[] | [number, string]): string {
  items[0] = 9;
  if (items.length > 1) items[0] += 1;
  return `${items[0]}`;
}

function held(value: { length: number } | string | number[]): number {
  return value.length;
}

function anywhere(pair: [number, string], index: number): string {
  return `${pair[index]}`;
}

let reads = 0;

function next(): number {
  return reads++;
}

function once(items: number[] | string[]): string {
  return `${items[next()]}${items[next()]}`;
}

export function run(): string {
  let out = `${count([1, 2])} ${count(["a"])} ${first([7])} ${first(["b"])} ${first([])}`;
  out += ` ${at([1, 2], 1)} ${at(["c", "d"], 1)} ${at([true, "e"], 0)} ${at([true, "e"], 1)} ${at(["c"], 4)}`;
  out += ` ${clear([1])} ${clear(["a", "b"])} ${sum([1, 2])} ${sum([1, "f"])}`;
  out += ` ${size("abc")} ${size([1])} ${size(["g", "h"])}`;
  out += ` ${maybe([1, 5])} ${maybe(["i", "j"])} ${maybe()} ${empty(true).length} ${empty(false)[0]}`;
  out += ` ${change(["k"])} ${change([1, 2])} ${change([3, "l"])} ${held({ length: 8 })} ${held("mn")} ${held([1])}`;
  out += ` ${anywhere([4, "o"], 0)} ${anywhere([4, "o"], 1)} ${anywhere([4, "o"], 2)} ${once([5, 6])} ${reads} ${chosen(true)} ${chosen(false)}`;
  return out;
}
