class Early {
  #first = this.#second;
  #second = 2;
  third = this.#fourth;
  #fourth = 4;
  ready = this.#second;
}

class Loop {
  #left = this.#right;
  #right = this.#left;
  open = this.shut;
  shut = this.open;
  later = (): number => this.#count;
  #count = 1;
}

export { Early, Loop };
