use jiff::civil::Date;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::db::Database;
use crate::scores::{self, DayScore};
use crate::shared::{Category, PositiveCategory};
use crate::tasks::{self, CompletionId, DeletedItem, NewTask, TaskId};

use super::day_view::{DayView, DayViewInit, DayViewMsg, DayViewOutput};
use super::tasks_view::{TasksView, TasksViewInit, TasksViewMsg, TasksViewOutput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Calendar,
    Tasks,
}

#[derive(Debug)]
pub enum AppMsg {
    TabChanged(ActiveTab),
    Increment(Category),
    Decrement(Category),
    PrevDay,
    NextDay,
    GoToday,
    OpenNewTaskDialog,
    CreateTask(NewTask),
    CompleteTask(TaskId),
    UndoCompletion(CompletionId),
    DeleteTask(TaskId),
    DeleteCompletion(CompletionId),
    RestoreDeleted(DeletedItem),
}

pub struct App {
    db: Database,
    today: Date,
    selected_date: Date,
    current_score: DayScore,
    active_tab: ActiveTab,
    day_view: Controller<DayView>,
    tasks_view: Controller<TasksView>,
    toast_overlay: adw::ToastOverlay,
}

impl App {
    fn show_toast(&self, message: &str) {
        let toast = adw::Toast::new(message);
        toast.set_timeout(3);
        self.toast_overlay.add_toast(toast);
    }

    fn show_undo_delete_toast(
        &self,
        message: &str,
        deleted: DeletedItem,
        sender: &ComponentSender<Self>,
    ) {
        let toast = adw::Toast::new(message);
        toast.set_button_label(Some("Undo"));
        toast.set_timeout(5);

        let restore_sender = sender.clone();
        toast.connect_button_clicked(move |_| {
            restore_sender.input(AppMsg::RestoreDeleted(deleted.clone()));
        });
        self.toast_overlay.add_toast(toast);
    }

    fn reload_day(&mut self) {
        match scores::get_day(&self.db, self.selected_date) {
            Ok(score) => {
                self.current_score = score;
                self.day_view.emit(DayViewMsg::SetState {
                    date: self.selected_date,
                    today: self.today,
                    score: self.current_score,
                });
            }
            Err(err) => self.show_toast(&format!("Failed to load day score: {err}")),
        }
    }

    fn reload_tasks(&self) {
        match (tasks::list_all(&self.db), tasks::list_completions(&self.db)) {
            (Ok(list), Ok(completed)) => self.tasks_view.emit(TasksViewMsg::SetState {
                tasks: list,
                completed,
                today: self.today,
            }),
            (Err(err), _) | (_, Err(err)) => {
                self.show_toast(&format!("Failed to load tasks: {err}"));
            }
        }
    }
}

#[relm4::component(pub)]
impl SimpleComponent for App {
    type Init = Database;
    type Input = AppMsg;
    type Output = ();

    view! {
        adw::ApplicationWindow {
            set_title: Some("Chronolor"),
            set_default_width: 720,
            set_default_height: 620,

            #[wrap(Some)]
            set_content = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {
                    #[wrap(Some)]
                    set_title_widget = &adw::ViewSwitcher {
                        set_stack: Some(view_stack_ref),
                        set_policy: adw::ViewSwitcherPolicy::Wide,
                    },

                    pack_start = &gtk::Button {
                        set_label: "Today",
                        #[watch]
                        set_visible: model.active_tab == ActiveTab::Calendar
                            && model.selected_date != model.today,
                        connect_clicked => AppMsg::GoToday,
                    },

                    pack_end = &gtk::Button {
                        set_icon_name: "list-add-symbolic",
                        set_tooltip_text: Some("New Task"),
                        #[watch]
                        set_visible: model.active_tab == ActiveTab::Tasks,
                        connect_clicked => AppMsg::OpenNewTaskDialog,
                    },
                },

                set_content: Some(toast_overlay_ref),
            },
        }
    }

    fn init(
        db: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        super::load_css();

        let today = jiff::ZonedDateTime::now().date();
        let current_score = scores::get_day(&db, today).unwrap_or_default();
        let initial_tasks = tasks::list_all(&db).unwrap_or_default();
        let initial_completed = tasks::list_completions(&db).unwrap_or_default();

        let day_view = DayView::builder()
            .launch(DayViewInit {
                date: today,
                today,
                score: current_score,
            })
            .forward(sender.input_sender(), |output| match output {
                DayViewOutput::Increment(cat) => AppMsg::Increment(cat),
                DayViewOutput::Decrement(cat) => AppMsg::Decrement(cat),
                DayViewOutput::PrevDay => AppMsg::PrevDay,
                DayViewOutput::NextDay => AppMsg::NextDay,
            });

        let tasks_view = TasksView::builder()
            .launch(TasksViewInit {
                tasks: initial_tasks,
                completed: initial_completed,
                today,
            })
            .forward(sender.input_sender(), |output| match output {
                TasksViewOutput::Create(new_task) => AppMsg::CreateTask(new_task),
                TasksViewOutput::Complete(id) => AppMsg::CompleteTask(id),
                TasksViewOutput::DeleteTask(id) => AppMsg::DeleteTask(id),
                TasksViewOutput::UndoCompletion(id) => AppMsg::UndoCompletion(id),
                TasksViewOutput::DeleteCompletion(id) => AppMsg::DeleteCompletion(id),
            });

        let view_stack = adw::ViewStack::new();
        view_stack.add_titled_with_icon(
            day_view.widget(),
            Some("calendar"),
            "Calendar",
            "x-office-calendar-symbolic",
        );
        view_stack.add_titled_with_icon(
            tasks_view.widget(),
            Some("tasks"),
            "Tasks",
            "checkbox-checked-symbolic",
        );

        let tab_sender = sender.clone();
        view_stack.connect_visible_child_name_notify(move |stack| {
            let tab = match stack.visible_child_name().as_deref() {
                Some("tasks") => ActiveTab::Tasks,
                _ => ActiveTab::Calendar,
            };
            tab_sender.input(AppMsg::TabChanged(tab));
        });

        let toast_overlay = adw::ToastOverlay::new();
        toast_overlay.set_child(Some(&view_stack));

        let model = Self {
            db,
            today,
            selected_date: today,
            current_score,
            active_tab: ActiveTab::Calendar,
            day_view,
            tasks_view,
            toast_overlay,
        };

        let view_stack_ref = &view_stack;
        let toast_overlay_ref = &model.toast_overlay;
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        let now = jiff::ZonedDateTime::now().date();
        if now != self.today {
            self.today = now;
        }

        match msg {
            AppMsg::TabChanged(tab) => {
                self.active_tab = tab;
            }
            AppMsg::Increment(category) => {
                let mut updated = self.current_score;
                updated.increment(category);
                match scores::save_day(&self.db, self.selected_date, updated) {
                    Ok(()) => {
                        self.current_score = updated;
                        self.day_view.emit(DayViewMsg::SetState {
                            date: self.selected_date,
                            today: self.today,
                            score: self.current_score,
                        });
                    }
                    Err(err) => self.show_toast(&format!("Failed to save score: {err}")),
                }
            }
            AppMsg::Decrement(category) => {
                let mut updated = self.current_score;
                updated.decrement(category);
                match scores::save_day(&self.db, self.selected_date, updated) {
                    Ok(()) => {
                        self.current_score = updated;
                        self.day_view.emit(DayViewMsg::SetState {
                            date: self.selected_date,
                            today: self.today,
                            score: self.current_score,
                        });
                    }
                    Err(err) => self.show_toast(&format!("Failed to save score: {err}")),
                }
            }
            AppMsg::PrevDay => {
                if let Ok(prev) = self.selected_date.yesterday() {
                    self.selected_date = prev;
                    self.reload_day();
                }
            }
            AppMsg::NextDay => {
                if let Ok(next) = self.selected_date.tomorrow() {
                    self.selected_date = next;
                    self.reload_day();
                }
            }
            AppMsg::GoToday => {
                self.selected_date = self.today;
                self.reload_day();
            }
            AppMsg::OpenNewTaskDialog => {
                self.tasks_view.emit(TasksViewMsg::OpenNewTaskDialog);
            }
            AppMsg::CreateTask(new_task) => match tasks::create(&self.db, new_task) {
                Ok(_) => self.reload_tasks(),
                Err(err) => self.show_toast(&format!("Failed to create task: {err}")),
            },
            AppMsg::CompleteTask(id) => match tasks::complete(&mut self.db, id, self.today) {
                Ok(receipt) => {
                    self.reload_tasks();
                    self.reload_day();

                    let reward_name = match receipt.reward {
                        PositiveCategory::Physical => "Physical",
                        PositiveCategory::Intellectual => "Intellectual",
                    };
                    let toast = adw::Toast::new(&format!("Task completed (+1 {reward_name})"));
                    toast.set_button_label(Some("Undo"));
                    toast.set_timeout(5);

                    let completion_id = receipt.completion_id;
                    let undo_sender = sender.clone();
                    toast.connect_button_clicked(move |_| {
                        undo_sender.input(AppMsg::UndoCompletion(completion_id));
                    });
                    self.toast_overlay.add_toast(toast);
                }
                Err(err) => self.show_toast(&format!("Failed to complete task: {err}")),
            },
            AppMsg::UndoCompletion(id) => match tasks::undo_completion(&mut self.db, id) {
                Ok(()) => {
                    self.reload_tasks();
                    self.reload_day();
                    self.show_toast("Task completion undone");
                }
                Err(err) => self.show_toast(&format!("Cannot undo: {err}")),
            },
            AppMsg::DeleteTask(id) => match tasks::delete(&mut self.db, id) {
                Ok(deleted) => {
                    self.reload_tasks();
                    self.show_undo_delete_toast("Task deleted", deleted, &sender);
                }
                Err(err) => self.show_toast(&format!("Failed to delete task: {err}")),
            },
            AppMsg::DeleteCompletion(id) => match tasks::delete_completed_entry(&mut self.db, id) {
                Ok(deleted) => {
                    let msg = match deleted {
                        DeletedItem::Task(_) => "Task deleted",
                        DeletedItem::MonthlyCompletion(_) => "Removed from completed",
                    };
                    self.reload_tasks();
                    self.show_undo_delete_toast(msg, deleted, &sender);
                }
                Err(err) => self.show_toast(&format!("Failed to remove item: {err}")),
            },
            AppMsg::RestoreDeleted(item) => match tasks::restore_deleted(&mut self.db, &item) {
                Ok(()) => {
                    self.reload_tasks();
                    self.show_toast("Restored");
                }
                Err(err) => self.show_toast(&format!("Failed to restore: {err}")),
            },
        }
    }
}
