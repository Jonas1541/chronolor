use std::collections::BTreeMap;

use jiff::civil::Date;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::scores::{DayScore, MonthGrid};
use crate::tasks::CalendarMarker;

use super::day_tile::{TileMode, build_day_tile, build_day_tooltip};
use super::month_name;

const WEEKDAY_INITIALS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];

pub struct YearViewInit {
    pub year: i16,
    pub today: Date,
    pub scores: BTreeMap<Date, DayScore>,
    pub markers: BTreeMap<Date, Vec<CalendarMarker>>,
}

#[derive(Debug)]
pub enum YearViewMsg {
    SetState {
        year: i16,
        today: Date,
        scores: BTreeMap<Date, DayScore>,
        markers: BTreeMap<Date, Vec<CalendarMarker>>,
    },
    PrevYear,
    NextYear,
    SelectMonth {
        year: i16,
        month: i8,
    },
}

#[derive(Debug)]
pub enum YearViewOutput {
    PrevYear,
    NextYear,
    SelectMonth { year: i16, month: i8 },
}

pub struct YearView {
    year: i16,
    today: Date,
    scores: BTreeMap<Date, DayScore>,
    markers: BTreeMap<Date, Vec<CalendarMarker>>,
    months_box: gtk::FlowBox,
}

impl YearView {
    fn rebuild_months(&self, sender: &ComponentSender<Self>) {
        while let Some(child) = self.months_box.first_child() {
            self.months_box.remove(&child);
        }

        for month in 1..=12 {
            let card = self.build_month_card(month, sender);
            self.months_box.append(&card);
        }
    }

    fn build_month_card(&self, month: i8, sender: &ComponentSender<Self>) -> gtk::Box {
        let card = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .css_classes(["card", "year-month-card"])
            .build();
        card.set_cursor_from_name(Some("pointer"));

        let is_current_month = self.year == self.today.year() && month == self.today.month();
        let title_label = gtk::Label::builder()
            .label(month_name(month))
            .halign(gtk::Align::Start)
            .css_classes(if is_current_month {
                ["heading", "accent"]
            } else {
                ["heading", "year-month-title"]
            })
            .build();
        card.append(&title_label);

        let mini_grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .row_homogeneous(true)
            .column_spacing(3)
            .row_spacing(3)
            .halign(gtk::Align::Center)
            .build();

        for (idx, initial) in WEEKDAY_INITIALS.into_iter().enumerate() {
            let col = i32::try_from(idx).unwrap_or(0);
            let lbl = gtk::Label::builder()
                .label(initial)
                .css_classes(["dim-label", "year-weekday"])
                .halign(gtk::Align::Center)
                .build();
            mini_grid.attach(&lbl, col, 0, 1, 1);
        }

        if let Ok(grid_data) = MonthGrid::new(self.year, month) {
            let leading = usize::from(grid_data.leading_empty_cells);
            let mut max_row = 0_i32;

            for (idx, date) in grid_data.days.iter().copied().enumerate() {
                let slot = leading + idx;
                let col = i32::try_from(slot % 7).unwrap_or(0);
                let row = i32::try_from(slot / 7).unwrap_or(0) + 1;
                max_row = max_row.max(row);

                let score = self.scores.get(&date).copied().unwrap_or_default();
                let day_markers = self.markers.get(&date).map(Vec::as_slice).unwrap_or(&[]);
                let is_today = date == self.today;

                let tile = build_day_tile(score, is_today, !day_markers.is_empty(), TileMode::Year);
                if let Some(tip) = build_day_tooltip(date, score, day_markers, true) {
                    tile.set_tooltip_text(Some(&tip));
                }

                mini_grid.attach(&tile, col, row, 1, 1);
            }

            // Keep every mini-month card aligned to 6 calendar rows.
            if max_row < 6 {
                let spacer = gtk::Box::builder()
                    .width_request(18)
                    .height_request(18)
                    .build();
                mini_grid.attach(&spacer, 0, 6, 1, 1);
            }
        }

        card.append(&mini_grid);

        let year = self.year;
        let click = gtk::GestureClick::new();
        let month_sender = sender.clone();
        click.connect_released(move |_, _, _, _| {
            month_sender.input(YearViewMsg::SelectMonth { year, month });
        });
        card.add_controller(click);

        card
    }
}

#[relm4::component(pub)]
impl SimpleComponent for YearView {
    type Init = YearViewInit;
    type Input = YearViewMsg;
    type Output = YearViewOutput;

    view! {
        gtk::ScrolledWindow {
            set_hscrollbar_policy: gtk::PolicyType::Never,
            set_vexpand: true,

            adw::Clamp {
                set_maximum_size: 980,
                set_margin_all: 24,

                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 20,

                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,
                        set_spacing: 12,
                        set_halign: gtk::Align::Center,

                        gtk::Button {
                            set_icon_name: "go-previous-symbolic",
                            add_css_class: "flat",
                            add_css_class: "circular",
                            set_tooltip_text: Some("Previous Year"),
                            connect_clicked => YearViewMsg::PrevYear,
                        },

                        gtk::Label {
                            #[watch]
                            set_label: &model.year.to_string(),
                            add_css_class: "title-2",
                            set_width_request: 120,
                        },

                        gtk::Button {
                            set_icon_name: "go-next-symbolic",
                            add_css_class: "flat",
                            add_css_class: "circular",
                            set_tooltip_text: Some("Next Year"),
                            connect_clicked => YearViewMsg::NextYear,
                        },
                    },

                    #[local_ref]
                    months_box -> gtk::FlowBox {
                        set_selection_mode: gtk::SelectionMode::None,
                        set_homogeneous: true,
                        set_min_children_per_line: 2,
                        set_max_children_per_line: 4,
                        set_column_spacing: 12,
                        set_row_spacing: 12,
                        set_valign: gtk::Align::Start,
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
        let months_box = gtk::FlowBox::new();
        let model = Self {
            year: init.year,
            today: init.today,
            scores: init.scores,
            markers: init.markers,
            months_box,
        };
        model.rebuild_months(&sender);

        let months_box = &model.months_box;
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            YearViewMsg::SetState {
                year,
                today,
                scores,
                markers,
            } => {
                self.year = year;
                self.today = today;
                self.scores = scores;
                self.markers = markers;
                self.rebuild_months(&sender);
            }
            YearViewMsg::PrevYear => {
                let _ = sender.output(YearViewOutput::PrevYear);
            }
            YearViewMsg::NextYear => {
                let _ = sender.output(YearViewOutput::NextYear);
            }
            YearViewMsg::SelectMonth { year, month } => {
                let _ = sender.output(YearViewOutput::SelectMonth { year, month });
            }
        }
    }
}
