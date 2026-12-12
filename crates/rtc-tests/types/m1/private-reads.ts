class Vault {
  #code = 1;
  static #count = 0;
  next?: Vault;

  peek(other: Vault): number {
    const copy = { ...other };
    const { ...rest } = other;
    console.log(copy.#code, rest.#code);
    const { ...statics } = Vault;
    console.log(statics.#count, this.#count, Vault.#count);
    return 0;
  }
}

export { Vault };
