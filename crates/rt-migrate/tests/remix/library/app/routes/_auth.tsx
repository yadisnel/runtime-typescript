import { Outlet } from "@remix-run/react";

export default function Auth() {
  return (
    <div className="narrow">
      <Outlet />
    </div>
  );
}
