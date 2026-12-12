interface Named {
  name: string;
}
interface Aged extends Named {
  age: number;
}
interface Broken extends Named {
  name: number;
}
const person: Aged = { name: "ada", age: 36 };
const nameless: Aged = { age: 1 };
class Person implements Aged {
  name = "ada";
  age = 36;
}
class Ghost implements Named {
  id = 1;
}
class Animal {
  legs = 4;
  speak(): string {
    return "...";
  }
}
class Fish extends Animal {
  legs = "none";
  override speak(): string {
    return "blub";
  }
}
export { person, nameless, Person, Ghost, Fish };
export type { Broken };
