// A task that nothing waits for at once and one that is waited for, both with an array of their own.
async function log(lines: string[], line: string): Promise<void> {
  await undefined;
  lines.push(line);
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const task = log(lines, "floating");
  const others: string[] = [];
  await log(others, "awaited");
  await task;
  return `${lines.join()} ${others.join()}`;
}
