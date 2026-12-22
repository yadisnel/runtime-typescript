// The methods whose predicate narrows the elements, and the rest of the members of an array.
class Dog { name = "Rex"; bark(): string { return this.name; } }
class Cat { name = "Tom"; purr(): string { return this.name; } }
const isDog = (pet: Dog | Cat): pet is Dog => pet instanceof Dog;
const pets: (Dog | Cat)[] = [new Dog(), new Cat()];

const dogs: string = pets.filter(isDog);
const all: string = pets.filter((pet) => pet.name !== "");
const first: string = pets.find(isDog);
const any: string = pets.find((pet) => pet.name === "Tom");
const last: string = pets.findLast(isDog);
const inferred: string = pets.filter((pet) => pet instanceof Cat);
if (pets.every(isDog)) {
  const narrowed: string = pets;
  narrowed.trim();
}

const at: string = pets.at(0);
const index: string = pets.findIndex(isDog);
const some: string = pets.some(isDog, undefined);
const joined: number = pets.concat(new Dog(), [new Cat()]).slice(1);
const sorted: string = pets.toSorted((a, b) => a.name.localeCompare(b.name));
const spliced: string = pets.toSpliced(0, 1, new Dog());
const replaced: string = pets.with(0, new Cat());
const entries: string = pets.entries();
const keys: string = pets.keys();
const values: string = pets.values();
const pushed: string = pets.push(new Dog());
const sizes: string = pets.length;
export {
  all, any, at, dogs, entries, first, index, inferred, joined, keys, last, pushed, replaced, sizes, some, sorted, spliced,
  values,
};
