// milestone: M1
const lists = {
  first<T>(items: T[]): T | undefined {
    return items[0];
  },
};

console.log(lists.first(["a", "b"]), lists.first([1, 2]));
