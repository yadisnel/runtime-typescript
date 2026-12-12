class Link {
  #value = 1;
  next?: Link;

  read(): number {
    return this?.#value ?? this.next?.#value ?? 0;
  }
}

export { Link };
