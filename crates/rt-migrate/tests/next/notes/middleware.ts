import { type NextRequest, NextResponse } from "next/server";

export function middleware(request: NextRequest) {
  if (request.nextUrl.pathname.startsWith("/private") && !request.cookies.has("session")) {
    return NextResponse.redirect(new URL("/", request.url));
  }
  return NextResponse.next();
}
