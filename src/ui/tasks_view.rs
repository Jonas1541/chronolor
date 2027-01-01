use jiff::civil::Date;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::shared::PositiveCategory;
use crate::tasks::{
    CompletedEntry, CompletionId, DayOfMonth, NewTask, Task, TaskId, TaskSchedule, TaskTitle,
    YearMonth,
};

use super::{format_short_date, month_short_name};

pub struct TasksViewInit {
    pub tasks: Vec<Task>,
    pub completed: Vec<CompletedEntry>,
    pub today: Date,
}

#[derive(Debug)]
pub enum TasksViewMsg {
    SetState {
        tasks: Vec<Task>,
        completed: Vec<CompletedEntry>,
        today: Date,
    },
    OpenNewTaskDialog,
}

#[derive(Debug)]
pub enum TasksViewOutput {
    Create(NewTask),
    Complete(TaskId),
    DeleteTask(TaskId),
    UndoCompletion(CompletionId),
    DeleteCompletion(CompletionId),
}

pub struct TasksView {
    tasks: Vec<Task>,
    completed: Vec<CompletedEntry>,
    today: Date,
    root_widget: Option<gtk::Widget>,
    content_box: gtk::Box,
}

impl TasksView {
    fn rebuild_list(&self, sender: &ComponentSender<Self>) {
        while let Some(child) = self.content_box.first_child() {
            self.content_box.remove(&child);
        }

        let mut active: Vec<&Task> = self.tasks.iter().filter(|t| !t.is_completed()).collect();

        if active.is_empty() && self.completed.is_empty() {
            let new_btn = gtk::Button::builder()
                .label("New Task")
                .css_classes(["suggested-action", "pill"])
                .halign(gtk::Align::Center)
                .build();

            let btn_sender = sender.clone();
            new_btn.connect_clicked(move |_| {
                btn_sender.input(TasksViewMsg::OpenNewTaskDialog);
            });

            let status = adw::StatusPage::builder()
                .icon_name("checkbox-checked-symbolic")
                .title("No Tasks Yet")
                .description(
                    "Create one-time or recurring monthly tasks to earn daily points automatically.",
                )
                .child(&new_btn)
                .vexpand(true)
                .build();

            self.content_box.append(&status);
            return;
        }

        active.sort_by_key(|t| {
            (
                !t.is_overdue(self.today),
                t.next_due_date().is_none(),
                t.next_due_date(),
                t.id.get(),
            )
        });

        if !active.is_empty() {
            let group = adw::PreferencesGroup::builder().title("Active").build();
            for task in active {
                group.add(&self.build_active_row(task, sender));
            }
            self.content_box.append(&group);
        }

        if !self.completed.is_empty() {
            let group = adw::PreferencesGroup::builder().title("Completed").build();
            for entry in &self.completed {
                group.add(&build_completed_row(entry, sender));
            }
            self.content_box.append(&group);
        }
    }

    fn build_active_row(&self, task: &Task, sender: &ComponentSender<Self>) -> adw::ActionRow {
        let row = adw::ActionRow::builder()
            .title(task.title.as_str())
            .use_markup(false)
            .build();

        let subtitle = format_active_subtitle(task);
        if !subtitle.is_empty() {
            row.set_subtitle(&subtitle);
        }

        let complete_btn = gtk::Button::builder()
            .icon_name("object-select-symbolic")
            .css_classes(["circular"])
            .valign(gtk::Align::Center)
            .tooltip_text("Mark completed (+1 point today)")
            .build();

        let task_id = task.id;
        let complete_sender = sender.clone();
        complete_btn.connect_clicked(move |_| {
            let _ = complete_sender.output(TasksViewOutput::Complete(task_id));
        });
        row.add_prefix(&complete_btn);

        if task.is_overdue(self.today) {
            let badge = gtk::Label::builder()
                .label("Overdue")
                .css_classes(["overdue-badge"])
                .valign(gtk::Align::Center)
                .build();
            row.add_suffix(&badge);
        }

        row.add_suffix(&build_reward_dot(task.reward));
        row.add_suffix(&build_delete_task_button(task.id, sender));
        row
    }

    fn open_new_task_dialog(&self, sender: &ComponentSender<Self>) {
        let Some(parent) = self.root_widget.as_ref() else {
            return;
        };

        let dialog = adw::Dialog::builder()
            .title("New Task")
            .content_width(420)
            .build();

        let cancel_btn = gtk::Button::with_label("Cancel");
        let create_btn = gtk::Button::builder()
            .label("Create")
            .css_classes(["suggested-action"])
            .build();

        let header = adw::HeaderBar::builder()
            .show_start_title_buttons(false)
            .show_end_title_buttons(false)
            .build();
        header.pack_start(&cancel_btn);
        header.pack_end(&create_btn);

        let details_group = adw::PreferencesGroup::new();

        let title_row = adw::EntryRow::builder().title("Title").build();
        title_row.connect_changed(|row| {
            row.remove_css_class("error");
        });
        details_group.add(&title_row);

        let phys_btn = gtk::ToggleButton::with_label("Physical");
        let intel_btn = gtk::ToggleButton::with_label("Intellectual");
        intel_btn.set_group(Some(&phys_btn));
        phys_btn.set_active(true);

        let reward_toggle_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .css_classes(["linked"])
            .valign(gtk::Align::Center)
            .build();
        reward_toggle_box.append(&phys_btn);
        reward_toggle_box.append(&intel_btn);

        let reward_row = adw::ActionRow::builder()
            .title("Point Category")
            .subtitle("Awarded on completion day")
            .build();
        reward_row.add_suffix(&reward_toggle_box);
        details_group.add(&reward_row);

        let schedule_group = adw::PreferencesGroup::builder().title("Schedule").build();

        let monthly_switch = adw::SwitchRow::builder()
            .title("Repeat Monthly")
            .subtitle("Stays overdue until completed each month")
            .build();
        schedule_group.add(&monthly_switch);

        let has_deadline_switch = adw::SwitchRow::builder().title("Set Deadline").build();
        schedule_group.add(&has_deadline_switch);

        let calendar = gtk::Calendar::new();
        let popover = gtk::Popover::new();
        popover.set_child(Some(&calendar));

        let date_btn = gtk::MenuButton::builder()
            .label(format_short_date(self.today))
            .popover(&popover)
            .valign(gtk::Align::Center)
            .build();

        let date_btn_clone = date_btn.clone();
        let popover_clone = popover.clone();
        calendar.connect_day_selected(move |cal| {
            if let Some(selected) = calendar_to_date(cal) {
                date_btn_clone.set_label(&format_short_date(selected));
            }
            popover_clone.popdown();
        });

        let deadline_row = adw::ActionRow::builder()
            .title("Due Date")
            .visible(false)
            .build();
        deadline_row.add_suffix(&date_btn);
        schedule_group.add(&deadline_row);

        let has_day_switch = adw::SwitchRow::builder()
            .title("Specific Day of Month")
            .visible(false)
            .build();
        schedule_group.add(&has_day_switch);

        let day_spin = adw::SpinRow::with_range(1.0, 31.0, 1.0);
        day_spin.set_title("Day of Month");
        day_spin.set_value(f64::from(self.today.day()));
        day_spin.set_visible(false);
        schedule_group.add(&day_spin);

        {
            let has_deadline = has_deadline_switch.clone();
            let deadline_r = deadline_row.clone();
            let has_day = has_day_switch.clone();
            let day_s = day_spin.clone();
            monthly_switch.connect_active_notify(move |sw| {
                let monthly = sw.is_active();
                has_deadline.set_visible(!monthly);
                deadline_r.set_visible(!monthly && has_deadline.is_active());
                has_day.set_visible(monthly);
                day_s.set_visible(monthly && has_day.is_active());
            });
        }
        {
            let monthly_sw = monthly_switch.clone();
            let deadline_r = deadline_row.clone();
            has_deadline_switch.connect_active_notify(move |sw| {
                deadline_r.set_visible(!monthly_sw.is_active() && sw.is_active());
            });
        }
        {
            let monthly_sw = monthly_switch.clone();
            let day_s = day_spin.clone();
            has_day_switch.connect_active_notify(move |sw| {
                day_s.set_visible(monthly_sw.is_active() && sw.is_active());
            });
        }

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(20)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        body.append(&details_group);
        body.append(&schedule_group);

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(&body));
        dialog.set_child(Some(&toolbar_view));

        let dialog_cancel = dialog.clone();
        cancel_btn.connect_clicked(move |_| {
            dialog_cancel.close();
        });

        let today = self.today;
        let dialog_create = dialog.clone();
        let create_sender = sender.clone();
        let title_for_submit = title_row.clone();
        create_btn.connect_clicked(move |_| {
            let Ok(title) = TaskTitle::try_from(title_for_submit.text().as_str()) else {
                title_for_submit.add_css_class("error");
                title_for_submit.grab_focus();
                return;
            };

            let reward = if phys_btn.is_active() {
                PositiveCategory::Physical
            } else {
                PositiveCategory::Intellectual
            };

            let new_task = if monthly_switch.is_active() {
                let day_of_month = if has_day_switch.is_active() {
                    let raw = day_spin.value().round().clamp(1.0, 31.0) as u8;
                    DayOfMonth::try_from(raw).ok()
                } else {
                    None
                };

                NewTask::Monthly {
                    title,
                    reward,
                    day_of_month,
                    start_cycle: YearMonth::from_date(today),
                }
            } else {
                let deadline = if has_deadline_switch.is_active() {
                    Some(calendar_to_date(&calendar).unwrap_or(today))
                } else {
                    None
                };

                NewTask::OneTime {
                    title,
                    reward,
                    deadline,
                }
            };

            let _ = create_sender.output(TasksViewOutput::Create(new_task));
            dialog_create.close();
        });

        dialog.present(Some(parent));
        title_row.grab_focus();
    }
}

#[relm4::component(pub)]
impl SimpleComponent for TasksView {
    type Init = TasksViewInit;
    type Input = TasksViewMsg;
    type Output = TasksViewOutput;

    view! {
        gtk::ScrolledWindow {
            set_hscrollbar_policy: gtk::PolicyType::Never,
            set_vexpand: true,

            adw::Clamp {
                set_maximum_size: 640,
                set_margin_all: 24,

                #[local_ref]
                content_box -> gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 24,
                    set_vexpand: true,
                },
            },
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let content_box = gtk::Box::new(gtk::Orientation::Vertical, 24);
        let mut model = Self {
            tasks: init.tasks,
            completed: init.completed,
            today: init.today,
            root_widget: None,
            content_box,
        };

        let content_box = &model.content_box;
        let widgets = view_output!();

        model.root_widget = Some(root.upcast());
        model.rebuild_list(&sender);

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            TasksViewMsg::SetState {
                tasks,
                completed,
                today,
            } => {
                self.tasks = tasks;
                self.completed = completed;
                self.today = today;
                self.rebuild_list(&sender);
            }
            TasksViewMsg::OpenNewTaskDialog => {
                self.open_new_task_dialog(&sender);
            }
        }
    }
}

fn build_completed_row(
    entry: &CompletedEntry,
    sender: &ComponentSender<TasksView>,
) -> adw::ActionRow {
    let subtitle = match entry.cycle {
        Some(cycle) => format!(
            "{} {} · Completed on {}",
            month_short_name(cycle.month()),
            cycle.year(),
            format_short_date(entry.completed_on)
        ),
        None => format!("Completed on {}", format_short_date(entry.completed_on)),
    };

    let row = adw::ActionRow::builder()
        .title(entry.task_title.as_str())
        .subtitle(&subtitle)
        .use_markup(false)
        .css_classes(["dim-label"])
        .build();

    let check_icon = gtk::Image::builder()
        .icon_name("emblem-ok-symbolic")
        .valign(gtk::Align::Center)
        .build();
    row.add_prefix(&check_icon);

    row.add_suffix(&build_reward_dot(entry.reward));

    let undo_tooltip = if entry.can_undo {
        "Undo completion (-1 point)"
    } else {
        "Undo newer cycle first"
    };

    let undo_btn = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Center)
        .sensitive(entry.can_undo)
        .tooltip_text(undo_tooltip)
        .build();

    let entry_id = entry.id;
    let undo_sender = sender.clone();
    undo_btn.connect_clicked(move |_| {
        let _ = undo_sender.output(TasksViewOutput::UndoCompletion(entry_id));
    });
    row.add_suffix(&undo_btn);

    let delete_tooltip = if entry.cycle.is_some() {
        "Remove from completed history"
    } else {
        "Delete task"
    };

    let delete_btn = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Center)
        .tooltip_text(delete_tooltip)
        .build();

    let delete_sender = sender.clone();
    delete_btn.connect_clicked(move |_| {
        let _ = delete_sender.output(TasksViewOutput::DeleteCompletion(entry_id));
    });
    row.add_suffix(&delete_btn);

    row
}

fn build_reward_dot(reward: PositiveCategory) -> gtk::Box {
    let (css_class, tooltip) = match reward {
        PositiveCategory::Physical => ("reward-physical", "Awards +1 Physical point"),
        PositiveCategory::Intellectual => ("reward-intellectual", "Awards +1 Intellectual point"),
    };

    gtk::Box::builder()
        .css_classes(["reward-dot", css_class])
        .valign(gtk::Align::Center)
        .tooltip_text(tooltip)
        .build()
}

fn build_delete_task_button(task_id: TaskId, sender: &ComponentSender<TasksView>) -> gtk::Button {
    let delete_btn = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Center)
        .tooltip_text("Delete task")
        .build();

    let delete_sender = sender.clone();
    delete_btn.connect_clicked(move |_| {
        let _ = delete_sender.output(TasksViewOutput::DeleteTask(task_id));
    });

    delete_btn
}

fn format_active_subtitle(task: &Task) -> String {
    match task.schedule {
        TaskSchedule::OneTime {
            deadline: Some(date),
            ..
        } => format!("Due {}", format_short_date(date)),
        TaskSchedule::OneTime { deadline: None, .. } => String::new(),
        TaskSchedule::Monthly {
            day_of_month: Some(day),
            next_due_cycle,
            ..
        } => format!(
            "Monthly · Due {}",
            format_short_date(next_due_cycle.resolve_day(day))
        ),
        TaskSchedule::Monthly {
            day_of_month: None,
            next_due_cycle,
            ..
        } => format!("Monthly · Cycle {next_due_cycle}"),
    }
}

fn calendar_to_date(cal: &gtk::Calendar) -> Option<Date> {
    let dt = cal.date();
    let year = i16::try_from(dt.year()).ok()?;
    let month = i8::try_from(dt.month()).ok()?;
    let day = i8::try_from(dt.day_of_month()).ok()?;
    Date::new(year, month, day).ok()
}
