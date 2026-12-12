class Empty extends null {
  static make(): void {
    super.missing;
  }
  read(): void {
    super.missing;
  }
}

function plain(): void {
  let width: typeof this.width = 1;
  console.log(width);
}

export { Empty, plain };
