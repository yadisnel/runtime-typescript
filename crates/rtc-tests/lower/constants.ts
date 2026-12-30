// The literals of the top level that nothing changes are constants; one whose property is written is an object.
const TABLE = [1, 2] as const;
const NAMES = { first: "a", deep: { size: 2, note: null } } as const;
const START = { x: 1 } as const;

function moved(point: { x: number }): number {
  point.x = 7;
  return point.x;
}

export function run(): string {
  return `${TABLE[1]} ${NAMES.first} ${NAMES.deep.size} ${NAMES.deep.note === null} ${moved(START)}`;
}
