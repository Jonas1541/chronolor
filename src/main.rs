fn main() -> anyhow::Result<()> {
    let today = jiff::ZonedDateTime::now().date();
    println!("Chronolor core ready — local date: {today}");
    Ok(())
}
