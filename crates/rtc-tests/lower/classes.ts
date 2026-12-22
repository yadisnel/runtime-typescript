// Classes: fields in order, constructors that run the superclass first, direct and virtual calls, accessors, statics.
interface Named {
  name: string;
  describe(): string;
}

abstract class Animal implements Named {
  static count = 0;
  readonly legs: number = 4;
  protected log = "";
  #secret = 1;

  constructor(public name: string) {
    Animal.count++;
    this.note("made");
  }

  abstract sound(): string;

  note(text: string): void {
    this.log += `${text};`;
  }

  describe(): string {
    return `${this.name} ${this.sound()} ${this.legs} ${this.#secret}`;
  }

  get history(): string {
    return this.log;
  }

  set secret(value: number) {
    this.#secret = value;
  }
}

class Dog extends Animal {
  tricks: string[] = ["sit"];
  owner?: string;

  constructor(name: string, owner?: string) {
    super(name);
    if (owner !== undefined) {
      this.owner = owner;
    }
  }

  sound(): string {
    return "woof";
  }

  learn(trick: string = "roll"): Dog {
    this.tricks.push(trick);
    return this;
  }
}

class Puppy extends Dog {
  override sound(): string {
    return `small ${super.sound()}`;
  }

  override note(text: string): void {
    super.note(`puppy ${text}`);
  }

  override describe(): string {
    return `${super.describe()}!`;
  }
}

class Counter {
  static #made = 0;
  static readonly limit: number = Counter.scale(2);
  value = 0;

  static scale(n: number): number {
    return n * 10;
  }

  static make(): Counter {
    Counter.#made++;
    return new Counter();
  }

  static made(): number {
    return Counter.#made;
  }

  up = (): number => {
    this.value += 1;
    return this.value;
  };

  adder(by: number): () => number {
    const add = (): number => {
      const inner = (): number => (this.value += by);
      return inner();
    };
    return add;
  }
}

function show(thing: Named): string {
  return `<${thing.name}: ${thing.describe()}>`;
}

function kind(value: Animal | Counter | string): string {
  if (value instanceof Puppy) {
    return "puppy";
  }
  if (value instanceof Animal) {
    return `animal ${value.name}`;
  }
  return value instanceof Counter ? "counter" : value;
}

export function run(): string {
  const dog = new Dog("Rex", "Ada");
  const puppy = new Puppy("Bit");
  let out = `${dog.describe()} ${puppy.describe()} ${Animal.count}`;
  out += `;${dog.history} ${puppy.history} ${dog.owner} ${puppy.owner}`;
  dog.secret = 5;
  out += `;${dog.learn().learn("beg").tricks.length} ${dog.describe()}`;
  out += `;${show(dog)} ${show(puppy)} ${show({ name: "it", describe: () => "literal" })}`;
  out += `;${kind(dog)} ${kind(puppy)} ${kind(new Counter())} ${kind("text")}`;
  const counter = Counter.make();
  const up = counter.up;
  up();
  out += `;${up()} ${counter.adder(5)()} ${counter.value} ${Counter.made()} ${Counter.limit}`;
  return out;
}
