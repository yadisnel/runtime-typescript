// A function whose only returned value narrows a parameter both ways has the predicate it does not write.
class Dog { name = "Rex"; bark(): string { return this.name; } }
class Cat { name = "Tom"; purr(): string { return this.name; } }
declare const pets: (Dog | Cat)[];
declare const texts: (string | undefined | null)[];
declare const mixed: (string | number | boolean)[];

const present: null = texts.filter((text) => text !== undefined);
const loose: null = texts.filter((text) => text != null);
const truthy: null = texts.filter((text) => !!text);
const objects: null = [new Dog(), undefined].filter((pet) => !!pet);
const cats: null = pets.filter((pet) => pet instanceof Cat);
const others: null = pets.filter((pet) => !(pet instanceof Cat));
const either: null = mixed.filter((value) => typeof value === "string" || typeof value === "number");
const one: null = mixed.filter((value) => typeof value === "string" && value.length > 1);
const block: null = mixed.filter((value) => {
  return (typeof value === "string");
});
const two: null = mixed.filter((value) => {
  if (value === "a") return true;
  return typeof value === "string";
});
const guarded: null = mixed.filter((value) => {
  if (typeof value === "boolean") throw new Error("no");
  return typeof value === "string";
});
const written: null = mixed.filter((value): boolean => typeof value === "string");
const found: null = texts.find((text) => text !== null);

function isText(value: string | number) { return typeof value === "string"; }
const isNumber = (first: string, value: string | number) => typeof value === "number";
const changes = (value: string | number) => { value = 1; return typeof value === "string"; };
const later = async (value: string | number) => typeof value === "string";
const flag = (value: boolean) => value;
const many = (...values: string[]) => values.length === 0;
const patterned = ({ value }: { value: string | null }) => value !== null;
const texts1: null = isText;
const texts2: null = isNumber;
const texts3: null = changes;
const texts4: null = later;
const texts5: null = flag;
const texts6: null = many;
const texts7: null = patterned;
class Guard { isText(value: string | number) { return typeof value === "string"; } }
const guard: null = new Guard().isText;
const literal = { isText(value: string | number) { return typeof value === "string"; } };
const own: null = literal.isText;
function use(value: string | number): string {
  if (isText(value)) return value;
  return value.toFixed();
}
declare function pick<T, S extends T>(values: T[], test: (value: T, index: number) => value is S): S[];
const picked: null = pick(pets, (pet) => pet instanceof Dog);
export {
  present, loose, truthy, objects, cats, others, either, one, block, two, guarded, written, found, texts1, texts2, texts3,
  texts4, texts5, texts6, texts7, guard, own, use, picked,
};
