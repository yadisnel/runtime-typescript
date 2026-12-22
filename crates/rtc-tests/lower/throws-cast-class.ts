// @throws: rt_cast_fail: Puppy
class Dog {
  name = "Rex";
}

class Puppy extends Dog {
  bark(): string {
    return "yip";
  }
}

function bark(dog: Dog): string {
  return (dog as Puppy).bark();
}

export function run(): string {
  return bark(new Puppy()) + bark(new Dog());
}
