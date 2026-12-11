// milestone: M0
function classify(n: number): string {
  if (n < 0) {
    return "negative";
  } else if (n === 0) {
    return "zero";
  }
  return n % 2 === 0 ? "even" : "odd";
}

function main(): void {
  for (const n of [-1, 0, 1, 2]) {
    console.log(n, classify(n));
  }
  let i = 0;
  while (i < 3) {
    i++;
  }
  do {
    i--;
  } while (i > 1);
  console.log(i);
  let found = -1;
  for (let k = 0; k < 10; k++) {
    if (k % 2 === 0) {
      continue;
    }
    if (k > 5) {
      found = k;
      break;
    }
  }
  console.log(found);
  switch (found) {
    case 7:
      console.log("seven");
      break;
    default:
      console.log("other");
  }
}

main();
