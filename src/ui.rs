mod app;
mod day_tile;
mod day_view;
mod month_view;
mod tasks_view;
mod year_view;

use jiff::civil::{Date, Weekday};
use relm4::RelmApp;
use relm4::gtk;

use crate::db::Database;

pub const APP_ID: &str = "io.github.jonas1541.Chronolor";

pub fn run(db: Database) {
    let app = RelmApp::new(APP_ID);
    app.run::<app::App>(db);
}

pub(super) fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(APP_CSS);

    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub(super) fn shift_month(year: i16, month: i8, delta: i8) -> Option<(i16, i8)> {
    let total = i32::from(year) * 12 + i32::from(month - 1) + i32::from(delta);
    let new_year = i16::try_from(total.div_euclid(12)).ok()?;
    let new_month = i8::try_from(total.rem_euclid(12) + 1).ok()?;
    Date::new(new_year, new_month, 1).ok()?;
    Some((new_year, new_month))
}

pub(super) fn format_day_heading(date: Date) -> String {
    format!(
        "{}, {} {}",
        weekday_name(date.weekday()),
        month_name(date.month()),
        date.day()
    )
}

pub(super) fn format_day_subheading(date: Date, today: Date) -> String {
    if date == today {
        format!("{} · Today", date.year())
    } else {
        date.year().to_string()
    }
}

pub(super) fn format_short_date(date: Date) -> String {
    format!(
        "{} {}, {}",
        month_short_name(date.month()),
        date.day(),
        date.year()
    )
}

pub(super) const fn weekday_name(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Sunday => "Sunday",
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
    }
}

pub(super) const fn month_name(month: i8) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

pub(super) const fn month_short_name(month: i8) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

const APP_CSS: &str = r#"
.score-card {
    border-radius: 16px;
    padding: 20px;
    border-width: 2px;
    border-style: solid;
    transition: background-color 140ms ease, border-color 140ms ease;
}

.score-title {
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.02em;
}

.score-value {
    font-size: 52px;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
}

.score-physical {
    background-color: rgba(51, 209, 122, 0.12);
    border-color: rgba(51, 209, 122, 0.45);
}
.score-physical:hover {
    background-color: rgba(51, 209, 122, 0.22);
    border-color: #33d17a;
}
.score-physical .score-value {
    color: #2ec27e;
}

.score-intellectual {
    background-color: rgba(53, 132, 228, 0.12);
    border-color: rgba(53, 132, 228, 0.45);
}
.score-intellectual:hover {
    background-color: rgba(53, 132, 228, 0.22);
    border-color: #3584e4;
}
.score-intellectual .score-value {
    color: #3584e4;
}

.score-mild-bad {
    background-color: rgba(246, 211, 45, 0.14);
    border-color: rgba(229, 165, 10, 0.50);
}
.score-mild-bad:hover {
    background-color: rgba(246, 211, 45, 0.24);
    border-color: #e5a50a;
}
.score-mild-bad .score-value {
    color: #e5a50a;
}

.score-severe-bad {
    background-color: rgba(224, 27, 36, 0.12);
    border-color: rgba(224, 27, 36, 0.45);
}
.score-severe-bad:hover {
    background-color: rgba(224, 27, 36, 0.22);
    border-color: #e01b24;
}
.score-severe-bad .score-value {
    color: #e01b24;
}

.reward-dot {
    min-width: 10px;
    min-height: 10px;
    border-radius: 999px;
}

.reward-physical {
    background-color: #33d17a;
}

.reward-intellectual {
    background-color: #3584e4;
}

.overdue-badge {
    background-color: rgba(224, 27, 36, 0.16);
    color: #e01b24;
    border-radius: 999px;
    padding: 2px 9px;
    font-size: 11px;
    font-weight: 700;
}

.month-day-btn {
    padding: 0;
    background: transparent;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    min-width: 0;
    min-height: 0;
}
.month-day-btn:hover {
    outline: 2px solid alpha(currentColor, 0.35);
    outline-offset: 1px;
}

.day-num-empty {
    font-size: 13px;
    font-weight: 700;
    padding: 2px 6px;
    margin: 5px;
}

.day-num-colored {
    font-size: 13px;
    font-weight: 700;
    color: #ffffff;
    background-color: rgba(0, 0, 0, 0.48);
    border-radius: 6px;
    padding: 1px 6px;
    margin: 5px;
}

.year-month-card {
    padding: 12px;
    border-radius: 12px;
}
.year-month-card:hover {
    outline: 2px solid alpha(currentColor, 0.25);
}

.year-weekday {
    font-size: 10px;
    font-weight: 700;
}
"#;
