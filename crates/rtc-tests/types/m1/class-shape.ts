class Holder {
  loose;
  #secret = 1;
  count = 0;
  count = 1;
  get value(): number {
    this.count++;
  }
  reveal(): number {
    return this.#secret;
  }
}
const holder = new Holder();
const peek = holder.#secret;
export { holder, peek };
