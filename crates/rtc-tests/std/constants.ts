// Values of the top level that nothing changes are constants of the executable, and the others are objects of each core.
interface Point {
  x: number;
}

const TABLE = [1, 2, 3] as const;
const NAMES = {
  first: "a",
  deep: { size: 2, list: ["b", "c"] },
  none: null,
  isOn: true,
  less: -4,
} as const;
export const LIMITS = Object.freeze({ least: 1, most: 9 });
const CHOICES = [{ kind: "text" }, { kind: "number", digits: 3 }] as const;
const NOTHING = [] as const;
// A property `x` is written below, so this one is an object.
const START = { x: 1 } as const;
const total = TABLE[0] + 1;
const MIXED = { total, own: 5 } as const;

function moved(point: Point): number {
  point.x += 4;
  return point.x;
}

function sum(values: readonly number[]): number {
  return values.reduce((all, value) => all + value, 0);
}

function same(): boolean {
  const each = [1, 2].map((value) => ({ value, list: [value] }) as const);
  return each[0]?.list === each[1]?.list;
}

export function run(): string {
  const { first, deep: { size, list } } = NAMES;
  const kinds = CHOICES.map((choice) => "digits" in choice ? choice.digits : choice.kind);
  return [
    `${TABLE.length} ${TABLE[2]} ${sum(TABLE)} ${TABLE.includes(2)}`,
    `${first} ${size} ${list.join("+")} ${NAMES.none} ${NAMES.isOn} ${NAMES.less}`,
    `${LIMITS.least} ${LIMITS.most} ${Object.isFrozen(LIMITS)}`,
    `${kinds.join(" ")} ${NOTHING.length}`,
    `${moved(START)} ${START.x}`,
    `${MIXED.total} ${MIXED.own} ${same()}`,
    JSON.stringify({ NAMES, TABLE, CHOICES }),
    `${Object.keys(NAMES).join(" ")} ${structuredClone(NAMES).deep.list[1]}`,
  ].join("\n");
}
