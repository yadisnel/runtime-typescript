// milestone: M1
class Lists {
  first<T>(items: T[]): T | undefined {
    return items[0];
  }
}
const lists = new Lists();

console.log(lists.first(["a", "b"]), lists.first([1, 2]));

function same<T>(value: T): T {
  return value;
}
const held: (value: number) => number = same;
console.log(held(1));

const from = (items: number[]): number[] => Array.from(items);
console.log(from([1]));
const answer = (value: number): Response => Response.json(value);
console.log(answer(1).status);
class Box<T> {
  constructor(readonly value: T) {}
  map<U>(change: (value: T) => U): U {
    return change(this.value);
  }
}
const box = new Box(1);
console.log(box.map((value) => value + 1));
