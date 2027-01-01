// divergence: JD-147
// A list that began empty is read as one of numbers, and then it gets a text.

export function run(): string {
  const list = [];
  list.push(1);
  const numbers: number[] = list;
  list.push("a");
  const first = numbers[0];
  try {
    return `${first} ${numbers.length} ${numbers[1]}`;
  } catch (error) {
    return error instanceof TypeError ? `${first} ${numbers.length} TypeError` : "another error";
  }
}

console.log(run());
