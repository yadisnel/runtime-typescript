create table customers (id bigint primary key, email text not null, name text);
create table products (id bigint primary key, name text not null, price integer not null);
create table orders (id bigint primary key, customer bigint not null references customers, paid timestamptz);
create table lines (
  id bigint primary key,
  purchase bigint not null references orders,
  product bigint not null references products,
  units integer not null
);
