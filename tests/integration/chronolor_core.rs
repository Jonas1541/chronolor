use chronolor::db::Database;
use chronolor::error::AppError;
use chronolor::scores::{self, DayScore, MonthGrid, TileRect};
use chronolor::shared::{Category, PositiveCategory, ScoreCount};
use chronolor::tasks::{
    self, DayOfMonth, NewTask, TaskSchedule, TaskTitle, YearMonth, pending_markers_for_month,
    pending_markers_for_year,
};
use jiff::civil::Date;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn month_grid_and_quadrant_geometry_work() -> TestResult {
    let jan_2027 = MonthGrid::new(2027, 1)?;
    assert_eq!(jan_2027.leading_empty_cells, 5);
    assert_eq!(jan_2027.days.len(), 31);
    assert_eq!(MonthGrid::new(2027, 2)?.days.len(), 28);
    assert_eq!(MonthGrid::new(2028, 2)?.days.len(), 29);

    let mut score = DayScore::default();
    assert!(score.tile_rects().is_empty());

    score.increment(Category::Physical);
    assert_eq!(
        score.tile_rects(),
        vec![TileRect::new(Category::Physical, 0.0, 0.0, 1.0, 1.0)]
    );

    score.increment(Category::SevereBad);
    assert_eq!(
        score.tile_rects(),
        vec![
            TileRect::new(Category::Physical, 0.0, 0.0, 0.5, 1.0),
            TileRect::new(Category::SevereBad, 0.5, 0.0, 0.5, 1.0),
        ]
    );

    score.increment(Category::Intellectual);
    assert_eq!(
        score.tile_rects(),
        vec![
            TileRect::new(Category::Physical, 0.0, 0.0, 0.5, 0.5),
            TileRect::new(Category::Intellectual, 0.5, 0.0, 0.5, 0.5),
            TileRect::new(Category::SevereBad, 0.0, 0.5, 1.0, 0.5),
        ]
    );

    score.increment(Category::MildBad);
    assert_eq!(
        score.tile_rects(),
        vec![
            TileRect::new(Category::Physical, 0.0, 0.0, 0.5, 0.5),
            TileRect::new(Category::Intellectual, 0.5, 0.0, 0.5, 0.5),
            TileRect::new(Category::MildBad, 0.0, 0.5, 0.5, 0.5),
            TileRect::new(Category::SevereBad, 0.5, 0.5, 0.5, 0.5),
        ]
    );

    Ok(())
}

#[test]
fn overdue_monthly_task_awards_point_on_completion_day_and_clears_past_marker() -> TestResult {
    let mut db = Database::open_in_memory()?;

    let bill = tasks::create(
        &db,
        NewTask::Monthly {
            title: TaskTitle::try_from("Pay internet bill")?,
            reward: PositiveCategory::Intellectual,
            day_of_month: Some(DayOfMonth::try_from(31_u8)?),
            start_cycle: YearMonth::new(2027, 1)?,
        },
    )?;

    let feb_05 = Date::new(2027, 2, 5)?;
    assert!(bill.is_overdue(feb_05));

    let list_before = tasks::list_all(&db)?;
    let markers_2027 = pending_markers_for_year(&list_before, 2027)?;
    assert!(markers_2027.contains_key(&Date::new(2027, 1, 31)?));
    assert!(markers_2027.contains_key(&Date::new(2027, 2, 28)?));

    let markers_2028 = pending_markers_for_year(&list_before, 2028)?;
    assert!(markers_2028.contains_key(&Date::new(2028, 2, 29)?));

    let receipt = tasks::complete(&mut db, bill.id, feb_05)?;
    assert_eq!(
        scores::get_day(&db, feb_05)?.get(Category::Intellectual),
        ScoreCount::new(1)
    );
    assert!(scores::get_day(&db, Date::new(2027, 1, 31)?)?.is_empty());

    let list_after = tasks::list_all(&db)?;
    assert!(!list_after[0].is_overdue(feb_05));
    assert!(pending_markers_for_month(&list_after, 2027, 1)?.is_empty());
    assert!(
        pending_markers_for_month(&list_after, 2027, 2)?.contains_key(&Date::new(2027, 2, 28)?)
    );

    tasks::undo_completion(&mut db, receipt.completion_id)?;
    assert!(scores::get_day(&db, feb_05)?.is_empty());

    let list_reverted = tasks::list_all(&db)?;
    assert_eq!(
        list_reverted[0].schedule,
        TaskSchedule::Monthly {
            day_of_month: Some(DayOfMonth::try_from(31_u8)?),
            start_cycle: YearMonth::new(2027, 1)?,
            next_due_cycle: YearMonth::new(2027, 1)?,
        }
    );

    Ok(())
}

#[test]
fn one_time_task_hides_marker_when_completed_and_prevents_double_completion() -> TestResult {
    let mut db = Database::open_in_memory()?;

    let due = Date::new(2027, 3, 20)?;
    let done_day = Date::new(2027, 3, 18)?;

    let task = tasks::create(
        &db,
        NewTask::OneTime {
            title: TaskTitle::try_from("5km run")?,
            reward: PositiveCategory::Physical,
            deadline: Some(due),
        },
    )?;

    assert!(pending_markers_for_month(&tasks::list_all(&db)?, 2027, 3)?.contains_key(&due));

    let receipt = tasks::complete(&mut db, task.id, done_day)?;
    assert_eq!(
        scores::get_day(&db, done_day)?.get(Category::Physical),
        ScoreCount::new(1)
    );
    assert!(pending_markers_for_month(&tasks::list_all(&db)?, 2027, 3)?.is_empty());
    assert!(tasks::complete(&mut db, task.id, done_day).is_err());

    tasks::undo_completion(&mut db, receipt.completion_id)?;
    assert!(scores::get_day(&db, done_day)?.is_empty());
    assert!(pending_markers_for_month(&tasks::list_all(&db)?, 2027, 3)?.contains_key(&due));

    Ok(())
}

#[test]
fn monthly_completed_shows_only_latest_cycle_and_unwinds_on_undo() -> TestResult {
    let mut db = Database::open_in_memory()?;
    let today = Date::new(2027, 1, 10)?;

    let bill = tasks::create(
        &db,
        NewTask::Monthly {
            title: TaskTitle::try_from("Pay rent")?,
            reward: PositiveCategory::Intellectual,
            day_of_month: Some(DayOfMonth::try_from(10_u8)?),
            start_cycle: YearMonth::new(2027, 1)?,
        },
    )?;

    let jan = tasks::complete(&mut db, bill.id, today)?;
    let feb = tasks::complete(&mut db, bill.id, today)?;
    let mar = tasks::complete(&mut db, bill.id, today)?;

    // Only March is visible in Completed
    let visible = tasks::list_completions(&db)?;
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].id, mar.completion_id);
    assert_eq!(visible[0].cycle, Some(YearMonth::new(2027, 3)?));

    // Out-of-order undo (e.g. from an older toast) is still rejected
    assert!(matches!(
        tasks::undo_completion(&mut db, jan.completion_id),
        Err(AppError::OutOfOrderUndo)
    ));

    // Deleting March hides it without resurfacing Feb or Jan
    let deleted_mar = tasks::delete_completed_entry(&mut db, mar.completion_id)?;
    assert!(tasks::list_completions(&db)?.is_empty());

    // Restoring March via toast undo brings it back intact
    tasks::restore_deleted(&mut db, &deleted_mar)?;
    assert_eq!(tasks::list_completions(&db)?[0].id, mar.completion_id);

    // Undoing unwinds Mar -> Feb -> Jan -> empty
    tasks::undo_completion(&mut db, mar.completion_id)?;
    assert_eq!(tasks::list_completions(&db)?[0].id, feb.completion_id);

    tasks::undo_completion(&mut db, feb.completion_id)?;
    assert_eq!(tasks::list_completions(&db)?[0].id, jan.completion_id);

    tasks::undo_completion(&mut db, jan.completion_id)?;
    assert!(tasks::list_completions(&db)?.is_empty());
    assert!(scores::get_day(&db, today)?.is_empty());

    Ok(())
}

#[test]
fn deleting_active_or_completed_tasks_can_be_undone_with_history() -> TestResult {
    let mut db = Database::open_in_memory()?;
    let today = Date::new(2027, 2, 1)?;

    // Active monthly task with completion history
    let monthly = tasks::create(
        &db,
        NewTask::Monthly {
            title: TaskTitle::try_from("Pay electricity")?,
            reward: PositiveCategory::Intellectual,
            day_of_month: Some(DayOfMonth::try_from(15_u8)?),
            start_cycle: YearMonth::new(2027, 1)?,
        },
    )?;
    let jan = tasks::complete(&mut db, monthly.id, today)?;

    let deleted_monthly = tasks::delete(&mut db, monthly.id)?;
    assert!(tasks::list_all(&db)?.is_empty());
    assert!(tasks::list_completions(&db)?.is_empty());

    tasks::restore_deleted(&mut db, &deleted_monthly)?;
    assert_eq!(tasks::list_all(&db)?.len(), 1);
    assert_eq!(tasks::list_completions(&db)?[0].id, jan.completion_id);

    // Completed one-time task deleted from Completed list
    let one_time = tasks::create(
        &db,
        NewTask::OneTime {
            title: TaskTitle::try_from("Finish benchmark")?,
            reward: PositiveCategory::Intellectual,
            deadline: None,
        },
    )?;
    let done = tasks::complete(&mut db, one_time.id, today)?;

    let deleted_done = tasks::delete_completed_entry(&mut db, done.completion_id)?;
    assert_eq!(tasks::list_all(&db)?.len(), 1);

    tasks::restore_deleted(&mut db, &deleted_done)?;
    assert_eq!(tasks::list_all(&db)?.len(), 2);
    assert_eq!(tasks::list_completions(&db)?.len(), 2);

    Ok(())
}
