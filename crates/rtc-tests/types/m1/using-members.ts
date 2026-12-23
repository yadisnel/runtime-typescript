// What a using holds has a method of the type of Disposable, or of AsyncDisposable when it waits.
class Counted {
  [Symbol.dispose](): number {
    return 1;
  }
}
class Asking {
  [Symbol.dispose](name: string): void {}
}
class Settled {
  [Symbol.asyncDispose](): Promise<number> {
    return Promise.resolve(1);
  }
}
class Text {
  [Symbol.dispose] = "text";
}
class Later {
  async [Symbol.asyncDispose](): Promise<void> {}
}
declare const maybe: Counted | Asking | null;
declare const any: unknown;

export async function run(): Promise<void> {
  using counted = new Counted();
  using asking = new Asking();
  using text = new Text();
  using either = maybe;
  using unknown = any;
  using later = new Later();
  await using settled = new Settled();
  await using waited = new Asking();
  await using both: Later | Counted | undefined = undefined;
  for (using item of [new Asking(), new Counted()]) {
    console.log(item);
  }
  for (await using item of [new Settled()]) {
    console.log(item);
  }
  for (using item of [1, 2]) {
    console.log(item);
  }
  console.log(counted, asking, text, either, unknown, later, settled, waited, both);
}
