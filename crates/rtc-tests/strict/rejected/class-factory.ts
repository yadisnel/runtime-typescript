// milestone: M1
function makeCounter() {
  return class {
    count = 0;
  };
}

const Counter = makeCounter();
console.log(new Counter().count);
