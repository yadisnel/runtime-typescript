// The value of a variable without a type that an inner function assigned, given to places of each kind.
type Held = { name: string };

function outcome(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "other";
  }
}

function toUntyped(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  let other;
  other = kept;
  return other.name;
}

function toInferred(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const other = kept;
  return other.name;
}

function toProperty(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const box: { item: Held | undefined } = { item: kept };
  return box.item === undefined ? "nothing" : box.item.name;
}

function toPattern(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const { item }: { item: Held | undefined } = { item: kept };
  return item === undefined ? "nothing" : item.name;
}

function toParameter(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const read = (item: Held | undefined): string => (item === undefined ? "nothing" : item.name);
  return read(kept);
}

function toChain(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  let first: Held | undefined;
  first = kept;
  const second: Held | undefined = first;
  let third: Held | undefined = undefined;
  third = second;
  return third.name;
}

function unchanged(): string {
  let kept;
  kept = { name: "kept" };
  const found: Held | undefined = kept;
  return found.name;
}

export function run(): string {
  const bodies = [toUntyped, toInferred, toProperty, toPattern, toParameter, toChain, unchanged];
  return bodies.map(outcome).join(" ");
}
