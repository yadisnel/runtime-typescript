// divergence: JD-138
// `new String`, `new Number`, `new Boolean` and `Object` of a primitive give the value itself.

export function run(): string {
  const text = new String("a");
  const same = Object.is(Object(1), Object(1));
  return `${typeof text} ${typeof new Number(1)} ${typeof new Boolean(true)} ${same} ${text.length}`;
}

console.log(run());
