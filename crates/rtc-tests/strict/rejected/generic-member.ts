// milestone: M1
const lists = {
  first<T>(items: T[]): T | undefined {
    return items[0];
  },
};

console.log(lists.first(["a", "b"]), lists.first([1, 2]));

function same<T>(value: T): T {
  return value;
}
const held = same;
console.log(held(1));

const { from } = Array;
console.log(from([1]));
const answer = Response.json;
console.log(answer(1).status);
class Box<T> {
  constructor(readonly value: T) {}
  map<U>(change: (value: T) => U): U {
    return change(this.value);
  }
}
const { map } = new Box(1);
console.log(typeof map);
