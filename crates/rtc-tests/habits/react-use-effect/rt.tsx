import { effect, island, onMount } from "rt:ui";

export const Clock = island(() => {
  onMount(() => {
    console.log("mounted");
  });
  effect(() => {});
  return "now";
});
