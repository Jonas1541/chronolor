mod domain;
mod repo;

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;

use crate::db::Database;
use crate::error::AppError;
use crate::shared::Category;

pub use domain::{DayScore, MonthGrid, TileRect};

pub fn get_day(db: &Database, date: Date) -> Result<DayScore, AppError> {
    repo::get_day(db.conn(), date)
}

pub fn save_day(db: &Database, date: Date, score: DayScore) -> Result<(), AppError> {
    repo::save_day(db.conn(), date, score)
}

pub fn get_month(
    db: &Database,
    year: i16,
    month: i8,
) -> Result<BTreeMap<Date, DayScore>, AppError> {
    repo::get_month(db.conn(), year, month)
}

pub fn get_year(db: &Database, year: i16) -> Result<BTreeMap<Date, DayScore>, AppError> {
    repo::get_year(db.conn(), year)
}

pub(crate) fn increment_in_tx(
    conn: &Connection,
    date: Date,
    category: Category,
) -> Result<DayScore, AppError> {
    let mut score = repo::get_day(conn, date)?;
    score.increment(category);
    repo::save_day(conn, date, score)?;
    Ok(score)
}

pub(crate) fn decrement_in_tx(
    conn: &Connection,
    date: Date,
    category: Category,
) -> Result<DayScore, AppError> {
    let mut score = repo::get_day(conn, date)?;
    score.decrement(category);
    repo::save_day(conn, date, score)?;
    Ok(score)
}
