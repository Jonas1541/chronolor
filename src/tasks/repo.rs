use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use super::domain::{DayOfMonth, NewTask, Task, TaskId, TaskSchedule, TaskTitle, YearMonth};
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
) -> Result<i64, AppError> {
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
    Ok(conn.last_insert_rowid())
}

pub(super) fn delete_completion(conn: &Connection, completion_id: i64) -> Result<bool, AppError> {
    let rows = conn.execute(
        "DELETE FROM task_completions WHERE id = ?1",
        params![completion_id],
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

fn parse_opt_date(raw: Option<String>) -> Result<Option<Date>, AppError> {
    raw.map(|s| {
        s.parse::<Date>()
            .map_err(|_| AppError::InvalidStoredData(format!("invalid date: {s}")))
    })
    .transpose()
}

fn parse_req_ym(raw: Option<String>, field: &str) -> Result<YearMonth, AppError> {
    let s =
        raw.ok_or_else(|| AppError::InvalidStoredData(format!("missing required field: {field}")))?;
    s.parse::<YearMonth>()
        .map_err(|_| AppError::InvalidStoredData(format!("invalid cycle in {field}: {s}")))
}
