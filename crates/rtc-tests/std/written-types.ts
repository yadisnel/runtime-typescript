// Generic functions given where their types are told, and the calls of `String` with `new`.
function same<T>(value: T): T {
  return value;
}

const pair = <A, B = A>(first: A, second: B): [A, B] => [first, second];

const whole: (value: number) => number = same;
const texts: (first: string, second: string) => [string, string] = pair;

export function run(): string {
  const local: (value: string) => string = same;
  const show: (value: number) => string = String;
  return [
    whole(2) + 1,
    texts("a", "b").join(),
    local("c").length,
    [1, 2].map(same).join(),
    show(3),
    typeof same,
    new String().length,
    new String("ab").length,
    `${new Number()} ${new Number("4")}`,
    `${new Boolean()} ${new Boolean(1)}`,
  ].join("\n");
}
