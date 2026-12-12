class Shapes {
  #name = "a";
  #name(): void {}
  #twice(): void {}
  #twice(): void {}
  #shared = 1;
  static #shared = 2;
  get #pair(): number {
    return 1;
  }
  set #pair(value: number) {}

  set size(value = 0) {}
  get loop() {
    return this.loop;
  }
  get fine() {
    return this.other();
  }
  other(): number {
    return 1;
  }
}

export { Shapes };
