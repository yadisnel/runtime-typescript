// `value.constructor === C` (009 FR-009): the class of the object, and none that it extends.

class Animal {
  kind(): string {
    return this.constructor === Dog ? "dog" : this.constructor !== Animal ? "other" : "animal";
  }
}
class Dog extends Animal {}
class Puppy extends Dog {}

function told(value: Animal | string): string {
  return value.constructor === Animal ? "animal" : Dog === value.constructor ? "dog" : "none";
}

export function run(): string {
  const all = [new Animal(), new Dog(), new Puppy()];
  return `${all.map((one) => one.kind()).join()} ${all.map(told).join()} ${told("x")}`;
}
