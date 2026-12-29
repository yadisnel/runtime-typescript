//! The native part of `rt:time` (028): the texts of durations, the time zones by their place in the database, and the
//! names that CLDR gives to the months and to the days of the week.

#![forbid(unsafe_code)]

pub mod duration;
pub mod names;
pub mod zones;
