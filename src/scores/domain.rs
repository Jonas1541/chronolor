use jiff::civil::Date;

use crate::shared::{Category, DomainError, ScoreCount};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DayScore {
    physical: ScoreCount,
    intellectual: ScoreCount,
    mild_bad: ScoreCount,
    severe_bad: ScoreCount,
}

impl DayScore {
    pub const fn new(
        physical: ScoreCount,
        intellectual: ScoreCount,
        mild_bad: ScoreCount,
        severe_bad: ScoreCount,
    ) -> Self {
        Self {
            physical,
            intellectual,
            mild_bad,
            severe_bad,
        }
    }

    pub const fn get(&self, category: Category) -> ScoreCount {
        match category {
            Category::Physical => self.physical,
            Category::Intellectual => self.intellectual,
            Category::MildBad => self.mild_bad,
            Category::SevereBad => self.severe_bad,
        }
    }

    pub fn increment(&mut self, category: Category) {
        let slot = self.slot_mut(category);
        *slot = slot.incremented();
    }

    pub fn decrement(&mut self, category: Category) {
        let slot = self.slot_mut(category);
        *slot = slot.decremented();
    }

    pub const fn is_empty(&self) -> bool {
        !self.physical.is_active()
            && !self.intellectual.is_active()
            && !self.mild_bad.is_active()
            && !self.severe_bad.is_active()
    }

    pub fn active_categories(&self) -> Vec<Category> {
        Category::ALL
            .into_iter()
            .filter(|&cat| self.get(cat).is_active())
            .collect()
    }

    /// Computes normalized rectangles (`0.0..=1.0`) for active categories:
    /// - 1 color: full tile
    /// - 2 colors: 2 vertical columns
    /// - 3 colors: 2 top quadrants + full bottom bar
    /// - 4 colors: 2x2 grid
    pub fn tile_rects(&self) -> Vec<TileRect> {
        let active = self.active_categories();
        match active.as_slice() {
            [] => Vec::new(),
            &[a] => vec![TileRect::new(a, 0.0, 0.0, 1.0, 1.0)],
            &[a, b] => vec![
                TileRect::new(a, 0.0, 0.0, 0.5, 1.0),
                TileRect::new(b, 0.5, 0.0, 0.5, 1.0),
            ],
            &[a, b, c] => vec![
                TileRect::new(a, 0.0, 0.0, 0.5, 0.5),
                TileRect::new(b, 0.5, 0.0, 0.5, 0.5),
                TileRect::new(c, 0.0, 0.5, 1.0, 0.5),
            ],
            &[a, b, c, d, ..] => vec![
                TileRect::new(a, 0.0, 0.0, 0.5, 0.5),
                TileRect::new(b, 0.5, 0.0, 0.5, 0.5),
                TileRect::new(c, 0.0, 0.5, 0.5, 0.5),
                TileRect::new(d, 0.5, 0.5, 0.5, 0.5),
            ],
        }
    }

    fn slot_mut(&mut self, category: Category) -> &mut ScoreCount {
        match category {
            Category::Physical => &mut self.physical,
            Category::Intellectual => &mut self.intellectual,
            Category::MildBad => &mut self.mild_bad,
            Category::SevereBad => &mut self.severe_bad,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileRect {
    pub category: Category,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl TileRect {
    pub const fn new(category: Category, x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            category,
            x,
            y,
            width,
            height,
        }
    }
}

/// Monthly calendar grid starting on Sunday (0 = Sun .. 6 = Sat).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthGrid {
    pub year: i16,
    pub month: i8,
    pub leading_empty_cells: u8,
    pub days: Vec<Date>,
}

impl MonthGrid {
    pub fn new(year: i16, month: i8) -> Result<Self, DomainError> {
        let first_day = Date::new(year, month, 1)?;
        let leading_empty_cells =
            u8::try_from(first_day.weekday().to_sunday_zero_offset()).unwrap_or(0);

        let days_count = first_day.days_in_month();
        let mut days = Vec::with_capacity(usize::try_from(days_count).unwrap_or(31));
        for day in 1..=days_count {
            days.push(Date::new(year, month, day)?);
        }

        Ok(Self {
            year,
            month,
            leading_empty_cells,
            days,
        })
    }
}
