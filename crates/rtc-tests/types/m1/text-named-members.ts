// A class with a member named by a property that holds some text has something under any name, or nothing (007 T006).

class Holder {
  readonly kind = "k".trim();
  #hidden = "h".trim();

  build(): string {
    const own = this;
    class Named {
      size = "s";
      [own.kind](): string {
        return "called";
      }
    }
    class Unnamed {
      size = "s";
      [own.#hidden](): string {
        return "called";
      }
    }
    const named = new Named();
    named.other;
    const kept: string = named["any"];
    new Unnamed()["any"];
    return named.size + kept;
  }
}

void new Holder().build();
