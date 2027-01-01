use jiff::civil::Date;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::scores::DayScore;
use crate::shared::Category;

use super::{format_day_heading, format_day_subheading};

pub struct DayViewInit {
    pub date: Date,
    pub today: Date,
    pub score: DayScore,
}

#[derive(Debug)]
pub enum DayViewMsg {
    SetState {
        date: Date,
        today: Date,
        score: DayScore,
    },
    IncrementClicked(Category),
    DecrementClicked(Category),
    PrevClicked,
    NextClicked,
}

#[derive(Debug)]
pub enum DayViewOutput {
    Increment(Category),
    Decrement(Category),
    PrevDay,
    NextDay,
}

pub struct DayView {
    date: Date,
    today: Date,
    score: DayScore,
    card_labels: [gtk::Label; 4],
    card_minus_buttons: [gtk::Button; 4],
}

impl DayView {
    fn sync_cards(&self) {
        for (idx, category) in Category::ALL.into_iter().enumerate() {
            let count = self.score.get(category);
            self.card_labels[idx].set_label(&count.get().to_string());
            self.card_minus_buttons[idx].set_sensitive(count.is_active());
        }
    }
}

#[relm4::component(pub)]
impl SimpleComponent for DayView {
    type Init = DayViewInit;
    type Input = DayViewMsg;
    type Output = DayViewOutput;

    view! {
        gtk::ScrolledWindow {
            set_hscrollbar_policy: gtk::PolicyType::Never,
            set_vexpand: true,

            adw::Clamp {
                set_maximum_size: 640,
                set_margin_all: 24,

                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 24,
                    set_vexpand: true,

                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,
                        set_spacing: 12,
                        set_halign: gtk::Align::Center,

                        gtk::Button {
                            set_icon_name: "go-previous-symbolic",
                            add_css_class: "flat",
                            add_css_class: "circular",
                            set_tooltip_text: Some("Previous Day"),
                            connect_clicked => DayViewMsg::PrevClicked,
                        },

                        gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_spacing: 2,
                            set_width_request: 260,
                            set_valign: gtk::Align::Center,

                            gtk::Label {
                                #[watch]
                                set_label: &format_day_heading(model.date),
                                add_css_class: "title-2",
                            },

                            gtk::Label {
                                #[watch]
                                set_label: &format_day_subheading(model.date, model.today),
                                add_css_class: "dim-label",
                                add_css_class: "caption",
                            },
                        },

                        gtk::Button {
                            set_icon_name: "go-next-symbolic",
                            add_css_class: "flat",
                            add_css_class: "circular",
                            set_tooltip_text: Some("Next Day"),
                            connect_clicked => DayViewMsg::NextClicked,
                        },
                    },

                    #[local_ref]
                    grid -> gtk::Grid {
                        set_row_homogeneous: true,
                        set_column_homogeneous: true,
                        set_row_spacing: 16,
                        set_column_spacing: 16,
                        set_vexpand: true,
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
        let (phys_card, phys_lbl, phys_minus) = build_score_card(
            Category::Physical,
            "Physical",
            "Workouts & movement",
            "score-physical",
            &sender,
        );
        let (intel_card, intel_lbl, intel_minus) = build_score_card(
            Category::Intellectual,
            "Intellectual",
            "Study, code & deep work",
            "score-intellectual",
            &sender,
        );
        let (mild_card, mild_lbl, mild_minus) = build_score_card(
            Category::MildBad,
            "Mild Negative",
            "Minor slip-ups",
            "score-mild-bad",
            &sender,
        );
        let (severe_card, severe_lbl, severe_minus) = build_score_card(
            Category::SevereBad,
            "Severe Negative",
            "Major habits to avoid",
            "score-severe-bad",
            &sender,
        );

        let grid = gtk::Grid::new();
        grid.attach(&phys_card, 0, 0, 1, 1);
        grid.attach(&intel_card, 1, 0, 1, 1);
        grid.attach(&mild_card, 0, 1, 1, 1);
        grid.attach(&severe_card, 1, 1, 1, 1);

        let model = Self {
            date: init.date,
            today: init.today,
            score: init.score,
            card_labels: [phys_lbl, intel_lbl, mild_lbl, severe_lbl],
            card_minus_buttons: [phys_minus, intel_minus, mild_minus, severe_minus],
        };
        model.sync_cards();

        let grid = &grid;
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            DayViewMsg::SetState { date, today, score } => {
                self.date = date;
                self.today = today;
                self.score = score;
                self.sync_cards();
            }
            DayViewMsg::IncrementClicked(cat) => {
                let _ = sender.output(DayViewOutput::Increment(cat));
            }
            DayViewMsg::DecrementClicked(cat) => {
                let _ = sender.output(DayViewOutput::Decrement(cat));
            }
            DayViewMsg::PrevClicked => {
                let _ = sender.output(DayViewOutput::PrevDay);
            }
            DayViewMsg::NextClicked => {
                let _ = sender.output(DayViewOutput::NextDay);
            }
        }
    }
}

fn build_score_card(
    category: Category,
    title: &str,
    subtitle: &str,
    css_class: &str,
    sender: &ComponentSender<DayView>,
) -> (gtk::Overlay, gtk::Label, gtk::Button) {
    let title_label = gtk::Label::builder()
        .label(title)
        .css_classes(["score-title"])
        .build();

    let count_label = gtk::Label::builder()
        .label("0")
        .css_classes(["score-value"])
        .build();

    let subtitle_label = gtk::Label::builder()
        .label(subtitle)
        .css_classes(["dim-label", "caption"])
        .build();

    let inner_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Center)
        .vexpand(true)
        .hexpand(true)
        .build();
    inner_box.append(&title_label);
    inner_box.append(&count_label);
    inner_box.append(&subtitle_label);

    let card_button = gtk::Button::builder()
        .child(&inner_box)
        .css_classes(["card", "score-card", css_class])
        .tooltip_text("Click to add +1")
        .height_request(180)
        .build();

    let inc_sender = sender.clone();
    card_button.connect_clicked(move |_| {
        inc_sender.input(DayViewMsg::IncrementClicked(category));
    });

    let minus_button = gtk::Button::builder()
        .icon_name("list-remove-symbolic")
        .css_classes(["flat", "circular"])
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(10)
        .margin_end(10)
        .tooltip_text("Decrease by 1")
        .build();

    let dec_sender = sender.clone();
    minus_button.connect_clicked(move |_| {
        dec_sender.input(DayViewMsg::DecrementClicked(category));
    });

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&card_button));
    overlay.add_overlay(&minus_button);

    (overlay, count_label, minus_button)
}
