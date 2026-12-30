// The test of a `do` whose body always leaves the loop never runs, so it reads no variable.

let ready: boolean;
let open: boolean;

export function once(): number {
  let held: string | number = "";
  do {
    held = 42;
    break;
  } while (ready);
  return held;
}

export function again(): number {
  let held: string | number = "";
  do {
    held = 42;
  } while (open);
  return held;
}
