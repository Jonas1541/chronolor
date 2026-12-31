use chronolor::db::Database;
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

    // Monthly bill due on the 31st starting Jan 2027
    let bill = tasks::create(
        &db,
        NewTask::Monthly {
            title: TaskTitle::try_from("Pay internet bill")?,
            reward: PositiveCategory::Intellectual,
            day_of_month: Some(DayOfMonth::try_from(31_u8)?),
            start_cycle: YearMonth::new(2027, 1)?,
        },
    )?;

    // On Feb 5, 2027, the Jan 2027 cycle is still overdue
    let feb_05 = Date::new(2027, 2, 5)?;
    assert!(bill.is_overdue(feb_05));

    // In 2027, projects Jan 31 and Feb 28 (clamped); in 2028, projects Feb 29 (leap year)
    let list_before = tasks::list_all(&db)?;
    let markers_2027 = pending_markers_for_year(&list_before, 2027)?;
    assert!(markers_2027.contains_key(&Date::new(2027, 1, 31)?));
    assert!(markers_2027.contains_key(&Date::new(2027, 2, 28)?));

    let markers_2028 = pending_markers_for_year(&list_before, 2028)?;
    assert!(markers_2028.contains_key(&Date::new(2028, 2, 29)?));

    // Completing on Feb 5 awards the point to Feb 5 and advances the due cycle to Feb 2027
    let receipt = tasks::complete(&mut db, bill.id, feb_05)?;
    assert_eq!(
        scores::get_day(&db, feb_05)?.get(Category::Intellectual),
        ScoreCount::new(1)
    );
    assert!(scores::get_day(&db, Date::new(2027, 1, 31)?)?.is_empty());

    // Jan 2027 marker disappears; Feb 2027 remains visible and is no longer overdue
    let list_after = tasks::list_all(&db)?;
    assert!(!list_after[0].is_overdue(feb_05));
    assert!(pending_markers_for_month(&list_after, 2027, 1)?.is_empty());
    assert!(
        pending_markers_for_month(&list_after, 2027, 2)?.contains_key(&Date::new(2027, 2, 28)?)
    );

    // Undoing completion reverts the point on Feb 5 and restores the Jan 2027 due cycle
    tasks::undo_completion(&mut db, &receipt)?;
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

    // Second completion fails instead of awarding duplicate points
    assert!(tasks::complete(&mut db, task.id, done_day).is_err());

    // Undo restores the marker and clears the day's score
    tasks::undo_completion(&mut db, &receipt)?;
    assert!(scores::get_day(&db, done_day)?.is_empty());
    assert!(pending_markers_for_month(&tasks::list_all(&db)?, 2027, 3)?.contains_key(&due));

    Ok(())
}
