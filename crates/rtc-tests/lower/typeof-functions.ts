// `typeof` of a function that nothing calls (007 FR-003): a generic one has no type arguments there.

function same<T>(value: T): T {
  return value;
}

function plain(): number {
  return 1;
}

export function run(): string {
  const local = <T>(value: T): T => value;
  return [typeof same, typeof plain, typeof same === "function", typeof (plain) !== "function", local(2)].join(" ");
}
