// Interfaces that name themselves in a constraint or in what they extend.
interface Named<T extends Named<T>> { self: T }
interface Person extends Named<Person> { age: number }
interface Employee<T extends Employee<T>> extends Named<T> { boss: T }
interface Wrong extends Named<Other> { a: number }
interface Other { b: number }
export interface Holder { a: Named<Person>; b: Named<Other>; c: Employee<Person> }
export function f(p: Person, e: Holder, w: Wrong): number { return p.self.self.age + e.a.self.age + w.a; }
