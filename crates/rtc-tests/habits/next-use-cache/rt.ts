import { cached } from "rt:cache";

export const rates = cached(async (): Promise<string> => {
  const response = await fetch("https://example.com/rates");
  return await response.text();
}, { life: "hours" });
