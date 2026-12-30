// divergence: JD-031
// `as` with a subclass checks the value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Animal {}
class Dog extends Animal {
  readonly legs = 4;
}

export function run(): string {
  const animal: Animal = new Animal();
  return told(() => typeof (animal as Dog));
}

console.log(run());
