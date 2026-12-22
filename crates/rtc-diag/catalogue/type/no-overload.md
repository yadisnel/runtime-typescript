+++
severity = "error"
summary = "None of the forms of a function takes these arguments."
help = "Compare the arguments with each form the function declares."
+++

The function has several signatures and the call fits none. A union that needs two of the signatures does not fit either.

```ts wrong
function pad(value: string, width: number): string;
function pad(value: number, width: number): string;
function pad(value: string | number, width: number): string {
  return `${value}`.padStart(width);
}
export const text = pad(true, 3);
```

```ts right
function pad(value: string, width: number): string;
function pad(value: number, width: number): string;
function pad(value: string | number, width: number): string {
  return `${value}`.padStart(width);
}
export const text = pad(7, 3);
```
