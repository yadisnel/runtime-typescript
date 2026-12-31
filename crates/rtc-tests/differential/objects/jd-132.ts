// divergence: JD-132
// A generic method is compiled for each type, and a field of an object holds one function.

export function run(): string {
  const lists = {
    first<T>(items: T[]): T | undefined {
      return items[0];
    },
  };
  return `${lists.first([1, 2])} ${lists.first(["a"])}`;
}

console.log(run());
