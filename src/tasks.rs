mod domain;
mod repo;

use jiff::civil::Date;

use crate::db::Database;
use crate::error::AppError;
use crate::scores;
use crate::shared::Category;

pub use domain::{
    CalendarMarker, CompletionReceipt, DayOfMonth, NewTask, Task, TaskId, TaskSchedule, TaskTitle,
    YearMonth, pending_markers_for_month, pending_markers_for_year,
};

pub fn create(db: &Database, new_task: NewTask) -> Result<Task, AppError> {
    repo::insert(db.conn(), new_task)
}

pub fn list_all(db: &Database) -> Result<Vec<Task>, AppError> {
    repo::list_all(db.conn())
}

pub fn delete(db: &Database, id: TaskId) -> Result<(), AppError> {
    repo::delete(db.conn(), id)
}

/// Completes a task and awards +1 to `completed_on` within a single atomic transaction.
pub fn complete(
    db: &mut Database,
    id: TaskId,
    completed_on: Date,
) -> Result<CompletionReceipt, AppError> {
    let tx = db.conn_mut().transaction()?;

    let task = repo::find_by_id(&tx, id)?.ok_or_else(|| AppError::TaskNotFound(id.get()))?;

    let completed_cycle = match task.schedule {
        TaskSchedule::OneTime {
            completed_on: Some(_),
            ..
        } => return Err(AppError::TaskAlreadyCompleted(id.get())),
        TaskSchedule::OneTime {
            completed_on: None, ..
        } => {
            repo::mark_one_time_completed(&tx, id, completed_on)?;
            None
        }
        TaskSchedule::Monthly { next_due_cycle, .. } => {
            let next = next_due_cycle.next()?;
            repo::set_next_due_cycle(&tx, id, next)?;
            Some(next_due_cycle)
        }
    };

    let completion_id =
        repo::insert_completion(&tx, id, completed_on, completed_cycle, task.reward)?;
    scores::increment_in_tx(&tx, completed_on, Category::from(task.reward))?;

    tx.commit()?;

    Ok(CompletionReceipt {
        completion_id,
        task_id: id,
        completed_on,
        completed_cycle,
        reward: task.reward,
    })
}

/// Reverts a single task completion (for toast undo), decrementing the score
/// on the original completion date and restoring the previous task state.
pub fn undo_completion(db: &mut Database, receipt: &CompletionReceipt) -> Result<(), AppError> {
    let tx = db.conn_mut().transaction()?;

    let deleted = repo::delete_completion(&tx, receipt.completion_id)?;
    if !deleted {
        return Err(AppError::CompletionNotFound(receipt.completion_id));
    }

    match receipt.completed_cycle {
        Some(prev_cycle) => repo::set_next_due_cycle(&tx, receipt.task_id, prev_cycle)?,
        None => repo::clear_one_time_completion(&tx, receipt.task_id)?,
    }

    scores::decrement_in_tx(&tx, receipt.completed_on, Category::from(receipt.reward))?;

    tx.commit()?;
    Ok(())
}
