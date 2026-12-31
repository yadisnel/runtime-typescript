// divergence: JD-136
// A wider type lets an object into a place whose type does not admit it.

class Named {
  constructor(readonly name: string) {}
  told(): string {
    return `named ${this.name}`;
  }
}

class Sized {
  constructor(readonly size: number) {}
  told(): string {
    return `sized ${this.size}`;
  }
}

function outcome(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof TypeError ? error.name : "another error";
  }
}

export function run(): string {
  const narrow: { held: Named } = { held: new Named("a") };
  const before = narrow.held.told();
  const wide: { held: Named | Sized } = narrow;
  wide.held = new Sized(2);
  return [before, outcome(() => typeof narrow.held.name), outcome(() => narrow.held.told()), wide.held.told()].join();
}

console.log(run());
