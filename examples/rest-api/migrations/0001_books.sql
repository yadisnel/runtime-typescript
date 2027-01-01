create table books (
  id integer primary key,
  title text not null,
  author text not null,
  year integer not null
);

insert into books (id, title, author, year) values
  (1, 'A Wizard of Earthsea', 'ursula-k-le-guin', 1968),
  (2, 'Kindred', 'octavia-e-butler', 1979),
  (3, 'The Dispossessed', 'ursula-k-le-guin', 1974);
