mod domain;
mod repo;

use jiff::civil::Date;

use crate::db::Database;
use crate::error::AppError;
use crate::scores;
use crate::shared::Category;

pub use domain::{
    CalendarMarker, CompletedEntry, CompletionId, CompletionReceipt, DayOfMonth, DeletedItem,
    DeletedTask, NewTask, StoredCompletion, Task, TaskId, TaskSchedule, TaskTitle, YearMonth,
    pending_markers_for_month, pending_markers_for_year,
};

pub fn create(db: &Database, new_task: NewTask) -> Result<Task, AppError> {
    repo::insert(db.conn(), new_task)
}

pub fn list_all(db: &Database) -> Result<Vec<Task>, AppError> {
    repo::list_all(db.conn())
}

pub fn list_completions(db: &Database) -> Result<Vec<CompletedEntry>, AppError> {
    repo::list_completions(db.conn())
}

/// Deletes a task (and its completion history) and returns a snapshot so the deletion can be undone.
pub fn delete(db: &mut Database, id: TaskId) -> Result<DeletedItem, AppError> {
    let tx = db.conn_mut().transaction()?;

    let task = repo::find_by_id(&tx, id)?.ok_or_else(|| AppError::TaskNotFound(id.get()))?;
    let completions = repo::list_completions_for_task(&tx, id)?;
    repo::delete(&tx, id)?;

    tx.commit()?;
    Ok(DeletedItem::Task(DeletedTask { task, completions }))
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

/// Reverts a task completion by ID, decrementing the score on the original completion date
/// and restoring the task's prior state. Enforces LIFO order for monthly task cycles.
pub fn undo_completion(db: &mut Database, id: CompletionId) -> Result<(), AppError> {
    let tx = db.conn_mut().transaction()?;

    let record = repo::find_completion_by_id(&tx, id)?
        .ok_or_else(|| AppError::CompletionNotFound(id.get()))?;

    let task = repo::find_by_id(&tx, record.task_id)?
        .ok_or_else(|| AppError::TaskNotFound(record.task_id.get()))?;

    match (task.schedule, record.cycle) {
        (
            TaskSchedule::OneTime {
                completed_on: Some(_),
                ..
            },
            None,
        ) => {
            repo::clear_one_time_completion(&tx, task.id)?;
        }
        (TaskSchedule::Monthly { next_due_cycle, .. }, Some(cycle)) => {
            let expected_prev = next_due_cycle.prev()?;
            if cycle != expected_prev {
                return Err(AppError::OutOfOrderUndo);
            }
            repo::set_next_due_cycle(&tx, task.id, expected_prev)?;
        }
        _ => {
            return Err(AppError::InvalidStoredData(
                "completion record does not match task schedule".to_owned(),
            ));
        }
    }

    repo::delete_completion(&tx, id)?;
    scores::decrement_in_tx(&tx, record.completed_on, Category::from(record.reward))?;

    tx.commit()?;
    Ok(())
}

/// Removes an item from the Completed list and returns a snapshot for toast undo:
/// - For a one-time task: deletes the task (keeping any earned day score).
/// - For a monthly cycle: removes only that month's completion record, keeping the recurring task active.
pub fn delete_completed_entry(
    db: &mut Database,
    id: CompletionId,
) -> Result<DeletedItem, AppError> {
    let tx = db.conn_mut().transaction()?;

    let record = repo::find_completion_by_id(&tx, id)?
        .ok_or_else(|| AppError::CompletionNotFound(id.get()))?;

    let deleted = if record.cycle.is_none() {
        let task = repo::find_by_id(&tx, record.task_id)?
            .ok_or_else(|| AppError::TaskNotFound(record.task_id.get()))?;
        let completions = repo::list_completions_for_task(&tx, record.task_id)?;
        repo::delete(&tx, record.task_id)?;
        DeletedItem::Task(DeletedTask { task, completions })
    } else {
        repo::delete_completion(&tx, id)?;
        DeletedItem::MonthlyCompletion(record)
    };

    tx.commit()?;
    Ok(deleted)
}

/// Restores a previously deleted task or monthly completion record from a toast undo action.
pub fn restore_deleted(db: &mut Database, item: &DeletedItem) -> Result<(), AppError> {
    let tx = db.conn_mut().transaction()?;

    match item {
        DeletedItem::Task(deleted) => {
            repo::restore_task(&tx, &deleted.task)?;
            for comp in &deleted.completions {
                repo::restore_completion(&tx, comp)?;
            }
        }
        DeletedItem::MonthlyCompletion(comp) => {
            if repo::find_by_id(&tx, comp.task_id)?.is_none() {
                return Err(AppError::TaskNotFound(comp.task_id.get()));
            }
            repo::restore_completion(&tx, comp)?;
        }
    }

    tx.commit()?;
    Ok(())
}
