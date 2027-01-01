use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use super::domain::{
    CompletedEntry, CompletionId, DayOfMonth, NewTask, StoredCompletion, Task, TaskId,
    TaskSchedule, TaskTitle, YearMonth,
};
use crate::error::AppError;
use crate::shared::PositiveCategory;

struct TaskRow {
    id: i64,
    title: String,
    reward: String,
    schedule_kind: String,
    deadline: Option<String>,
    completed_on: Option<String>,
    day_of_month: Option<i64>,
    start_cycle: Option<String>,
    next_due_cycle: Option<String>,
}

impl TaskRow {
    fn into_task(self) -> Result<Task, AppError> {
        let title = TaskTitle::try_from(self.title)?;
        let reward = PositiveCategory::try_from(self.reward.as_str())?;

        let schedule = match self.schedule_kind.as_str() {
            "one_time" => TaskSchedule::OneTime {
                deadline: parse_opt_date(self.deadline)?,
                completed_on: parse_opt_date(self.completed_on)?,
            },
            "monthly" => {
                let day_of_month = self.day_of_month.map(DayOfMonth::try_from).transpose()?;
                let start_cycle = parse_req_ym(self.start_cycle, "start_cycle")?;
                let next_due_cycle = parse_req_ym(self.next_due_cycle, "next_due_cycle")?;

                TaskSchedule::Monthly {
                    day_of_month,
                    start_cycle,
                    next_due_cycle,
                }
            }
            other => {
                return Err(AppError::InvalidStoredData(format!(
                    "unknown schedule_kind: {other}"
                )));
            }
        };

        Ok(Task {
            id: TaskId::new(self.id),
            title,
            reward,
            schedule,
        })
    }
}

struct StoredCompletionRow {
    id: i64,
    task_id: i64,
    completed_on: String,
    cycle: Option<String>,
    reward: String,
}

impl StoredCompletionRow {
    fn into_stored(self) -> Result<StoredCompletion, AppError> {
        let completed_on = parse_req_date(self.completed_on, "completed_on")?;
        let cycle = parse_opt_ym(self.cycle)?;
        let reward = PositiveCategory::try_from(self.reward.as_str())?;

        Ok(StoredCompletion {
            id: CompletionId::new(self.id),
            task_id: TaskId::new(self.task_id),
            completed_on,
            cycle,
            reward,
        })
    }
}

struct CompletedEntryRow {
    id: i64,
    task_id: i64,
    task_title: String,
    reward: String,
    completed_on: String,
    cycle: Option<String>,
    schedule_kind: String,
    next_due_cycle: Option<String>,
}

impl CompletedEntryRow {
    fn into_visible_entry(self) -> Result<Option<CompletedEntry>, AppError> {
        let cycle = parse_opt_ym(self.cycle)?;

        let is_visible = match self.schedule_kind.as_str() {
            "one_time" => true,
            "monthly" => {
                let next_due = parse_req_ym(self.next_due_cycle, "next_due_cycle")?;
                next_due.prev().ok() == cycle
            }
            other => {
                return Err(AppError::InvalidStoredData(format!(
                    "unknown schedule_kind: {other}"
                )));
            }
        };

        if !is_visible {
            return Ok(None);
        }

        let task_title = TaskTitle::try_from(self.task_title)?;
        let reward = PositiveCategory::try_from(self.reward.as_str())?;
        let completed_on = parse_req_date(self.completed_on, "completed_on")?;

        Ok(Some(CompletedEntry {
            id: CompletionId::new(self.id),
            task_id: TaskId::new(self.task_id),
            task_title,
            reward,
            completed_on,
            cycle,
        }))
    }
}

pub(super) fn insert(conn: &Connection, new_task: NewTask) -> Result<Task, AppError> {
    let (title, reward, schedule) = match new_task {
        NewTask::OneTime {
            title,
            reward,
            deadline,
        } => {
            conn.execute(
                "INSERT INTO tasks (title, reward, schedule_kind, deadline)
                 VALUES (?1, ?2, 'one_time', ?3)",
                params![
                    title.as_str(),
                    reward.as_str(),
                    deadline.map(|d| d.to_string())
                ],
            )?;
            (
                title,
                reward,
                TaskSchedule::OneTime {
                    deadline,
                    completed_on: None,
                },
            )
        }
        NewTask::Monthly {
            title,
            reward,
            day_of_month,
            start_cycle,
        } => {
            let cycle_str = start_cycle.to_string();
            conn.execute(
                "INSERT INTO tasks (title, reward, schedule_kind, day_of_month, start_cycle, next_due_cycle)
                 VALUES (?1, ?2, 'monthly', ?3, ?4, ?4)",
                params![
                    title.as_str(),
                    reward.as_str(),
                    day_of_month.map(|d| i64::from(d.get())),
                    cycle_str,
                ],
            )?;
            (
                title,
                reward,
                TaskSchedule::Monthly {
                    day_of_month,
                    start_cycle,
                    next_due_cycle: start_cycle,
                },
            )
        }
    };

    let id = TaskId::new(conn.last_insert_rowid());
    Ok(Task {
        id,
        title,
        reward,
        schedule,
    })
}

pub(super) fn restore_task(conn: &Connection, task: &Task) -> Result<(), AppError> {
    match task.schedule {
        TaskSchedule::OneTime {
            deadline,
            completed_on,
        } => {
            conn.execute(
                "INSERT INTO tasks (id, title, reward, schedule_kind, deadline, completed_on)
                 VALUES (?1, ?2, ?3, 'one_time', ?4, ?5)",
                params![
                    task.id.get(),
                    task.title.as_str(),
                    task.reward.as_str(),
                    deadline.map(|d| d.to_string()),
                    completed_on.map(|d| d.to_string()),
                ],
            )?;
        }
        TaskSchedule::Monthly {
            day_of_month,
            start_cycle,
            next_due_cycle,
        } => {
            conn.execute(
                "INSERT INTO tasks (
                     id, title, reward, schedule_kind,
                     day_of_month, start_cycle, next_due_cycle
                 )
                 VALUES (?1, ?2, ?3, 'monthly', ?4, ?5, ?6)",
                params![
                    task.id.get(),
                    task.title.as_str(),
                    task.reward.as_str(),
                    day_of_month.map(|d| i64::from(d.get())),
                    start_cycle.to_string(),
                    next_due_cycle.to_string(),
                ],
            )?;
        }
    }

    Ok(())
}

pub(super) fn find_by_id(conn: &Connection, id: TaskId) -> Result<Option<Task>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, title, reward, schedule_kind, deadline, completed_on,
                    day_of_month, start_cycle, next_due_cycle
             FROM tasks
             WHERE id = ?1",
            params![id.get()],
            map_row,
        )
        .optional()?;

    row.map(TaskRow::into_task).transpose()
}

pub(super) fn list_all(conn: &Connection) -> Result<Vec<Task>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, reward, schedule_kind, deadline, completed_on,
                day_of_month, start_cycle, next_due_cycle
         FROM tasks
         ORDER BY id ASC",
    )?;

    let rows = stmt.query_map([], map_row)?;
    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row?.into_task()?);
    }

    Ok(tasks)
}

pub(super) fn delete(conn: &Connection, id: TaskId) -> Result<(), AppError> {
    conn.execute("DELETE FROM tasks WHERE id = ?1", params![id.get()])?;
    Ok(())
}

pub(super) fn mark_one_time_completed(
    conn: &Connection,
    id: TaskId,
    completed_on: Date,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE tasks SET completed_on = ?1 WHERE id = ?2",
        params![completed_on.to_string(), id.get()],
    )?;
    Ok(())
}

pub(super) fn clear_one_time_completion(conn: &Connection, id: TaskId) -> Result<(), AppError> {
    conn.execute(
        "UPDATE tasks SET completed_on = NULL WHERE id = ?1",
        params![id.get()],
    )?;
    Ok(())
}

pub(super) fn set_next_due_cycle(
    conn: &Connection,
    id: TaskId,
    next_cycle: YearMonth,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE tasks SET next_due_cycle = ?1 WHERE id = ?2",
        params![next_cycle.to_string(), id.get()],
    )?;
    Ok(())
}

pub(super) fn insert_completion(
    conn: &Connection,
    task_id: TaskId,
    completed_on: Date,
    cycle: Option<YearMonth>,
    reward: PositiveCategory,
) -> Result<CompletionId, AppError> {
    conn.execute(
        "INSERT INTO task_completions (task_id, completed_on, cycle, reward)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            task_id.get(),
            completed_on.to_string(),
            cycle.map(|c| c.to_string()),
            reward.as_str(),
        ],
    )?;
    Ok(CompletionId::new(conn.last_insert_rowid()))
}

pub(super) fn restore_completion(
    conn: &Connection,
    comp: &StoredCompletion,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO task_completions (id, task_id, completed_on, cycle, reward)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            comp.id.get(),
            comp.task_id.get(),
            comp.completed_on.to_string(),
            comp.cycle.map(|c| c.to_string()),
            comp.reward.as_str(),
        ],
    )?;
    Ok(())
}

pub(super) fn find_completion_by_id(
    conn: &Connection,
    id: CompletionId,
) -> Result<Option<StoredCompletion>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, task_id, completed_on, cycle, reward
             FROM task_completions
             WHERE id = ?1",
            params![id.get()],
            map_stored_completion,
        )
        .optional()?;

    row.map(StoredCompletionRow::into_stored).transpose()
}

pub(super) fn list_completions_for_task(
    conn: &Connection,
    task_id: TaskId,
) -> Result<Vec<StoredCompletion>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, task_id, completed_on, cycle, reward
         FROM task_completions
         WHERE task_id = ?1
         ORDER BY id ASC",
    )?;

    let rows = stmt.query_map(params![task_id.get()], map_stored_completion)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?.into_stored()?);
    }

    Ok(items)
}

pub(super) fn list_completions(conn: &Connection) -> Result<Vec<CompletedEntry>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT tc.id, tc.task_id, t.title, tc.reward, tc.completed_on, tc.cycle,
                t.schedule_kind, t.next_due_cycle
         FROM task_completions tc
         INNER JOIN tasks t ON t.id = tc.task_id
         ORDER BY tc.id DESC",
    )?;

    let rows = stmt.query_map([], |r| {
        Ok(CompletedEntryRow {
            id: r.get(0)?,
            task_id: r.get(1)?,
            task_title: r.get(2)?,
            reward: r.get(3)?,
            completed_on: r.get(4)?,
            cycle: r.get(5)?,
            schedule_kind: r.get(6)?,
            next_due_cycle: r.get(7)?,
        })
    })?;

    let mut entries = Vec::new();
    for row in rows {
        if let Some(entry) = row?.into_visible_entry()? {
            entries.push(entry);
        }
    }

    Ok(entries)
}

pub(super) fn delete_completion(
    conn: &Connection,
    completion_id: CompletionId,
) -> Result<bool, AppError> {
    let rows = conn.execute(
        "DELETE FROM task_completions WHERE id = ?1",
        params![completion_id.get()],
    )?;
    Ok(rows > 0)
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRow> {
    Ok(TaskRow {
        id: row.get(0)?,
        title: row.get(1)?,
        reward: row.get(2)?,
        schedule_kind: row.get(3)?,
        deadline: row.get(4)?,
        completed_on: row.get(5)?,
        day_of_month: row.get(6)?,
        start_cycle: row.get(7)?,
        next_due_cycle: row.get(8)?,
    })
}

fn map_stored_completion(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredCompletionRow> {
    Ok(StoredCompletionRow {
        id: row.get(0)?,
        task_id: row.get(1)?,
        completed_on: row.get(2)?,
        cycle: row.get(3)?,
        reward: row.get(4)?,
    })
}

fn parse_req_date(raw: String, field: &str) -> Result<Date, AppError> {
    raw.parse::<Date>()
        .map_err(|_| AppError::InvalidStoredData(format!("invalid date in {field}: {raw}")))
}

fn parse_opt_date(raw: Option<String>) -> Result<Option<Date>, AppError> {
    raw.map(|s| {
        s.parse::<Date>()
            .map_err(|_| AppError::InvalidStoredData(format!("invalid date: {s}")))
    })
    .transpose()
}

fn parse_opt_ym(raw: Option<String>) -> Result<Option<YearMonth>, AppError> {
    raw.map(|s| {
        s.parse::<YearMonth>()
            .map_err(|_| AppError::InvalidStoredData(format!("invalid cycle: {s}")))
    })
    .transpose()
}

fn parse_req_ym(raw: Option<String>, field: &str) -> Result<YearMonth, AppError> {
    let s =
        raw.ok_or_else(|| AppError::InvalidStoredData(format!("missing required field: {field}")))?;
    s.parse::<YearMonth>()
        .map_err(|_| AppError::InvalidStoredData(format!("invalid cycle in {field}: {s}")))
}
