// milestone: M1
type Min<N extends number> = { readonly __min?: N };
type Integer = { readonly __integer?: true };
type MaxLength<N extends number> = { readonly __maxLength?: N };
type Email = string & { readonly __format?: "email" };

interface Account {
  email: Email;
  age: number & Integer & Min<18>;
  tags: string[] & MaxLength<5>;
}

function isAdult(age: number): age is number & Min<18> {
  return age >= 18;
}

function describe(account: Account): string {
  const { email, age, tags } = account;
  return `${email.toUpperCase()} ${age + 1} ${tags.length}`;
}

function main(): void {
  const account: Account = { email: "ana@example.com", age: 30, tags: ["a", "b"] };
  console.log(describe(account));
  const age: number = account.age;
  if (isAdult(age)) {
    const adult: number & Min<18> = age;
    console.log(adult - 18);
  }
  account.tags.push("c");
  console.log(account.tags.join("-"), typeof account.age);
}

main();
