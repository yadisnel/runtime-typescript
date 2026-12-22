"use cache";

export async function rates(): Promise<string> {
  const response = await fetch("https://example.com/rates");
  return await response.text();
}

export async function totals(): Promise<number> {
  "use cache";
  return 1;
}
