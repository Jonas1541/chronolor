use std::collections::BTreeMap;

use jiff::civil::Date;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::scores::{DayScore, MonthGrid};
use crate::tasks::CalendarMarker;

use super::day_tile::{TileMode, build_day_tile, build_day_tooltip};
use super::month_name;

const WEEKDAY_HEADERS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

pub struct MonthViewInit {
    pub year: i16,
    pub month: i8,
    pub today: Date,
    pub scores: BTreeMap<Date, DayScore>,
    pub markers: BTreeMap<Date, Vec<CalendarMarker>>,
}

#[derive(Debug)]
pub enum MonthViewMsg {
    SetState {
        year: i16,
        month: i8,
        today: Date,
        scores: BTreeMap<Date, DayScore>,
        markers: BTreeMap<Date, Vec<CalendarMarker>>,
    },
    PrevMonth,
    NextMonth,
    SelectDay(Date),
}

#[derive(Debug)]
pub enum MonthViewOutput {
    PrevMonth,
    NextMonth,
    SelectDay(Date),
}

pub struct MonthView {
    year: i16,
    month: i8,
    today: Date,
    scores: BTreeMap<Date, DayScore>,
    markers: BTreeMap<Date, Vec<CalendarMarker>>,
    days_grid: gtk::Grid,
}

impl MonthView {
    fn rebuild_grid(&self, sender: &ComponentSender<Self>) {
        while let Some(child) = self.days_grid.first_child() {
            self.days_grid.remove(&child);
        }

        let Ok(grid_data) = MonthGrid::new(self.year, self.month) else {
            return;
        };

        let leading = usize::from(grid_data.leading_empty_cells);
        let mut max_row = 0_i32;

        for (idx, date) in grid_data.days.iter().copied().enumerate() {
            let slot = leading + idx;
            let col = i32::try_from(slot % 7).unwrap_or(0);
            let row = i32::try_from(slot / 7).unwrap_or(0);
            max_row = max_row.max(row);

            let score = self.scores.get(&date).copied().unwrap_or_default();
            let day_markers = self.markers.get(&date).map(Vec::as_slice).unwrap_or(&[]);
            let is_today = date == self.today;

            let tile = build_day_tile(score, is_today, !day_markers.is_empty(), TileMode::Month);

            let num_class = if score.is_empty() {
                "day-num-empty"
            } else {
                "day-num-colored"
            };
            let day_label = gtk::Label::builder()
                .label(date.day().to_string())
                .halign(gtk::Align::Start)
                .valign(gtk::Align::Start)
                .css_classes([num_class])
                .build();

            let overlay = gtk::Overlay::builder().hexpand(true).vexpand(true).build();
            overlay.set_child(Some(&tile));
            overlay.add_overlay(&day_label);

            let button = gtk::Button::builder()
                .child(&overlay)
                .css_classes(["month-day-btn"])
                .hexpand(true)
                .vexpand(true)
                .build();

            if let Some(tip) = build_day_tooltip(date, score, day_markers, false) {
                button.set_tooltip_text(Some(&tip));
            }

            let day_sender = sender.clone();
            button.connect_clicked(move |_| {
                day_sender.input(MonthViewMsg::SelectDay(date));
            });

            self.days_grid.attach(&button, col, row, 1, 1);
        }

        // Populate trailing rows so every month renders as a consistent 7x6 grid of 1:1 squares.
        for empty_row in (max_row + 1)..6 {
            let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            self.days_grid.attach(&spacer, 0, empty_row, 1, 1);
        }
    }
}

#[relm4::component(pub)]
impl SimpleComponent for MonthView {
    type Init = MonthViewInit;
    type Input = MonthViewMsg;
    type Output = MonthViewOutput;

    view! {
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 16,
            set_margin_all: 24,
            set_hexpand: true,
            set_vexpand: true,

            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 12,
                set_halign: gtk::Align::Center,

                gtk::Button {
                    set_icon_name: "go-previous-symbolic",
                    add_css_class: "flat",
                    add_css_class: "circular",
                    set_tooltip_text: Some("Previous Month"),
                    connect_clicked => MonthViewMsg::PrevMonth,
                },

                gtk::Label {
                    #[watch]
                    set_label: &format!("{} {}", month_name(model.month), model.year),
                    add_css_class: "title-2",
                    set_width_request: 220,
                },

                gtk::Button {
                    set_icon_name: "go-next-symbolic",
                    add_css_class: "flat",
                    add_css_class: "circular",
                    set_tooltip_text: Some("Next Month"),
                    connect_clicked => MonthViewMsg::NextMonth,
                },
            },

            gtk::AspectFrame::new(0.5, 0.5, 7.0 / 6.35, false) {
                set_hexpand: true,
                set_vexpand: true,

                #[wrap(Some)]
                set_child = &gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 8,
                    set_hexpand: true,
                    set_vexpand: true,

                    append: weekday_header,

                    gtk::AspectFrame::new(0.5, 0.0, 7.0 / 6.0, false) {
                        set_hexpand: true,
                        set_vexpand: true,
                        set_child: Some(days_grid),
                    },
                },
            },
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let weekday_header = gtk::Grid::builder()
            .column_homogeneous(true)
            .column_spacing(8)
            .hexpand(true)
            .build();
        for (idx, name) in WEEKDAY_HEADERS.into_iter().enumerate() {
            let col = i32::try_from(idx).unwrap_or(0);
            let lbl = gtk::Label::builder()
                .label(name)
                .css_classes(["dim-label", "caption-heading"])
                .halign(gtk::Align::Center)
                .build();
            weekday_header.attach(&lbl, col, 0, 1, 1);
        }

        let days_grid = gtk::Grid::builder()
            .row_homogeneous(true)
            .column_homogeneous(true)
            .row_spacing(8)
            .column_spacing(8)
            .hexpand(true)
            .vexpand(true)
            .build();

        let model = Self {
            year: init.year,
            month: init.month,
            today: init.today,
            scores: init.scores,
            markers: init.markers,
            days_grid,
        };
        model.rebuild_grid(&sender);

        let weekday_header = &weekday_header;
        let days_grid = &model.days_grid;
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            MonthViewMsg::SetState {
                year,
                month,
                today,
                scores,
                markers,
            } => {
                self.year = year;
                self.month = month;
                self.today = today;
                self.scores = scores;
                self.markers = markers;
                self.rebuild_grid(&sender);
            }
            MonthViewMsg::PrevMonth => {
                let _ = sender.output(MonthViewOutput::PrevMonth);
            }
            MonthViewMsg::NextMonth => {
                let _ = sender.output(MonthViewOutput::NextMonth);
            }
            MonthViewMsg::SelectDay(date) => {
                let _ = sender.output(MonthViewOutput::SelectDay(date));
            }
        }
    }
}
