"use server";

export async function rename(name: string): Promise<string> {
  return name.trim();
}

export async function remove(id: string): Promise<string> {
  "use server";
  return id;
}
