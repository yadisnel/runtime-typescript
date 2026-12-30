// 048 SC-002: `validate` of an object with 20 fields and no errors. It prints the milliseconds of each round.
import { type MaxLength, type Min, type MinLength, validate } from "rt:validate";

const TIMES = 1_000_000;
const ROUNDS = 7;

interface Customer {
  id: number;
  name: string & MinLength<1> & MaxLength<80>;
  surname: string;
  email: string;
  phone: string;
  street: string;
  city: string;
  region: string;
  postcode: string;
  country: string;
  language: string;
  currency: "EUR" | "USD";
  orders: number & Min<0>;
  spent: number;
  discount: number;
  createdAt: number;
  updatedAt: number;
  isActive: boolean;
  isBusiness: boolean;
  hasConsent: boolean;
}

const text = JSON.stringify({
  id: 7,
  name: "Ada",
  surname: "Byron",
  email: "ada@example.com",
  phone: "+34600000000",
  street: "Calle Mayor 1",
  city: "Madrid",
  region: "Madrid",
  postcode: "28001",
  country: "ES",
  language: "es",
  currency: "EUR",
  orders: 12,
  spent: 1250.75,
  discount: 0.05,
  createdAt: 1_797_961_506_123,
  updatedAt: 1_797_961_506_123,
  isActive: true,
  isBusiness: false,
  hasConsent: true,
});
const value: unknown = JSON.parse(text);
const times: { validate: number[] } = { validate: [] };
for (let round = 0; round < ROUNDS; round += 1) {
  const begin = Date.now();
  let sum = 0;
  for (let time = 0; time < TIMES; time += 1) {
    sum += validate<Customer>(value).orders;
  }
  if (sum !== 12 * TIMES) {
    throw new Error("A round gave another value");
  }
  times.validate.push(Date.now() - begin);
}
console.log(JSON.stringify(times));
