create table people (
  id text primary key,
  email text not null unique,
  name text not null,
  password text not null
) strict;

create table tasks (
  id text primary key,
  owner text not null references people (id),
  title text not null,
  done integer not null default 0
) strict;

create index tasks_owner on tasks (owner);

create table messages (
  id integer primary key,
  author text not null,
  body text not null
) strict;
