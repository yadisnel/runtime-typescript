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
