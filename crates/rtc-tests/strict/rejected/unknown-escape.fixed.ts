// milestone: M1
class Cell<T> {
  constructor(readonly value: T) {}
}

const raw: unknown = JSON.parse("1");
const cell = new Cell<number>(typeof raw === "number" ? raw : 0);
console.log(cell.value);
