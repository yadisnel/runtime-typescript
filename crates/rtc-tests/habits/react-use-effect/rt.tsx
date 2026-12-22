import { effect, onMount } from "rt:ui";

export function Clock(): string {
  onMount(() => {
    console.log("mounted");
  });
  effect(() => {});
  return "now";
}
