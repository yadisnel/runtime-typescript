// One loop over the first array, which makes the last one only.
interface Order {
  id: number;
  paid: boolean;
}

export function run(): string {
  const orders: Order[] = [{ id: 1, paid: true }, { id: 2, paid: false }, { id: 3, paid: true }];
  const texts = orders.filter((order) => order.paid).map((order, at) => order.id * 10 + at).filter((n) => n > 10);
  return texts.join();
}
