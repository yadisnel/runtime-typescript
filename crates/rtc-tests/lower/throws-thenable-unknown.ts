// @throws: rt_cast_fail: a function of a known type
// A `then` in a property of type `unknown`: nothing says how it is called.
interface Maybe {
  readonly then: unknown;
}

function made(): Maybe {
  return { then: (ok: (value: string) => void) => ok("never") };
}

export async function run(): Promise<string> {
  await made();
  return "nothing thrown";
}
