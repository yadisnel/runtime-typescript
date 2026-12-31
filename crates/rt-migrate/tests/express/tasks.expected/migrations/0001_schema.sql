create table "Project" (
  "id" integer primary key autoincrement,
  "name" text not null
);
create unique index "Project_name_key" on "Project" ("name");

create table "tasks" (
  "id" text not null,
  "title" text not null,
  "points" integer not null default 1,
  "is_done" integer not null default 0,
  "note" text,
  "project_id" integer not null,
  constraint "tasks_pkey" primary key ("id"),
  constraint "tasks_project_id_fkey" foreign key ("project_id") references "Project" ("id") on delete cascade on update cascade
);
create unique index "tasks_project_id_title_key" on "tasks" ("project_id", "title");
create index "tasks_is_done_idx" on "tasks" ("is_done");
