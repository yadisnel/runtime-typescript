class Counter {
  #count: number;
  #label: string;
  #ready = true;
  readonly #fixed = 1;
  get #view(): string {
    return "";
  }
  static get #shared(): number {
    return 1;
  }
  constructor() {
    this.#label = "a";
    this.#view = "b";
    this.#fixed = 2;
  }
  change(): void {
    this.#fixed = 3;
    Counter.#shared = 2;
    this.#ready = false;
  }
}

export { Counter };
