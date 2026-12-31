import type { Integer, MaxLength, Min, MinLength } from "rt:validate";

export interface NewAuthor {
name: string & MinLength<1> & MaxLength<80>;
}

export interface NewBook {
title: string & MinLength<1> & MaxLength<200>;
authorId: number & Integer & Min<1>;
pages: number & Integer & Min<1> | null;
}
