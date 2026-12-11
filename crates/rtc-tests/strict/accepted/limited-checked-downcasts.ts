// milestone: M1
class Animal {
  constructor(readonly name: string) {}
}

class Dog extends Animal {
  bark(): string {
    return `${this.name}: woof`;
  }
}

function loudest(animals: Animal[]): string {
  const first = animals[0] as Dog;
  return first.bark();
}

function lengthOf(value: string | number): number {
  return typeof value === "string" ? (value as string).length : String(value).length;
}

function main(): void {
  console.log(loudest([new Dog("rex"), new Animal("cat")]));
  console.log(lengthOf("four"), lengthOf(12345));
}

main();
