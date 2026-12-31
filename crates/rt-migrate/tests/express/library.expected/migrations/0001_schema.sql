create table "authors" (
  "id" integer primary key autoincrement,
  "name" text not null
);
create unique index "authors_name_unique" on "authors" ("name");

create table "books" (
  "id" integer primary key autoincrement,
  "title" text not null,
  "author_id" integer not null,
  "pages" integer,
  "is_lent" integer not null default 0,
  constraint "books_author_id_authors_id_fk" foreign key ("author_id") references "authors" ("id") on delete cascade
);
create index "books_title" on "books" ("title");
