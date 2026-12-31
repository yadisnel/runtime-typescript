// `JSON.stringify` of a graph of typed objects whose text has about 1 MB. The same program runs on Node. It
// prints the milliseconds of each round.

const ORDERS = 5_000;
const TIMES = 40;
const ROUNDS = 7;

interface Line {
  sku: string;
  count: number;
  price: number;
}

interface Order {
  id: number;
  customer: string;
  isPaid: boolean;
  note: string | null;
  lines: Line[];
}

function order(id: number): Order {
  const lines = Array.from(
    { length: 3 },
    (_, place) => ({
      sku: `SKU-${id}-${place}`,
      count: place + 1,
      price: (id % 97) + 0.25 * place,
    }),
  );
  return {
    id,
    customer: `Customer "${id}" ñ`,
    isPaid: id % 3 === 0,
    note: id % 5 === 0 ? null : "Leave it\nat the door",
    lines,
  };
}

const orders = Array.from({ length: ORDERS }, (_, id) => order(id));
const length = JSON.stringify(orders).length;
const times: { stringify: number[]; length: number } = { stringify: [], length };
for (let round = 0; round < ROUNDS; round += 1) {
  const begin = Date.now();
  let sum = 0;
  for (let time = 0; time < TIMES; time += 1) {
    sum += JSON.stringify(orders).length;
  }
  if (sum !== length * TIMES) {
    throw new Error("A round gave another value");
  }
  times.stringify.push(Date.now() - begin);
}
console.log(JSON.stringify(times));
