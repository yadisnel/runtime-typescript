// An object with a `then` where a promise is asked for: awaited, returned and held as an `unknown`.
class Later {
  constructor(private readonly value: string) {}

  then(ok: (value: string) => void): void {
    ok(this.value);
  }
}

const literal = {
  then(ok: (value: string) => void): void {
    ok("literal");
  },
};

async function given(): Promise<string> {
  return new Later("given");
}

async function held(value: unknown): Promise<string> {
  const got = await value;
  return typeof got === "string" ? got : "other";
}

export async function run(): Promise<string> {
  const one = await new Later("one");
  return `${one} ${await given()} ${await literal} ${await held(new Later("held"))} ${await held("plain")}`;
}
