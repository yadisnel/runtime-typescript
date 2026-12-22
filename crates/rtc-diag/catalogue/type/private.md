+++
severity = "error"
summary = "A private or protected member is used from outside."
help = "Use a public member of the class, or add one."
+++

`private` members are for the class that declares them, `protected` ones also for its subclasses. A `#name` exists only inside the class.

```ts wrong
class Account {
  private balance = 0;
}
export const total = new Account().balance;
```

```ts right
class Account {
  private balance = 0;
  total(): number {
    return this.balance;
  }
}
export const total = new Account().total();
```
