// @absent: main.ts#look
const LIMIT = 3;

function look(size: number): void {
  if (size > LIMIT) throw new Error(`${size} is too large`);
}

export function run(): string {
  comptime(() => { look(LIMIT); });
  const given = comptime(() => { look(2); });
  return `${given === undefined}\n`;
}
