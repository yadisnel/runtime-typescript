function name(n: number): string {
  let out = "";
  switch (n) {
    case 1:
    case 2: {
      out += "two";
      break;
    }
    default:
      out += "other";
      break;
    case 3:
      out += "three";
      break;
    case 4:
      return "four";
  }
  return out + ".";
}

function word(s: "a" | "b" | null): number {
  switch (s) {
    case "a":
      return 1;
    case "b":
      return 2;
    case null:
      return 3;
  }
}

export function run(): string {
  return name(1) + name(2) + name(3) + name(4) + name(5) + word("a") + word("b") + word(null);
}
