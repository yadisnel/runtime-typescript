// A type argument that breaks its constraint, by a property it lacks or by another reason.
interface User { id: number }
declare function a<T extends { name: string }>(): T;
declare function b<T extends { name: string; age: number }>(): T;
declare function c<T extends { id: string }>(): T;
declare function d<T extends { a: 1; b: 1; c: 1; d: 1; e: 1; f: 1 }>(): T;
export const r = [a<User>(), b<User>(), c<User>(), d<User>(), a<string>(), a<User | { name: string }>()];
