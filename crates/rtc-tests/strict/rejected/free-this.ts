// milestone: M0
function describe(this: { name: string }): string {
  return this.name;
}

console.log(describe.call({ name: "ada" }));
