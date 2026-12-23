// A loop whose test is `false` runs nothing, and a `let` of a `switch` is its own.
export function idle() {
  for (let count; false; ) {
    count = count + 1;
  }
  while (false) {
    let limit: number | undefined = undefined;
    limit + 1; // Its own type still counts.
  }
}

export function clauses(kind: number) {
  let total;
  total = 1;
  switch (kind) {
    case 1:
      let total;
      return () => total;
  }
  return total;
}
