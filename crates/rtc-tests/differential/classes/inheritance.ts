// The order of the constructors and of the fields, accessors, private names, static members and `super`.

const log: string[] = [];

function note<T>(name: string, value: T): T {
  log.push(name);
  return value;
}

abstract class Animal {
  static count = note("static count", 0);
  readonly legs = note("legs", 4);
  #name: string;

  constructor(name: string) {
    note("Animal", null);
    this.#name = name;
    Animal.count += 1;
  }

  static {
    note("static block", null);
  }

  get name(): string {
    return this.#name;
  }

  set name(to: string) {
    this.#name = to.trim();
  }

  abstract sound(): string;

  speak(): string {
    return `${this.#name} says ${this.sound()}`;
  }

  isSame(other: Animal): boolean {
    return this.#name === other.#name;
  }

  toString(): string {
    return `${this.constructor === Dog ? "Dog" : "Animal"}(${this.#name})`;
  }
}

class Dog extends Animal {
  readonly tricks: string[] = note("tricks", []);

  constructor(name: string, private readonly age = 3) {
    note("before super", null);
    super(name);
    note("Dog", null);
  }

  sound(): string {
    return "guau";
  }

  override speak(): string {
    return `${super.speak()} (${this.age})`;
  }

  learn(...tricks: string[]): this {
    this.tricks.push(...tricks);
    return this;
  }
}

class Puppy extends Dog {
  override sound(): string {
    return `${super.sound()}`.slice(0, 2);
  }

  override get name(): string {
    return `little ${super.name}`;
  }
}

interface Shape {
  area(): number;
}

class Square implements Shape {
  constructor(protected side: number) {}
  area(): number {
    return this.side ** 2;
  }
}

class Cube extends Square {
  override area(): number {
    return super.area() * 6;
  }
}

export function run(): string {
  const dog = new Dog("Rex").learn("sit", "roll");
  const puppy = new Puppy("Bit", 0);
  const lines = [log.join(), dog.speak(), puppy.speak(), `${dog.name} ${puppy.name} ${dog} ${Animal.count}`];
  dog.name = "  Bit ";
  lines.push(`${dog.name} ${dog.isSame(puppy)} ${dog.tricks.join("+")} ${dog.legs}`);
  const all: unknown[] = [dog, puppy, new Cube(2), {}];
  lines.push(all.map((x) => [x instanceof Animal, x instanceof Puppy, x instanceof Square].map(Number).join("")).join());
  const shapes: Shape[] = [new Square(3), new Cube(3), { area: () => 0.5 }];
  lines.push(shapes.map((shape) => shape.area()).join());
  const speak = puppy.speak.bind(puppy);
  lines.push(speak(), dog.sound.call(puppy));
  return lines.join("\n");
}

console.log(run());
