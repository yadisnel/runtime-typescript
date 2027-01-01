export interface Line {
  unitPrice: number; // finds lint::money-float
  readonly importe?: number; // finds lint::money-float
}
export class Invoice {
  total: number = 0; // finds lint::money-float
}
export function pay(amount: number): number { // finds lint::money-float
  const price = 19.99; // finds lint::money-float
  let precio: number = 1; // finds lint::money-float
  precio += price;
  return amount + precio;
}
export function tip(amount: number = 1): number { // finds lint::money-float
  return amount;
}
export class Ticket {
  constructor(readonly price: number, readonly total = 1.5) {} // finds lint::money-float // finds lint::money-float
}
export function both(): number {
  let total: number = 1, price: number = 2; // finds lint::money-float // finds lint::money-float
  total += price;
  price += total;
  return price;
}
