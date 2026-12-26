use engine::database::Connection;
use std::{fs::OpenOptions, path::Path};
pub fn export(db: &Connection, id: i64, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("csv"))
    {
        return Err("Choose a .csv file".into());
    }
    let mut q=db.prepare("SELECT path,bytes,allocated,category,owner,kind,part,ext,modified,reason,confidence FROM entries WHERE scan=?1 AND dir=0")?;
    let out = OpenOptions::new().create_new(true).write(true).open(path)?;
    let mut w = csv::Writer::from_writer(out);
    w.write_record(q.column_names())?;
    let mut rows = q.query([id])?;
    while let Some(row) = rows.next()? {
        for i in 0..11 {
            let val = match row.get_ref(i)? {
                engine::database::ValueRef::Integer(n) => n.to_string(),
                _ => {
                    let mut s = row.get::<_, Option<String>>(i)?.unwrap_or_default();
                    if s.trim_start().starts_with(['=', '+', '-', '@']) {
                        s.insert(0, '\'');
                    }
                    s
                }
            };
            w.write_field(val)?;
        }
        w.write_record(None::<&[u8]>)?;
    }
    w.flush()?;
    Ok(())
}
