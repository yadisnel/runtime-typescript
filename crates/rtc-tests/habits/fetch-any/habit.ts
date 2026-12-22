export async function user(id: string): Promise<string> {
  const response = await fetch(`https://example.com/users/${id}`);
  const data: any = await response.json();
  return data.name;
}

export async function names(): Promise<string> {
  const response = await fetch("https://example.com/users");
  return ((await response.json()) as any).names;
}
