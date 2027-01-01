use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;

use crate::shared::{DomainError, PositiveCategory};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(i64);

impl TaskId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompletionId(i64);

impl CompletionId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskTitle(String);

impl TaskTitle {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TaskTitle {
    type Error = DomainError;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::EmptyTaskTitle);
        }
        Ok(Self(trimmed.to_owned()))
    }
}

impl TryFrom<&str> for TaskTitle {
    type Error = DomainError;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        Self::try_from(raw.to_owned())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DayOfMonth(u8);

impl DayOfMonth {
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for DayOfMonth {
    type Error = DomainError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if (1..=31).contains(&value) {
            Ok(Self(value))
        } else {
            Err(DomainError::InvalidDayOfMonth(i64::from(value)))
        }
    }
}

impl TryFrom<i64> for DayOfMonth {
    type Error = DomainError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        u8::try_from(value)
            .map_err(|_| DomainError::InvalidDayOfMonth(value))
            .and_then(Self::try_from)
    }
}

/// Validated monthly cycle stored as the first day of the month for natural chronological ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct YearMonth {
    first_day: Date,
}

impl YearMonth {
    pub fn new(year: i16, month: i8) -> Result<Self, DomainError> {
        let first_day = Date::new(year, month, 1)?;
        Ok(Self { first_day })
    }

    pub fn from_date(date: Date) -> Self {
        let first_day = Date::new(date.year(), date.month(), 1).unwrap_or(date);
        Self { first_day }
    }

    pub fn year(self) -> i16 {
        self.first_day.year()
    }

    pub fn month(self) -> i8 {
        self.first_day.month()
    }

    pub fn next(self) -> Result<Self, DomainError> {
        let (year, month) = if self.month() == 12 {
            (
                self.year()
                    .checked_add(1)
                    .ok_or(DomainError::YearOverflow)?,
                1,
            )
        } else {
            (self.year(), self.month() + 1)
        };
        Self::new(year, month)
    }

    pub fn prev(self) -> Result<Self, DomainError> {
        let (year, month) = if self.month() == 1 {
            (
                self.year()
                    .checked_sub(1)
                    .ok_or(DomainError::YearOverflow)?,
                12,
            )
        } else {
            (self.year(), self.month() - 1)
        };
        Self::new(year, month)
    }

    /// Resolves a day of month (`1..=31`), clamping to the last valid day in shorter months
    /// (e.g., day 31 in Feb -> 28 or 29).
    pub fn resolve_day(self, day: DayOfMonth) -> Date {
        let max_day = self.first_day.days_in_month();
        let clamped = i8::try_from(day.get()).unwrap_or(max_day).min(max_day);
        Date::new(self.year(), self.month(), clamped).unwrap_or(self.first_day)
    }
}

impl fmt::Display for YearMonth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year(), self.month())
    }
}

impl FromStr for YearMonth {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((year_str, month_str)) = s.split_once('-') else {
            return Err(DomainError::InvalidYearMonth(s.to_owned()));
        };

        let year: i16 = year_str
            .parse()
            .map_err(|_| DomainError::InvalidYearMonth(s.to_owned()))?;
        let month: i8 = month_str
            .parse()
            .map_err(|_| DomainError::InvalidYearMonth(s.to_owned()))?;

        Self::new(year, month)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskSchedule {
    OneTime {
        deadline: Option<Date>,
        completed_on: Option<Date>,
    },
    Monthly {
        day_of_month: Option<DayOfMonth>,
        start_cycle: YearMonth,
        next_due_cycle: YearMonth,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewTask {
    OneTime {
        title: TaskTitle,
        reward: PositiveCategory,
        deadline: Option<Date>,
    },
    Monthly {
        title: TaskTitle,
        reward: PositiveCategory,
        day_of_month: Option<DayOfMonth>,
        start_cycle: YearMonth,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub title: TaskTitle,
    pub reward: PositiveCategory,
    pub schedule: TaskSchedule,
}

impl Task {
    pub fn is_completed(&self) -> bool {
        matches!(
            self.schedule,
            TaskSchedule::OneTime {
                completed_on: Some(_),
                ..
            }
        )
    }

    pub fn is_overdue(&self, today: Date) -> bool {
        match self.schedule {
            TaskSchedule::OneTime {
                deadline: Some(due),
                completed_on: None,
            } => today > due,
            TaskSchedule::OneTime { .. } => false,
            TaskSchedule::Monthly {
                day_of_month: Some(day),
                next_due_cycle,
                ..
            } => today > next_due_cycle.resolve_day(day),
            TaskSchedule::Monthly {
                day_of_month: None,
                next_due_cycle,
                ..
            } => YearMonth::from_date(today) > next_due_cycle,
        }
    }

    /// Returns the next pending due date for display in the task list.
    pub fn next_due_date(&self) -> Option<Date> {
        match self.schedule {
            TaskSchedule::OneTime {
                deadline,
                completed_on: None,
            } => deadline,
            TaskSchedule::OneTime {
                completed_on: Some(_),
                ..
            } => None,
            TaskSchedule::Monthly {
                day_of_month: Some(day),
                next_due_cycle,
                ..
            } => Some(next_due_cycle.resolve_day(day)),
            TaskSchedule::Monthly {
                day_of_month: None, ..
            } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarMarker {
    pub task_id: TaskId,
    pub title: TaskTitle,
    pub reward: PositiveCategory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionReceipt {
    pub completion_id: CompletionId,
    pub task_id: TaskId,
    pub completed_on: Date,
    pub completed_cycle: Option<YearMonth>,
    pub reward: PositiveCategory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedEntry {
    pub id: CompletionId,
    pub task_id: TaskId,
    pub task_title: TaskTitle,
    pub reward: PositiveCategory,
    pub completed_on: Date,
    /// `Some(cycle)` for monthly task completions; `None` for one-time tasks.
    pub cycle: Option<YearMonth>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCompletion {
    pub id: CompletionId,
    pub task_id: TaskId,
    pub completed_on: Date,
    pub cycle: Option<YearMonth>,
    pub reward: PositiveCategory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedTask {
    pub task: Task,
    pub completions: Vec<StoredCompletion>,
}

/// Snapshot of a deleted task or completion record so a temporary toast can restore it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletedItem {
    Task(DeletedTask),
    MonthlyCompletion(StoredCompletion),
}

/// Projects pending/upcoming task markers onto a specific month.
/// Completed tasks and settled monthly cycles emit no marker.
pub fn pending_markers_for_month(
    tasks: &[Task],
    year: i16,
    month: i8,
) -> Result<BTreeMap<Date, Vec<CalendarMarker>>, DomainError> {
    let target_ym = YearMonth::new(year, month)?;
    let mut markers: BTreeMap<Date, Vec<CalendarMarker>> = BTreeMap::new();

    for task in tasks {
        let maybe_date = match task.schedule {
            TaskSchedule::OneTime {
                deadline: Some(date),
                completed_on: None,
            } if date.year() == year && date.month() == month => Some(date),
            TaskSchedule::Monthly {
                day_of_month: Some(day),
                next_due_cycle,
                ..
            } if target_ym >= next_due_cycle => Some(target_ym.resolve_day(day)),
            _ => None,
        };

        if let Some(date) = maybe_date {
            markers.entry(date).or_default().push(CalendarMarker {
                task_id: task.id,
                title: task.title.clone(),
                reward: task.reward,
            });
        }
    }

    Ok(markers)
}

/// Projects pending/upcoming task markers across an entire year.
pub fn pending_markers_for_year(
    tasks: &[Task],
    year: i16,
) -> Result<BTreeMap<Date, Vec<CalendarMarker>>, DomainError> {
    let mut markers: BTreeMap<Date, Vec<CalendarMarker>> = BTreeMap::new();

    for month in 1..=12 {
        let monthly = pending_markers_for_month(tasks, year, month)?;
        for (date, mut items) in monthly {
            markers.entry(date).or_default().append(&mut items);
        }
    }

    Ok(markers)
}
