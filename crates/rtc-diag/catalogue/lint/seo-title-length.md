+++
severity = "warning"
summary = "The title of a page has more than 60 characters."
help = "Write a title of 60 characters or fewer, with the words that tell this page from the others first."
+++

A search engine cuts a longer title. The rest of what the page has to say goes in the description.

```ts wrong
export const metadata = {
  title: "Hand-made wooden tables, chairs and shelves for every room of your house",
};
```

```ts right
export const metadata = {
  title: "Hand-made wooden furniture",
  description: "Tables, chairs and shelves for every room of your house.",
};
```
