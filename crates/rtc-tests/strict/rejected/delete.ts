// milestone: M0
interface Session {
  user: string;
  token?: string;
}

const session: Session = { user: "ada", token: "t" };
delete session.token;
console.log(session.user);
