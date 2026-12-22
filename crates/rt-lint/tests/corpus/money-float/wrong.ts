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
