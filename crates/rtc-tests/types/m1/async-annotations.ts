// The return type of an async function is the library's Promise, or an alias of it.
type Later<T> = Promise<T>;
type Soon = Later<number>;

async function direct(): Promise<number> {
  return 1;
}
async function aliased(): Later<number> {
  return await direct();
}
async function twice(): Soon {
  return await aliased();
}
async function wrong(): Later<string> {
  return 1;
}
async function plain(): number {
  return 1;
}
async function open(): Promise<number> | undefined {
  return 1;
}
const arrow = async (): string => "a";
console.log(direct, twice, wrong, plain, open, arrow);
