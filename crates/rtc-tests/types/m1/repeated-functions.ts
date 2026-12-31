// A function has one body in each scope.
function a(b: string): void;
function a(b: number): void;
function a(b: unknown): void {}
function a(c: unknown): void {}
function d(): void {
  function e(): void {}
  {
    function e(): void {}
  }
  function e(): void {}
}
export function f(): void {}
export function f(): void {}
export function g(b: string): void;
export function g(b: unknown): void {}
export {};
