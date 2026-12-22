// @aborts: rt: arena pointer stored in heap: an object of type
// The test gives the arena to every object literal: this one belongs in the heap, since a module binding holds it.
const kept: { n: number }[] = [];

export function run(): string {
  kept.push({ n: 1 });
  return "the store went through";
}
