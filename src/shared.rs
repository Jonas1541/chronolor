use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("invalid date: {0}")]
    InvalidDate(String),

    #[error("invalid positive category: {0}")]
    InvalidCategory(String),

    #[error("invalid score (expected integer >= 0): {0}")]
    InvalidScore(i64),

    #[error("task title cannot be empty")]
    EmptyTaskTitle,

    #[error("invalid day of month (expected 1..=31): {0}")]
    InvalidDayOfMonth(i64),

    #[error("invalid monthly cycle (expected YYYY-MM): {0}")]
    InvalidYearMonth(String),

    #[error("year out of supported range")]
    YearOverflow,
}

impl From<jiff::Error> for DomainError {
    fn from(err: jiff::Error) -> Self {
        Self::InvalidDate(err.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Physical,
    Intellectual,
    MildBad,
    SevereBad,
}

impl Category {
    /// Canonical fill order for day tile quadrants.
    pub const ALL: [Self; 4] = [
        Self::Physical,
        Self::Intellectual,
        Self::MildBad,
        Self::SevereBad,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PositiveCategory {
    Physical,
    Intellectual,
}

impl PositiveCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Physical => "physical",
            Self::Intellectual => "intellectual",
        }
    }
}

impl From<PositiveCategory> for Category {
    fn from(value: PositiveCategory) -> Self {
        match value {
            PositiveCategory::Physical => Self::Physical,
            PositiveCategory::Intellectual => Self::Intellectual,
        }
    }
}

impl TryFrom<&str> for PositiveCategory {
    type Error = DomainError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "physical" => Ok(Self::Physical),
            "intellectual" => Ok(Self::Intellectual),
            other => Err(DomainError::InvalidCategory(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ScoreCount(u32);

impl ScoreCount {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn is_active(self) -> bool {
        self.0 > 0
    }

    pub const fn incremented(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub const fn decremented(self) -> Self {
        Self(self.0.saturating_sub(1))
    }
}

impl TryFrom<i64> for ScoreCount {
    type Error = DomainError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        u32::try_from(value)
            .map(Self)
            .map_err(|_| DomainError::InvalidScore(value))
    }
}
