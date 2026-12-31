use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use super::domain::DayScore;
use crate::error::AppError;
use crate::shared::{Category, DomainError, ScoreCount};

struct ScoreRow {
    date: String,
    physical: i64,
    intellectual: i64,
    mild_bad: i64,
    severe_bad: i64,
}

impl ScoreRow {
    fn into_entry(self) -> Result<(Date, DayScore), AppError> {
        let date: Date = self
            .date
            .parse()
            .map_err(|_| AppError::InvalidStoredData(format!("invalid date: {}", self.date)))?;

        let score = DayScore::new(
            ScoreCount::try_from(self.physical)?,
            ScoreCount::try_from(self.intellectual)?,
            ScoreCount::try_from(self.mild_bad)?,
            ScoreCount::try_from(self.severe_bad)?,
        );

        Ok((date, score))
    }
}

pub(super) fn get_day(conn: &Connection, date: Date) -> Result<DayScore, AppError> {
    let key = date.to_string();
    let row = conn
        .query_row(
            "SELECT date, physical, intellectual, mild_bad, severe_bad
             FROM day_scores
             WHERE date = ?1",
            params![key],
            map_row,
        )
        .optional()?;

    match row {
        Some(row) => Ok(row.into_entry()?.1),
        None => Ok(DayScore::default()),
    }
}

pub(super) fn save_day(conn: &Connection, date: Date, score: DayScore) -> Result<(), AppError> {
    let key = date.to_string();

    if score.is_empty() {
        conn.execute("DELETE FROM day_scores WHERE date = ?1", params![key])?;
        return Ok(());
    }

    conn.execute(
        "INSERT INTO day_scores (date, physical, intellectual, mild_bad, severe_bad)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(date) DO UPDATE SET
             physical = excluded.physical,
             intellectual = excluded.intellectual,
             mild_bad = excluded.mild_bad,
             severe_bad = excluded.severe_bad",
        params![
            key,
            score.get(Category::Physical).get(),
            score.get(Category::Intellectual).get(),
            score.get(Category::MildBad).get(),
            score.get(Category::SevereBad).get(),
        ],
    )?;

    Ok(())
}

pub(super) fn get_month(
    conn: &Connection,
    year: i16,
    month: i8,
) -> Result<BTreeMap<Date, DayScore>, AppError> {
    let start = Date::new(year, month, 1).map_err(DomainError::from)?;
    let end = Date::new(year, month, start.days_in_month()).map_err(DomainError::from)?;
    get_range(conn, start, end)
}

pub(super) fn get_year(conn: &Connection, year: i16) -> Result<BTreeMap<Date, DayScore>, AppError> {
    let start = Date::new(year, 1, 1).map_err(DomainError::from)?;
    let end = Date::new(year, 12, 31).map_err(DomainError::from)?;
    get_range(conn, start, end)
}

fn get_range(
    conn: &Connection,
    start: Date,
    end: Date,
) -> Result<BTreeMap<Date, DayScore>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT date, physical, intellectual, mild_bad, severe_bad
         FROM day_scores
         WHERE date BETWEEN ?1 AND ?2
         ORDER BY date ASC",
    )?;

    let rows = stmt.query_map(params![start.to_string(), end.to_string()], map_row)?;

    let mut scores = BTreeMap::new();
    for row in rows {
        let (date, score) = row?.into_entry()?;
        scores.insert(date, score);
    }

    Ok(scores)
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScoreRow> {
    Ok(ScoreRow {
        date: row.get(0)?,
        physical: row.get(1)?,
        intellectual: row.get(2)?,
        mild_bad: row.get(3)?,
        severe_bad: row.get(4)?,
    })
}
