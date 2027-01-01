use anyhow::Context;
use chronolor::db::Database;
use relm4::gtk::glib;

fn main() -> anyhow::Result<()> {
    let db_path = glib::user_data_dir().join("chronolor").join("chronolor.db");

    let db = Database::open(&db_path)
        .with_context(|| format!("failed to open database at {}", db_path.display()))?;

    chronolor::ui::run(db);
    Ok(())
}
