// The text of an object whose `toString` or `toLocaleString` gives another primitive, or nothing.
class Count {
  toString(): number {
    return 5;
  }
}

/** The text of an object whose `toString` returns another. */
function byValue(): string {
  const one = { toString: function (): object { return {}; }, valueOf: function (): number { return 1; } };
  const none = { toString: (): object => ({}), valueOf: (): object => ({}) };
  const maybe = { toString: (): unknown => "text", valueOf: (): number => 2 };
  try {
    return `${String(one)} ${String(maybe)} ${String(none)}`;
  } catch (error) {
    return `${String(one)} ${String(maybe)} ${error instanceof TypeError}`;
  }
}

export function run(): string {
  let calls = 0;
  const nothing = { toString: function () {} };
  const either = { toString: (): string | undefined => undefined };
  const local = {
    toLocaleString: () => {
      calls += 1;
    },
  };
  return [
    String(nothing).slice(-4),
    `${String(either)} ${[either].join()}`,
    [undefined, local, null, local].toLocaleString(),
    String(calls),
    String(new Count()),
    byValue(),
  ].join("\n");
}
