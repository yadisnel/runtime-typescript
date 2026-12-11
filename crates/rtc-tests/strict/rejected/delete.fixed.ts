// milestone: M0
interface Session {
  user: string;
  token?: string | undefined;
}

const session: Session = { user: "ada", token: "t" };
session.token = undefined;
console.log(session.user);
