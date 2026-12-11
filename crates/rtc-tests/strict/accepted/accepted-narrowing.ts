// milestone: M1
class Cat {
  meow(): string {
    return "meow";
  }
}

class Dog {
  bark(): string {
    return "woof";
  }
}

interface Fish {
  swim: () => string;
}

function isFish(pet: Cat | Dog | Fish): pet is Fish {
  return "swim" in pet;
}

function assertPositive(n: number): asserts n {
  if (n <= 0) {
    throw new Error("not positive");
  }
}

function speak(pet: Cat | Dog | Fish): string {
  if (isFish(pet)) {
    return pet.swim();
  }
  return pet instanceof Cat ? pet.meow() : pet.bark();
}

function size(value: string | number | null): number {
  if (value === null) {
    return -1;
  }
  if (typeof value === "string") {
    return value.length;
  }
  return value;
}

function main(): void {
  console.log(speak(new Cat()), speak(new Dog()), speak({ swim: () => "splash" }));
  console.log(size("four"), size(9), size(null));
  assertPositive(3);
  try {
    assertPositive(0);
  } catch (e) {
    console.log(e instanceof Error ? e.message : "other");
  }
}

main();
