// A field that a class declares again keeps the place that its base gave it, also in the copy of an object of the class.
class Base {
  first: string | number = "base";
  second = 2;
}

class Changed extends Base {
  third = 3;
  override first = "changed";
}

export function run(): string {
  const whole = new Changed();
  const { second, ...others } = whole;
  return [Object.keys(whole).join(), JSON.stringify({ ...whole }), JSON.stringify({ ...whole, third: 4 }), JSON.stringify(others), second].join("\n");
}
