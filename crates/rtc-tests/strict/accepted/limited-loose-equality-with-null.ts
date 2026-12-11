// milestone: M0
function isMissing(value: string | null | undefined): boolean {
  return value == null;
}

function isPresent(value: number | null | undefined): boolean {
  return value != undefined;
}

function main(): void {
  console.log(isMissing(null), isMissing(undefined), isMissing(""), isMissing("x"));
  console.log(isPresent(0), isPresent(null), isPresent(undefined));
}

main();
