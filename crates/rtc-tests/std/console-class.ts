// An object of a class in the console has no name of its class (JD-062).

class Point {
  x = 1;
  y = "a";
}

export function run(): string {
  console.log(new Point());
  console.log([new Point()]);
  return "";
}
