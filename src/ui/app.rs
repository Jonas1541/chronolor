use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use jiff::civil::Date;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::db::Database;
use crate::error::AppError;
use crate::scores::{self, DayScore};
use crate::shared::{Category, PositiveCategory};
use crate::tasks::{self, CalendarMarker, CompletionId, DeletedItem, NewTask, TaskId};

use super::day_view::{DayView, DayViewInit, DayViewMsg, DayViewOutput};
use super::month_view::{MonthView, MonthViewInit, MonthViewMsg, MonthViewOutput};
use super::tasks_view::{TasksView, TasksViewInit, TasksViewMsg, TasksViewOutput};
use super::year_view::{YearView, YearViewInit, YearViewMsg, YearViewOutput};
use super::{month_short_name, shift_month};

const SCROLL_ZOOM_THRESHOLD: f64 = 0.8;
const SCROLL_ZOOM_COOLDOWN: Duration = Duration::from_millis(220);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Calendar,
    Tasks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomLevel {
    Year,
    Month,
    Day,
}

#[derive(Debug)]
pub enum AppMsg {
    TabChanged(ActiveTab),
    SwitchTab(ActiveTab),
    ZoomLevelChanged(ZoomLevel),
    ZoomOut,
    ZoomIn,
    CtrlScroll(f64),
    OpenMonth { year: i16, month: i8 },
    OpenDay(Date),
    PrevMonth,
    NextMonth,
    PrevYear,
    NextYear,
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
    viewed_year: i16,
    viewed_month: i8,
    current_score: DayScore,
    active_tab: ActiveTab,
    zoom_level: ZoomLevel,
    month_dirty: bool,
    year_dirty: bool,
    scroll_accum: f64,
    last_zoom_at: Option<Instant>,
    view_stack: adw::ViewStack,
    nav_view: adw::NavigationView,
    day_view: Controller<DayView>,
    month_view: Controller<MonthView>,
    year_view: Controller<YearView>,
    tasks_view: Controller<TasksView>,
    toast_overlay: adw::ToastOverlay,
}

impl App {
    fn zoom_out_label(&self) -> String {
        match self.zoom_level {
            ZoomLevel::Day => format!(
                "{} {}",
                month_short_name(self.viewed_month),
                self.viewed_year
            ),
            ZoomLevel::Month => self.viewed_year.to_string(),
            ZoomLevel::Year => String::new(),
        }
    }

    const fn zoom_out_tooltip(&self) -> &'static str {
        match self.zoom_level {
            ZoomLevel::Day => "Zoom out to Month (Ctrl+↓)",
            ZoomLevel::Month => "Zoom out to Year (Ctrl+↓)",
            ZoomLevel::Year => "",
        }
    }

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

    fn mark_calendar_dirty(&mut self) {
        self.month_dirty = true;
        self.year_dirty = true;
    }

    fn zoom_out(&mut self) {
        if self.active_tab != ActiveTab::Calendar {
            return;
        }

        match self.zoom_level {
            ZoomLevel::Day => {
                if self.month_dirty {
                    self.reload_month();
                }
                self.nav_view.pop();
            }
            ZoomLevel::Month => {
                if self.year_dirty {
                    self.reload_year();
                }
                self.nav_view.pop();
            }
            ZoomLevel::Year => {}
        }
    }

    fn zoom_in(&mut self) {
        if self.active_tab != ActiveTab::Calendar {
            return;
        }

        match self.zoom_level {
            ZoomLevel::Year => {
                self.reload_month();
                if self
                    .nav_view
                    .visible_page()
                    .and_then(|p| p.tag())
                    .as_deref()
                    == Some("year")
                {
                    self.nav_view.push_by_tag("month");
                }
            }
            ZoomLevel::Month => {
                let target_date = if self.selected_date.year() == self.viewed_year
                    && self.selected_date.month() == self.viewed_month
                {
                    self.selected_date
                } else if self.today.year() == self.viewed_year
                    && self.today.month() == self.viewed_month
                {
                    self.today
                } else {
                    Date::new(self.viewed_year, self.viewed_month, 1).unwrap_or(self.today)
                };

                self.selected_date = target_date;
                self.reload_day();
                if self
                    .nav_view
                    .visible_page()
                    .and_then(|p| p.tag())
                    .as_deref()
                    == Some("month")
                {
                    self.nav_view.push_by_tag("day");
                }
            }
            ZoomLevel::Day => {}
        }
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

    fn reload_month(&mut self) {
        match load_month_data(&self.db, self.viewed_year, self.viewed_month) {
            Ok((scores, markers)) => {
                self.month_dirty = false;
                self.month_view.emit(MonthViewMsg::SetState {
                    year: self.viewed_year,
                    month: self.viewed_month,
                    today: self.today,
                    scores,
                    markers,
                });
            }
            Err(err) => self.show_toast(&format!("Failed to load month view: {err}")),
        }
    }

    fn reload_year(&mut self) {
        match load_year_data(&self.db, self.viewed_year) {
            Ok((scores, markers)) => {
                self.year_dirty = false;
                self.year_view.emit(YearViewMsg::SetState {
                    year: self.viewed_year,
                    today: self.today,
                    scores,
                    markers,
                });
            }
            Err(err) => self.show_toast(&format!("Failed to load year view: {err}")),
        }
    }

    fn flush_visible_calendar_view(&mut self) {
        match self.zoom_level {
            ZoomLevel::Month if self.month_dirty => self.reload_month(),
            ZoomLevel::Year if self.year_dirty => self.reload_year(),
            _ => {}
        }
    }

    fn sync_viewed_to_selected_date(&mut self) {
        let new_year = self.selected_date.year();
        let new_month = self.selected_date.month();
        if new_year != self.viewed_year {
            self.viewed_year = new_year;
            self.year_dirty = true;
            self.month_dirty = true;
        }
        if new_month != self.viewed_month {
            self.viewed_month = new_month;
            self.month_dirty = true;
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
            set_default_width: 820,
            set_default_height: 660,

            #[wrap(Some)]
            set_content = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {
                    #[wrap(Some)]
                    set_title_widget = &adw::ViewSwitcher {
                        set_stack: Some(view_stack_ref),
                        set_policy: adw::ViewSwitcherPolicy::Wide,
                    },

                    pack_start = &gtk::Button {
                        #[watch]
                        set_visible: model.active_tab == ActiveTab::Calendar
                            && model.zoom_level != ZoomLevel::Year,
                        #[watch]
                        set_tooltip_text: Some(model.zoom_out_tooltip()),
                        connect_clicked => AppMsg::ZoomOut,

                        #[wrap(Some)]
                        set_child = &adw::ButtonContent {
                            set_icon_name: "go-previous-symbolic",
                            #[watch]
                            set_label: &model.zoom_out_label(),
                        },
                    },

                    pack_start = &gtk::Button {
                        set_label: "Today",
                        #[watch]
                        set_visible: model.active_tab == ActiveTab::Calendar
                            && (model.zoom_level != ZoomLevel::Day
                                || model.selected_date != model.today),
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
        gtk::Window::set_default_icon_name(super::APP_ID);

        let today = jiff::ZonedDateTime::now().date();
        let current_score = scores::get_day(&db, today).unwrap_or_default();
        let initial_tasks = tasks::list_all(&db).unwrap_or_default();
        let initial_completed = tasks::list_completions(&db).unwrap_or_default();

        let (initial_month_scores, initial_month_markers) =
            load_month_data(&db, today.year(), today.month()).unwrap_or_default();
        let (initial_year_scores, initial_year_markers) =
            load_year_data(&db, today.year()).unwrap_or_default();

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

        let month_view = MonthView::builder()
            .launch(MonthViewInit {
                year: today.year(),
                month: today.month(),
                today,
                scores: initial_month_scores,
                markers: initial_month_markers,
            })
            .forward(sender.input_sender(), |output| match output {
                MonthViewOutput::PrevMonth => AppMsg::PrevMonth,
                MonthViewOutput::NextMonth => AppMsg::NextMonth,
                MonthViewOutput::SelectDay(date) => AppMsg::OpenDay(date),
            });

        let year_view = YearView::builder()
            .launch(YearViewInit {
                year: today.year(),
                today,
                scores: initial_year_scores,
                markers: initial_year_markers,
            })
            .forward(sender.input_sender(), |output| match output {
                YearViewOutput::PrevYear => AppMsg::PrevYear,
                YearViewOutput::NextYear => AppMsg::NextYear,
                YearViewOutput::SelectMonth { year, month } => AppMsg::OpenMonth { year, month },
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

        let year_page = adw::NavigationPage::builder()
            .child(year_view.widget())
            .title("Year")
            .tag("year")
            .build();
        let month_page = adw::NavigationPage::builder()
            .child(month_view.widget())
            .title("Month")
            .tag("month")
            .build();
        let day_page = adw::NavigationPage::builder()
            .child(day_view.widget())
            .title("Day")
            .tag("day")
            .build();

        let nav_view = adw::NavigationView::new();
        nav_view.add(&year_page);
        nav_view.add(&month_page);
        nav_view.add(&day_page);
        nav_view.replace_with_tags(&["year", "month", "day"]);

        let nav_sender = sender.clone();
        nav_view.connect_visible_page_notify(move |nv| {
            let level = match nv.visible_page().and_then(|p| p.tag()).as_deref() {
                Some("year") => ZoomLevel::Year,
                Some("month") => ZoomLevel::Month,
                _ => ZoomLevel::Day,
            };
            nav_sender.input(AppMsg::ZoomLevelChanged(level));
        });

        // Ctrl + Scroll to zoom out / in on the Calendar tab.
        let scroll_controller =
            gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        scroll_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let scroll_window = root.clone();
        let scroll_sender = sender.clone();
        scroll_controller.connect_scroll(move |ctrl, _dx, dy| {
            if !ctrl
                .current_event_state()
                .contains(gtk::gdk::ModifierType::CONTROL_MASK)
            {
                return gtk::glib::Propagation::Proceed;
            }

            if gtk::prelude::GtkWindowExt::focus(&scroll_window)
                .is_some_and(|w| w.ancestor(adw::Dialog::static_type()).is_some())
            {
                return gtk::glib::Propagation::Proceed;
            }

            scroll_sender.input(AppMsg::CtrlScroll(dy));
            gtk::glib::Propagation::Stop
        });
        nav_view.add_controller(scroll_controller);

        // Ctrl + Arrow shortcuts for switching tabs (Left/Right) and zooming (Up/Down).
        let key_controller = gtk::EventControllerKey::new();
        key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let key_window = root.clone();
        let key_sender = sender.clone();
        key_controller.connect_key_pressed(move |_, key, _, state| {
            let has_ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let has_other = state.intersects(
                gtk::gdk::ModifierType::ALT_MASK
                    | gtk::gdk::ModifierType::SHIFT_MASK
                    | gtk::gdk::ModifierType::SUPER_MASK,
            );
            if !has_ctrl || has_other {
                return gtk::glib::Propagation::Proceed;
            }

            let blocked_by_focus =
                gtk::prelude::GtkWindowExt::focus(&key_window).is_some_and(|w| {
                    w.is::<gtk::Editable>() || w.ancestor(adw::Dialog::static_type()).is_some()
                });
            if blocked_by_focus {
                return gtk::glib::Propagation::Proceed;
            }

            match key {
                gtk::gdk::Key::Left => {
                    key_sender.input(AppMsg::SwitchTab(ActiveTab::Calendar));
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Right => {
                    key_sender.input(AppMsg::SwitchTab(ActiveTab::Tasks));
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Up => {
                    key_sender.input(AppMsg::ZoomIn);
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Down => {
                    key_sender.input(AppMsg::ZoomOut);
                    gtk::glib::Propagation::Stop
                }
                _ => gtk::glib::Propagation::Proceed,
            }
        });
        root.add_controller(key_controller);

        let view_stack = adw::ViewStack::new();
        view_stack.add_titled_with_icon(
            &nav_view,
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
            viewed_year: today.year(),
            viewed_month: today.month(),
            current_score,
            active_tab: ActiveTab::Calendar,
            zoom_level: ZoomLevel::Day,
            month_dirty: false,
            year_dirty: false,
            scroll_accum: 0.0,
            last_zoom_at: None,
            view_stack,
            nav_view,
            day_view,
            month_view,
            year_view,
            tasks_view,
            toast_overlay,
        };

        let view_stack_ref = &model.view_stack;
        let toast_overlay_ref = &model.toast_overlay;
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        let now = jiff::ZonedDateTime::now().date();
        if now != self.today {
            self.today = now;
            self.mark_calendar_dirty();
        }

        match msg {
            AppMsg::TabChanged(tab) => {
                self.active_tab = tab;
                if tab == ActiveTab::Calendar {
                    self.flush_visible_calendar_view();
                }
            }
            AppMsg::SwitchTab(tab) => {
                let name = match tab {
                    ActiveTab::Calendar => "calendar",
                    ActiveTab::Tasks => "tasks",
                };
                self.view_stack.set_visible_child_name(name);
            }
            AppMsg::ZoomLevelChanged(level) => {
                self.zoom_level = level;
                self.flush_visible_calendar_view();
            }
            AppMsg::ZoomOut => {
                self.zoom_out();
            }
            AppMsg::ZoomIn => {
                self.zoom_in();
            }
            AppMsg::CtrlScroll(dy) => {
                if self.active_tab != ActiveTab::Calendar || dy.abs() < f64::EPSILON {
                    return;
                }

                let now_instant = Instant::now();
                if self
                    .last_zoom_at
                    .is_some_and(|prev| now_instant.duration_since(prev) < SCROLL_ZOOM_COOLDOWN)
                {
                    self.scroll_accum = 0.0;
                    return;
                }

                if (self.scroll_accum > 0.0 && dy < 0.0) || (self.scroll_accum < 0.0 && dy > 0.0) {
                    self.scroll_accum = 0.0;
                }

                self.scroll_accum += dy;

                if self.scroll_accum >= SCROLL_ZOOM_THRESHOLD {
                    self.scroll_accum = 0.0;
                    self.last_zoom_at = Some(now_instant);
                    self.zoom_out();
                } else if self.scroll_accum <= -SCROLL_ZOOM_THRESHOLD {
                    self.scroll_accum = 0.0;
                    self.last_zoom_at = Some(now_instant);
                    self.zoom_in();
                }
            }
            AppMsg::OpenMonth { year, month } => {
                self.viewed_year = year;
                self.viewed_month = month;
                self.reload_month();
                if self
                    .nav_view
                    .visible_page()
                    .and_then(|p| p.tag())
                    .as_deref()
                    == Some("year")
                {
                    self.nav_view.push_by_tag("month");
                }
            }
            AppMsg::OpenDay(date) => {
                self.selected_date = date;
                self.sync_viewed_to_selected_date();
                self.reload_day();
                if self
                    .nav_view
                    .visible_page()
                    .and_then(|p| p.tag())
                    .as_deref()
                    == Some("month")
                {
                    self.nav_view.push_by_tag("day");
                }
            }
            AppMsg::PrevMonth => {
                if let Some((year, month)) = shift_month(self.viewed_year, self.viewed_month, -1) {
                    if year != self.viewed_year {
                        self.viewed_year = year;
                        self.year_dirty = true;
                    }
                    self.viewed_month = month;
                    self.reload_month();
                }
            }
            AppMsg::NextMonth => {
                if let Some((year, month)) = shift_month(self.viewed_year, self.viewed_month, 1) {
                    if year != self.viewed_year {
                        self.viewed_year = year;
                        self.year_dirty = true;
                    }
                    self.viewed_month = month;
                    self.reload_month();
                }
            }
            AppMsg::PrevYear => {
                if let Some(year) = self.viewed_year.checked_sub(1).filter(|&y| y >= 1900) {
                    self.viewed_year = year;
                    self.month_dirty = true;
                    self.reload_year();
                }
            }
            AppMsg::NextYear => {
                if let Some(year) = self.viewed_year.checked_add(1).filter(|&y| y <= 2999) {
                    self.viewed_year = year;
                    self.month_dirty = true;
                    self.reload_year();
                }
            }
            AppMsg::Increment(category) => {
                let mut updated = self.current_score;
                updated.increment(category);
                match scores::save_day(&self.db, self.selected_date, updated) {
                    Ok(()) => {
                        self.current_score = updated;
                        self.mark_calendar_dirty();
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
                        self.mark_calendar_dirty();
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
                    self.sync_viewed_to_selected_date();
                    self.reload_day();
                }
            }
            AppMsg::NextDay => {
                if let Ok(next) = self.selected_date.tomorrow() {
                    self.selected_date = next;
                    self.sync_viewed_to_selected_date();
                    self.reload_day();
                }
            }
            AppMsg::GoToday => {
                self.selected_date = self.today;
                self.sync_viewed_to_selected_date();
                self.reload_day();
                if self.zoom_level != ZoomLevel::Day {
                    self.nav_view.replace_with_tags(&["year", "month", "day"]);
                    self.zoom_level = ZoomLevel::Day;
                }
            }
            AppMsg::OpenNewTaskDialog => {
                self.tasks_view.emit(TasksViewMsg::OpenNewTaskDialog);
            }
            AppMsg::CreateTask(new_task) => match tasks::create(&self.db, new_task) {
                Ok(_) => {
                    self.mark_calendar_dirty();
                    self.reload_tasks();
                }
                Err(err) => self.show_toast(&format!("Failed to create task: {err}")),
            },
            AppMsg::CompleteTask(id) => match tasks::complete(&mut self.db, id, self.today) {
                Ok(receipt) => {
                    self.mark_calendar_dirty();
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
                    self.mark_calendar_dirty();
                    self.reload_tasks();
                    self.reload_day();
                    self.show_toast("Task completion undone");
                }
                Err(err) => self.show_toast(&format!("Cannot undo: {err}")),
            },
            AppMsg::DeleteTask(id) => match tasks::delete(&mut self.db, id) {
                Ok(deleted) => {
                    self.mark_calendar_dirty();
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
                    self.mark_calendar_dirty();
                    self.reload_tasks();
                    self.show_undo_delete_toast(msg, deleted, &sender);
                }
                Err(err) => self.show_toast(&format!("Failed to remove item: {err}")),
            },
            AppMsg::RestoreDeleted(item) => match tasks::restore_deleted(&mut self.db, &item) {
                Ok(()) => {
                    self.mark_calendar_dirty();
                    self.reload_tasks();
                    self.show_toast("Restored");
                }
                Err(err) => self.show_toast(&format!("Failed to restore: {err}")),
            },
        }
    }
}

type CalendarData = (
    BTreeMap<Date, DayScore>,
    BTreeMap<Date, Vec<CalendarMarker>>,
);

fn load_month_data(db: &Database, year: i16, month: i8) -> Result<CalendarData, AppError> {
    let month_scores = scores::get_month(db, year, month)?;
    let all_tasks = tasks::list_all(db)?;
    let month_markers = tasks::pending_markers_for_month(&all_tasks, year, month)?;
    Ok((month_scores, month_markers))
}

fn load_year_data(db: &Database, year: i16) -> Result<CalendarData, AppError> {
    let year_scores = scores::get_year(db, year)?;
    let all_tasks = tasks::list_all(db)?;
    let year_markers = tasks::pending_markers_for_year(&all_tasks, year)?;
    Ok((year_scores, year_markers))
}
