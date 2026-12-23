import { BinaryHeap, BTreeMap, type Comparable, Vec } from "rt:collections";

type Version = [major: number, minor: number, tag: string];

interface Day {
  month: number;
  day: number;
}

/** An amount that compares by its cents. */
class Money implements Comparable {
  constructor(
    readonly cents: number,
    readonly note: string,
  ) {}

  compareTo(other: Money): i32 {
    return this.cents < other.cents ? -1 : this.cents > other.cents ? 1 : 0;
  }
}

/** A node that may contain itself, without an order. */
class Link {
  next: Link | null = null;
}

function sorted<T>(values: T[]): T[] {
  const list = Vec.from(values);
  list.sort();
  return list.toArray();
}

/** What a sort without a function throws. */
function refused<T>(values: T[]): string {
  try {
    sorted(values);
    return "sorted";
  } catch (error) {
    return error instanceof TypeError ? error.message : "another error";
  }
}

function primitives(): string {
  const long: i64 = 9007199254740993;
  const near: i64 = 9007199254740992;
  return [
    sorted([3, Number.NaN, -0, Number.POSITIVE_INFINITY, -2]).join(),
    sorted(["b", "", "ab", "é", "a"]).join(),
    sorted([true, false, true]).join(),
    sorted([3n, -12345678901234567890n, 0n]).join(),
    sorted<i64>([long, near])[0] === near,
    sorted<number | undefined>([2, 1]).join(),
    sorted([null, null]).length,
  ].join(" ");
}

function parts(): string {
  const versions: Version[] = [
    [1, 10, "b"],
    [1, 9, "z"],
    [0, 99, "a"],
    [1, 10, "a"],
  ];
  const days: Day[] = [
    { month: 1, day: 31 },
    { month: 2, day: 1 },
    { month: 1, day: 1 },
  ];
  const listed = sorted(versions).map(([major, minor, tag]) => `${major}.${minor}${tag}`);
  return `${listed.join()} ${sorted(days)
    .map(({ month, day }) => `${day}/${month}`)
    .join()}`;
}

function own(): string {
  const heap = new BinaryHeap<Money>();
  const map = new BTreeMap<Money, string>();
  for (const cents of [250, 100, 300]) {
    heap.push(new Money(cents, "heap"));
    map.set(new Money(cents, "map"), `${cents}`);
  }
  const found = map.get(new Money(100, "other note"));
  const pairs = sorted<[Money, number]>([
    [new Money(2, ""), 1],
    [new Money(1, ""), 7],
    [new Money(2, ""), 0],
  ]);
  return `${heap.peek()?.cents} ${found} ${pairs.map(([money, place]) => `${money.cents}:${place}`).join()}`;
}

function none(): string {
  const messages = [
    refused([new Link(), new Link()]),
    refused([[1], [2]]),
    refused<number | string>([1, "a"]),
  ];
  const [first] = messages;
  return `${messages.every((message) => message === first)} ${first}`;
}

export function run(): string {
  return `${primitives()}\n${parts()}\n${own()}\n${none()}`;
}
