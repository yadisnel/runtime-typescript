// Methods read as values: functions without an object.

class Greeter {
  constructor(readonly name: string) {}
  hello(to: string): string {
    return `hello ${to}`;
  }
  static twice(n: number): number {
    return n * 2;
  }
}

class Loud extends Greeter {
  override hello(to: string): string {
    return `HELLO ${to}`;
  }
  usual(): string {
    const plain = super.hello;
    return plain("usual");
  }
}

function apply(call: (to: string) => string, to: string): string {
  return call(to);
}

function local(prefix: string): string {
  class Prefixed {
    say(text: string): string {
      return prefix + text;
    }
    static also(text: string): string {
      return text + prefix;
    }
  }
  const { say } = new Prefixed();
  const also = Prefixed.also;
  return say("x") + also("y");
}

export function run(): string {
  const greeters: Greeter[] = [new Greeter("a"), new Loud("b")];
  let out = "";
  for (const greeter of greeters) {
    out += `${apply(greeter.hello, greeter.name)}\n`;
  }
  const twice = Greeter.twice;
  return `${out}${twice(4)} ${new Loud("c").usual()} ${local("<")}${local(">")}`;
}
