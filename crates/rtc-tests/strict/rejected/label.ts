// milestone: M0
for (const n of [1, 2, 3]) {
  check: {
    if (n === 2) {
      continue check;
    }
    console.log(n);
  }
}
