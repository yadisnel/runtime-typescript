import { cookies } from "next/headers";
import { NextResponse } from "next/server";
export function GET(): Response {
  return NextResponse.json({ theme: cookies().get("theme")?.value });
}
