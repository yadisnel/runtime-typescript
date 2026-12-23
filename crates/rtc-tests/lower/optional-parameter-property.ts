// A parameter property that may be left out keeps `undefined` when the call gives no argument.
class Counter {
  constructor(readonly name: string, readonly parent?: Counter) {}
}

export function run(): string {
  const alone = new Counter("a");
  const child = new Counter("b", alone);
  return `${alone.parent === undefined} ${child.parent?.name}`;
}
