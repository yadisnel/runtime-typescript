class Counter {
  #count: number = "one";
  static #made: string = 1;
  #label = "a";
  #late: string = later;
  read(): string {
    return this.#count + this.#label + Counter.#made + this.#late;
  }
}
const later = 1;
const total: string = new Counter().read();
export { total };
