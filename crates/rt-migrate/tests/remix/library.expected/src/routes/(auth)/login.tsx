import type { Metadata } from "rt:http";
import { useActionData } from "@remix-run/react";

export const metadata: Metadata = {
  title: "Sign in",
};

export default function Login() {
  const errors = useActionData<{ email: string }>();
  return <p>{errors?.email}</p>;
}
