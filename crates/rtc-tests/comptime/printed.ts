// What a function prints is not part of its result.
const count = comptime(() => {
  console.log("a line");
  console.error("another one");
  return 3;
});

export function run(): string {
  return `${count}`;
}
