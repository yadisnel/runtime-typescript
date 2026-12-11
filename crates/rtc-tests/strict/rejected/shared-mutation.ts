// milestone: M0
let reads = 0;

const SETTINGS = Object.freeze({
  get theme(): string {
    reads++;
    return "dark";
  },
});

console.log(SETTINGS.theme, reads);
