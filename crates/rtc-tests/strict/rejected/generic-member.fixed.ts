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
