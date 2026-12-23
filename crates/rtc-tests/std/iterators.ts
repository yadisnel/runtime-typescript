// `Iterator` and its helpers over the iterators of the library (019 FR-012).
const lines: string[] = [];

function note(...values: (string | number | boolean | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function attempt(action: () => void): void {
  try {
    action();
    note("no error");
  } catch (error) {
    note(error instanceof Error ? `${error.name}: ${error.message}` : "not an error");
  }
}

const numbers = [1, 2, 3, 4, 5, 6];
note(numbers.values().toArray().join());
note(numbers.values().map((value, index) => value * 10 + index).toArray().join());
note(numbers.values().filter((value) => value % 2 === 0).toArray().join());
note(numbers.values().take(2).toArray().join());
note(numbers.values().drop(4).toArray().join());
note(numbers.values().drop(9).toArray().join(), "none");
note(numbers.values().reduce((total, value) => total + value));
note(numbers.values().reduce((text, value) => text + value, "-"));
numbers.values().take(2).forEach((value, index) => note(value, index));
note(numbers.values().some((value) => value > 3), numbers.values().some((value) => value > 9));
note(numbers.values().every((value) => value < 3), numbers.values().every((value) => value < 9));
note(numbers.values().find((value) => value > 3), numbers.values().find((value) => value > 9));

const chain = [5, 6, 7, 8].values().filter((value) => value !== 6).map((value) => `<${value}>`).take(2);
for (const value of chain) {
  note(value);
}
note(chain.next().done, chain.next().value);
const doubled = numbers.values().map((value) => value * 2);
for (const value of doubled) {
  note(value);
  break;
}
note(doubled.next().value);
const fresh = numbers.values().map((value) => value);
fresh.return?.();
note(fresh.next().done);

attempt(() => numbers.values().take(-1));
attempt(() => numbers.values().drop(NaN));
attempt(() => [0].values().drop(1).reduce((total, value) => total + value));
attempt(() => {
  numbers
    .values()
    .map((value) => {
      if (value === 2) {
        throw new Error("two");
      }
      return value;
    })
    .toArray();
});
attempt(() => {
  numbers.values().forEach(() => {
    throw new Error("each");
  });
});

const list = ["a", "b"];
for (const [place, value] of list.entries()) {
  note(place, value);
  if (place === 0) {
    list.push("c");
  }
}
note(Array.from(list.keys()).join(), Array.from(list.values(), (value) => value + value).join());
note(Array.from({ length: 3 }, (_, index) => index * index).join(), Array.from("añ𝄞").length);
note(list.values()[Symbol.toStringTag], chain[Symbol.toStringTag]);
note(chain instanceof Iterator, list.keys() instanceof Iterator);

export function run(): string {
  return lines.join("\n");
}
