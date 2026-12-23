// A static method with a type parameter that no argument tells has its code, and calls the ones it needs.
class Sizes {
  static of<T>(from: readonly T[] | number, map?: (value: T, index: number) => number): number {
    return Sizes.counted<T>(from, map);
  }
  static counted<T>(from: readonly T[] | number, map?: (value: T, index: number) => number): number {
    if (typeof from === "number") {
      return map === undefined ? from : 0;
    }
    return map === undefined ? from.length : from.map(map).length;
  }
}
export function run(): string {
  return `${Sizes.of(3)} ${Sizes.of(["a", "b"])} ${Sizes.of(["a"], (_, index) => index)}`;
}
