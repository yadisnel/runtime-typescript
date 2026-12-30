// divergence: JD-029
// A method runs with an object of its class.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Cat {
  constructor(readonly name: string) {}
  hello(): string {
    return `cat ${this.name}`;
  }
}

class Dog {
  constructor(readonly name: string) {}
  hello(): string {
    return `dog ${this.name}`;
  }
}

export function run(): string {
  const cat = new Cat("a");
  return told(() => cat.hello.call(new Dog("b")));
}

console.log(run());
