// `Object.prototype.hasOwnProperty.call(value, name)` and the same call of `propertyIsEnumerable`.
class Point {
  x = 1;

  shown(): string {
    return "point";
  }
}

interface Tested {
  size: number;
  hasOwnProperty(name: string): boolean;
}

const plain = { a: 1, b: undefined };
const parsed: unknown = JSON.parse('{"a":1}');
const tested: Tested = { size: 1, hasOwnProperty: (name) => name === "other" };

function owns(value: unknown, name: string | number): string {
  const has = Object.prototype.hasOwnProperty.call(value, name);
  return `${has} ${Object.prototype.propertyIsEnumerable.call(value, name)}`;
}

export function run(): string {
  return [
    Object.prototype.hasOwnProperty.call(plain, "a"),
    Object.prototype.hasOwnProperty.call(plain, "b"),
    Object.prototype.hasOwnProperty.call(plain, "c"),
    {}.hasOwnProperty.call(plain, "a"),
    Object.prototype.hasOwnProperty.call(parsed, "a"),
    Object.prototype.hasOwnProperty.call(new Point(), "x"),
    Object.prototype.hasOwnProperty.call(new Point(), "shown"),
    tested.hasOwnProperty("other"),
    tested.hasOwnProperty("size"),
    owns([1, 2], 1),
    owns([1, 2], 2),
    owns([1, 2], "length"),
    owns("ab", 0),
    owns(3, "a"),
    typeof plain.hasOwnProperty,
  ].join("\n");
}
