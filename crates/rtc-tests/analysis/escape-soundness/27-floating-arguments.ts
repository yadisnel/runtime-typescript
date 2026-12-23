// The state of a task that nothing waits for holds its arguments, so those of the calls that are waited for are in the
// heap too.
async function log(lines: string[], line: string): Promise<void> {
  await undefined;
  lines.push(line);
}

async function waited(lines: string[]): Promise<void> {
  await undefined;
  lines.push("waited");
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  const lines: string[] = [];
  const task = log(lines, "floating");
  const others: string[] = [];
  await log(others, "awaited");
  const own: string[] = [];
  await waited(own);
  await task;
  return lines.length + others.length + own.length;
}
