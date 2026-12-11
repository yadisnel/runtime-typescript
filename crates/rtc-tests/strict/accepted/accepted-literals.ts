// milestone: M0
type Direction = "north" | "south" | "east" | "west";
type Digit = 0 | 1 | 2;

function turnRight(d: Direction): Direction {
  switch (d) {
    case "north":
      return "east";
    case "east":
      return "south";
    case "south":
      return "west";
    case "west":
      return "north";
  }
}

function main(): void {
  let d: Direction = "north";
  for (let i = 0; i < 5; i++) {
    d = turnRight(d);
    console.log(d);
  }
  const digits: Digit[] = [0, 1, 2];
  console.log(digits.reduce<number>((sum, x) => sum + x, 0));
  console.log(0x1f, 0o17, 0b101, 1_000_000, 1e3, "tab\tquote\"", 'single');
}

main();
