// milestone: M0
const visits = { home: 0, about: 0 };

function visit(page: string): void {
  visits[page] += 1;
}

visit("home");
console.log(visits.home);
