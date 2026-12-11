// milestone: M1
class Cell<T> {
  constructor(readonly value: T) {}
}

const cell = new Cell<unknown>(JSON.parse("1"));
console.log(cell.value);
