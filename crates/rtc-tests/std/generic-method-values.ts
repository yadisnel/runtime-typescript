// A generic method read as a value: the place that takes it, or its written type arguments, say what they are.

class Picker {
  constructor(private readonly at: number) {}

  echo<T>(value: T): T[] {
    return [value];
  }

  pick<T>(values: T[]): T | undefined {
    return values[this.at];
  }

  each<T>(values: T[]): T[] {
    const own = this.echo<T>;
    return values.flatMap((value) => own(value));
  }

  static twice<T>(value: T): T[] {
    return [value, value];
  }
}

class Louder extends Picker {
  override echo<T>(value: T): T[] {
    return [value, value, value];
  }
}

function shown(picker: Picker): string {
  const texts: (value: string) => string[] = picker.echo;
  const numbers = picker.echo<number>;
  return `${texts("a").join()} ${numbers(1).join()} ${picker.each([true, false]).join()}`;
}

export function run(): string {
  const twice = Picker.twice<number>;
  const texts: (value: string) => string[] = Picker.twice;
  const picker = new Picker(1);
  const pick = picker.pick<string>;
  return [
    shown(picker),
    shown(new Louder(0)),
    `${twice(2).join()} ${texts("b").join()}`,
    `${pick.call(picker, ["c", "d"])}`,
    `${[3, 4].flatMap(picker.echo<number>).join()}`,
  ].join("\n");
}
