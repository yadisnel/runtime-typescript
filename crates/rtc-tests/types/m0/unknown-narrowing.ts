function total(text: string): number {
  const data: unknown = JSON.parse(text);
  if (typeof data !== "object" || data === null || !("items" in data)) {
    return -1;
  }
  const items = data.items;
  if (!Array.isArray(items)) {
    return -2;
  }
  const count: string = items.length;
  return count.length;
}
interface Cat {
  meow: number;
}
interface Dog {
  bark: string;
}
function sound(pet: Cat | Dog): number {
  if ("meow" in pet) {
    return pet.meow;
  }
  return pet.bark;
}
function kind(value: unknown): string {
  if (typeof value === "string") {
    return value;
  }
  if (value instanceof Error) {
    return value.message;
  }
  return "other";
}
export { total, sound, kind };
