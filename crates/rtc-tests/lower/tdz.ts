// @throws: later
function early(): number {
  return later;
}

const first = early();
const later = 2;

export function run(): string {
  return `${first}${later}`;
}
