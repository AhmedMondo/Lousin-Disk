//! All SQL fragments constructed here use fixed identifiers and bound user values.
use rusqlite::{params_from_iter, types::Value as Param, Connection};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn tokens(input: &str) -> Result<Vec<String>, String> {
    if input.len() > 4096 {
        return Err("Search is limited to 4096 bytes".into());
    }
    let mut words = Vec::new();
    let mut buf = String::new();
    let mut quoted = false;
    for c in input.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if c.is_whitespace() && !quoted {
            if !buf.is_empty() {
                words.push(std::mem::take(&mut buf));
            }
        } else {
            buf.push(c);
        }
    }
    if quoted {
        return Err("Unclosed quote in search".into());
    }
    if !buf.is_empty() {
        words.push(buf);
    }
    if words.len() > 100 {
        return Err("Search is limited to 100 terms".into());
    }
    Ok(words)
}

fn bytes(s: &str) -> Result<i64, String> {
    let num = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = s[num.len()..].to_ascii_lowercase();
    let mul: u64 = match unit.as_str() {
        "" | "b" => 1,
        "kb" => 1000,
        "mb" => 1_000_000,
        "gb" => 1_000_000_000,
        "tb" => 1_000_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        "tib" => 1 << 40,
        _ => return Err(format!("Unknown size unit in {s}")),
    };
    let n = num
        .parse::<f64>()
        .map_err(|_| format!("Invalid size {s}"))?
        * mul as f64;
    if !(0.0..i64::MAX as f64).contains(&n) {
        return Err("Size out of range".into());
    }
    Ok(n as i64)
}

fn date(s: &str) -> Result<i64, String> {
    let parts = s
        .split('-')
        .map(|v| v.parse::<i64>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Expected YYYY-MM-DD")?;
    let [y, m, d] = parts[..] else {
        return Err("Expected YYYY-MM-DD".into());
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [
        31,
        28 + i64::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1970..=9999).contains(&y)
        || !(1..=12).contains(&m)
        || !(1..=days[m as usize - 1]).contains(&d)
    {
        return Err("Calendar date out of range".into());
    }
    let leaps = |n: i64| n / 4 - n / 100 + n / 400;
    Ok((365 * (y - 1970) + leaps(y - 1) - leaps(1969)
        + days[..m as usize - 1].iter().sum::<i64>()
        + d
        - 1)
        * 86400)
}

fn numeric(col: &str, s: &str, p: &mut Vec<Param>, now: i64) -> Result<String, String> {
    let is_date = matches!(col, "modified" | "created");
    let parse = |v: &str| if is_date { date(v) } else { bytes(v) };
    if let Some((lo, hi)) = s.split_once("..") {
        p.push(parse(lo)?.into());
        p.push((parse(hi)? + if is_date { 86399 } else { 0 }).into());
        return Ok(format!("{col} BETWEEN ? AND ?"));
    }
    let op = [">=", "<=", ">", "<", "="]
        .into_iter()
        .find(|o| s.starts_with(o))
        .unwrap_or("=");
    let value = s.strip_prefix(op).unwrap_or(s);
    if is_date {
        if let Some(v) = value.strip_suffix('d') {
            let n = v.parse::<u32>().map_err(|_| "Invalid age in days")?;
            p.push((now - i64::from(n) * 86400).into());
            let reverse = match op {
                ">" => "<",
                "<" => ">",
                ">=" => "<=",
                "<=" => ">=",
                _ => "=",
            };
            return Ok(format!("{col}>0 AND {col}{reverse}?"));
        }
        if op == "=" {
            let day = date(value)?;
            p.push(day.into());
            p.push((day + 86399).into());
            return Ok(format!("{col} BETWEEN ? AND ?"));
        }
    }
    p.push(parse(value)?.into());
    Ok(format!("{col}{op}?"))
}

fn glob(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    let contains = !s.contains(['*', '?']);
    if contains {
        out.push('%');
    }
    for c in s.chars() {
        match c {
            '*' => out.push('%'),
            '?' => out.push('_'),
            '%' | '_' | '!' => {
                out.push('!');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    if contains {
        out.push('%');
    }
    out
}

fn term(word: &str, p: &mut Vec<Param>, now: i64) -> Result<String, String> {
    let (field, v) = word.split_once(':').unwrap_or(("name", word));
    let key = field.to_ascii_lowercase();
    let sql = match key.as_str() {
        "size" => return numeric("bytes", v, p, now),
        "created" | "allocated" | "modified" => return numeric(&key, v, p, now),
        "ext" => {
            let mut qs = Vec::new();
            for ext in v.split(',') {
                if qs.len() >= 64 {
                    return Err("Maximum 64 extensions per term".into());
                }
                p.push(ext.trim_start_matches('.').to_lowercase().into());
                qs.push("?");
            }
            format!("ext COLLATE NOCASE IN ({})", qs.join(","))
        }
        "category" | "kind" | "part" | "owner" => {
            p.push(v.to_string().into());
            format!("{key}=? COLLATE NOCASE")
        }
        "drive" => {
            p.push(format!("{}:%", v.trim_end_matches(':')).into());
            "path LIKE ?".into()
        }
        "attr" => {
            let mask = match v.to_lowercase().as_str() {
                "readonly" => 1,
                "hidden" => 2,
                "system" => 4,
                "archive" => 32,
                "sparse" => 512,
                "compressed" => 2048,
                "encrypted" => 16384,
                _ => return Err("Unknown file attribute".into()),
            };
            format!("(attrs & {mask}) != 0")
        }
        "duplicate" => {
            let prefix = match v {
                "true" => "",
                "false" => "NOT ",
                _ => return Err("Expected duplicate:true or duplicate:false".into()),
            };
            format!("{prefix}EXISTS (SELECT 1 FROM dupes d WHERE d.scan=e.scan AND d.id=e.id)")
        }
        "regex" => {
            build_regex(v)?;
            p.push(v.to_string().into());
            "regexp(?,path)".into()
        }
        "path" | "exclude" => {
            p.push(glob(v).into());
            if key == "exclude" {
                "path NOT LIKE ? ESCAPE '!'".into()
            } else {
                "path LIKE ? ESCAPE '!'".into()
            }
        }
        _ => {
            p.push(glob(if key == "name" { v } else { word }).into());
            "name LIKE ? ESCAPE '!'".into()
        }
    };
    Ok(sql)
}

fn build_regex(s: &str) -> Result<regex::Regex, String> {
    regex::RegexBuilder::new(s)
        .size_limit(2_000_000)
        .dfa_size_limit(2_000_000)
        .build()
        .map_err(|e| e.to_string())
}

pub(crate) fn filters(db: &Connection, req: &Value) -> Result<(String, Vec<Param>), String> {
    use rusqlite::functions::FunctionFlags;
    db.create_scalar_function(
        "regexp",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let re = ctx.get_or_create_aux(0, |v| {
                build_regex(
                    v.as_str()
                        .map_err(|e| rusqlite::Error::UserFunctionError(e.into()))?,
                )
                .map_err(|e| rusqlite::Error::UserFunctionError(e.into()))
            })?;
            Ok(re.is_match(
                ctx.get_raw(1)
                    .as_str()
                    .map_err(|e| rusqlite::Error::UserFunctionError(e.into()))?,
            ))
        },
    )
    .map_err(|e| e.to_string())?;
    let mut pieces = vec!["1".to_string()];
    let mut p = Vec::new();
    for col in ["category", "kind", "part", "owner", "ext"] {
        if let Some(s) = req[col].as_str() {
            p.push(s.to_owned().into());
            pieces.push(format!("{col}=? COLLATE NOCASE"));
        }
    }
    if let Some(n) = req["parent"].as_i64() {
        p.push(n.into());
        pieces.push("parent=?".into());
    }
    for col in ["path", "exclude"] {
        if let Some(v) = req[col].as_str().filter(|v| !v.is_empty()) {
            let base = v.trim_end_matches('\\');
            p.push(base.to_string().into());
            p.push(format!("{}\\", base).into());
            let neg = if col == "exclude" { "NOT " } else { "" };
            pieces.push(format!(
                r"{neg}(path=? COLLATE NOCASE OR instr(lower(path),lower(?))=1)"
            ));
        }
    }
    if let Some(s) = req["hash"].as_str() {
        p.push(s.to_string().into());
        pieces.push("id IN (SELECT id FROM dupes d WHERE d.scan=e.scan AND d.hash=?)".into());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let mut expr = String::new();
    let mut needs_term = true;
    let mut neg = false;
    for token in tokens(req["q"].as_str().unwrap_or(""))? {
        match token.to_ascii_uppercase().as_str() {
            "NOT" => {
                neg = !neg;
            }
            op @ ("AND" | "OR") => {
                if needs_term || neg {
                    return Err("Missing term before operator".into());
                }
                expr.push_str(if op == "AND" { " AND " } else { " OR " });
                needs_term = true;
            }
            _ => {
                if !needs_term {
                    expr.push_str(" AND ");
                }
                if neg {
                    expr.push_str("NOT ");
                }
                expr.push('(');
                expr.push_str(&term(&token, &mut p, now)?);
                expr.push(')');
                needs_term = false;
                neg = false;
            }
        }
    }
    if neg || (needs_term && !expr.is_empty()) {
        return Err("Missing final search term".into());
    }
    if !expr.is_empty() {
        pieces.push(format!("({expr})"));
    }
    Ok((pieces.join(" AND "), p))
}

const CANDIDATE: &str = r"dir=0 AND (part IN ('Dependencies','Build','Cache','Temp','Logs','Downloads','Crash dumps','Recycle Bin','Previous Windows','Shader cache','Updates','Windows Update')
 OR category IN ('Temporary Files','Downloads') OR ext IN ('tmp','dmp','log')
 OR ((part='Installers' OR (kind IN ('Backups','Archives') AND bytes>=100000000)) AND modified>0 AND modified<unixepoch()-15552000)
 OR EXISTS(SELECT 1 FROM dupes d WHERE d.scan=e.scan AND d.id=e.id))";

const POTENTIAL: &str = r"dir=0 AND (attrs & 6)=0 AND category NOT IN ('System','Games','Databases','Documents','Cloud')
 AND ext IN ('tmp','temp','log','cache','etl') AND name NOT LIKE '.env%'
 AND part IN ('Cache','Temp','Logs') AND modified>0 AND modified<unixepoch()-2592000";

fn advice(r: &Value) -> (&'static str, &'static str) {
    let cat = r["category"].as_str().unwrap_or_default();
    let part = r["part"].as_str().unwrap_or_default();
    let kind = r["kind"].as_str().unwrap_or_default();
    let name = r["name"].as_str().unwrap_or_default().to_ascii_lowercase();
    let ext = r["ext"].as_str().unwrap_or_default();
    if name.starts_with(".env")
        || name.starts_with("id_")
        || name.contains("credentials")
        || matches!(ext, "pem" | "key" | "pfx" | "p12" | "kdbx" | "ppk" | "jks")
    {
        return (
            "Protected",
            "Possible configuration, credentials or private key. Preserve it securely.",
        );
    }
    if matches!(
        kind,
        "Source"
            | "Documents"
            | "Databases"
            | "Virtual Machines"
            | "Backups"
            | "Images"
            | "Videos"
            | "Audio"
    ) {
        return ("Protected","Personal files, source, backups and application data may be irreplaceable. Preserve them and verify backups.");
    }
    if matches!(
        cat,
        "System" | "Cloud" | "Games" | "Documents" | "Databases"
    ) || r["attrs"].as_i64().unwrap_or_default() & 6 != 0
    {
        return ("Protected","Use the owning application or Windows Storage settings. Changes may affect system stability, synced copies, saves or personal data.");
    }
    if matches!(part, "Git" | "Source") {
        return (
            "Protected",
            "Project files can contain uncommitted work, credentials or history. Preserve them.",
        );
    }
    match part {
        "Dependencies"=>("Review","Packages may be restored only with manifests, compatible tools and available sources. Check for local edits first."),
        "Build"=>("Review","Check version control and backups. Rebuilding needs source and the correct toolchain. This folder can contain unique assets."),
        "Cache"|"Temp" if matches!(ext,"tmp"|"cache"|"temp") && r["modified"].as_i64().is_some_and(|m|m>0&&m.saturating_add(2592000)<SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64)=>("Low","Older working data may regenerate. Close the application and confirm no offline or unsaved work is needed. Prefer its cache controls."),
        "Cache"|"Temp"=>("Review","Working files may still be in use or contain unsaved data. Prefer the application's own cleanup controls."),
        "Installers"=>("Review","Installer files may be needed for repair. Check the official download and license are available."),
        "Crash dumps"=>("Review","Memory dumps can contain sensitive data and may be needed for troubleshooting. Use Windows cleanup controls."),
        "Logs"=>("Review","Keep diagnostic data needed for investigation. Past logs cannot usually be regenerated."),
        "Downloads"=>("Review","Confirm a replacement is available. Downloads can be your only copy."),
        _ if r["hash"].as_str().is_some_and(|s|!s.is_empty())=>("Review","Content matched at verification time. Check both paths, keep a verified copy and consider applications relying on this path."),
        _=>("Review","Check the file and its backup. Size or age alone cannot establish that a file can be regenerated."),
    }
}

fn read_rows(
    db: &Connection,
    sql: &str,
    params: Vec<Param>,
    limit: usize,
) -> rusqlite::Result<Value> {
    let mut stmt = db.prepare(sql)?;
    let fields: Vec<_> = stmt.column_names().into_iter().map(str::to_owned).collect();
    let mut result = Vec::new();
    let mut rows = stmt.query(params_from_iter(params))?;
    while let Some(row) = rows.next()? {
        if result.len() == limit {
            return Ok(json!({"rows":result,"more":true}));
        }
        let mut out = json!({});
        for (i, name) in fields.iter().enumerate() {
            out[name] = match row.get_ref(i)? {
                rusqlite::types::ValueRef::Integer(n) => n.into(),
                rusqlite::types::ValueRef::Real(n) => json!(n),
                rusqlite::types::ValueRef::Text(v) => {
                    String::from_utf8_lossy(v).into_owned().into()
                }
                _ => Value::Null,
            };
        }
        if out.get("attrs").is_some() {
            let (risk, desc) = advice(&out);
            out["risk"] = risk.into();
            out["advice"] = desc.into();
        }
        result.push(out);
    }
    Ok(json!({"rows":result,"more":false}))
}

pub fn query(db: &Connection, req: &Value) -> Result<Value, String> {
    let scan = req["scan"].as_i64().ok_or("Missing scan")?;
    let view = req["view"].as_str().unwrap_or("files");
    let limit = req["limit"].as_u64().unwrap_or(100).clamp(1, 500) as usize;
    let offset = req["offset"].as_u64().unwrap_or(0).min(i64::MAX as u64);
    let page = format!("LIMIT {} OFFSET {offset}", limit + 1);
    if view == "errors" {
        return read_rows(
            db,
            &format!("SELECT path,message FROM errors WHERE scan=? ORDER BY rowid {page}"),
            vec![scan.into()],
            limit,
        )
        .map_err(|e| e.to_string());
    }
    if view == "summary" {
        return db.query_row(&format!("SELECT (SELECT coalesce(sum(coalesce(allocated,bytes)),0) FROM entries WHERE scan=?1 AND {POTENTIAL}),
            (SELECT coalesce(sum(savings),0) FROM (SELECT sum(coalesce(e.allocated,e.bytes))-max(coalesce(e.allocated,e.bytes)) savings FROM dupes d JOIN entries e USING(scan,id) WHERE d.scan=?1 GROUP BY hash))"),
            [scan],|r|Ok(json!({"rows":[],"more":false,"potential":r.get::<_,i64>(0)?,"duplicates":r.get::<_,i64>(1)?}))).map_err(|e|e.to_string());
    }
    let (cond, params) = filters(db, req)?;
    let dir = if req["asc"].as_bool().unwrap_or(false) {
        "ASC"
    } else {
        "DESC"
    };
    let diff = matches!(view, "changes" | "growth");
    let grouping = matches!(view, "groups" | "duplicates");
    let sort = match req["sort"].as_str().unwrap_or("") {
        "delta" if diff => "delta",
        "count" if grouping => "count",
        s @ ("allocated" | "name" | "modified" | "created" | "category" | "path" | "ext") => s,
        _ if diff => "delta",
        _ => "bytes",
    };
    let hash = "coalesce((SELECT hash FROM dupes d WHERE d.scan=e.scan AND d.id=e.id),'') AS hash";
    // Keep substring filtering on the narrow index. Fetch full metadata only for the visible page.
    if view == "all"
        && sort == "bytes"
        && cond.contains("name LIKE")
        && ![
            "category",
            "kind",
            "part",
            "owner",
            "ext",
            "path",
            "modified",
            "created",
            "allocated",
            "attrs",
            "dupes",
            "parent",
            "identity",
        ]
        .iter()
        .any(|field| cond.contains(field))
    {
        let sql=format!("WITH hits AS MATERIALIZED (SELECT id FROM entries AS e INDEXED BY search_names WHERE scan={scan} AND {cond} ORDER BY bytes {dir},id {dir} {page}) SELECT e.*,{hash} FROM hits CROSS JOIN entries e WHERE e.scan={scan} AND e.id=hits.id ORDER BY bytes {dir},e.id {dir}");
        return read_rows(db, &sql, params, limit).map_err(|e| e.to_string());
    }
    let sql=match view {
        "groups"=>{
            let group=match req["group"].as_str().unwrap_or("category"){
                s @ ("ext"|"kind"|"owner"|"part"|"category")=>s,
                _=>return Err("Unsupported group".into())
            };
            format!("SELECT {group} AS name,category,owner,kind,part,ext,path,id,reason,confidence,created,MAX(modified) AS modified,
                sum(bytes) AS bytes,CASE WHEN count(allocated)=count(*) THEN sum(allocated) END AS allocated,count(*) AS count
                FROM entries e WHERE scan={scan} AND dir=0 AND {cond} GROUP BY {group} ORDER BY {sort} {dir},name {page}")
        },
        "duplicates"=>format!("SELECT d.hash AS name,d.hash,category,path,ext,created,max(modified) AS modified,count(*) AS count,
            sum(coalesce(e.allocated,e.bytes))-max(coalesce(e.allocated,e.bytes)) AS bytes,sum(allocated) allocated
            FROM dupes d JOIN entries e USING(scan,id) WHERE e.scan={scan} AND {cond} GROUP BY d.hash HAVING count(*)>1 ORDER BY {sort} {dir},d.hash {page}"),
        "changes"|"growth"=>{
            let before=req["before"].as_i64().ok_or("Choose a baseline snapshot")?;
            let folder=i32::from(view=="growth");
            format!("SELECT e.*,{hash} FROM (
                SELECT a.*,a.bytes-coalesce(b.bytes,0) AS delta, CASE WHEN b.id IS NULL THEN 'Added' ELSE 'Modified' END AS change
                FROM entries a LEFT JOIN entries b ON b.scan={before} AND b.path=a.path AND b.dir=a.dir
                WHERE a.scan={scan} AND a.dir={folder} AND (b.id IS NULL OR a.bytes<>b.bytes OR a.modified<>b.modified OR a.allocated IS NOT b.allocated OR a.attrs<>b.attrs)
                UNION ALL
                SELECT b.*,-b.bytes AS delta,'Deleted' AS change FROM entries b
                WHERE b.scan={before} AND b.dir={folder} AND NOT EXISTS (SELECT 1 FROM entries a WHERE a.scan={scan} AND a.path=b.path AND a.dir=b.dir)
                ) e WHERE {cond} ORDER BY {sort} {dir},id {page}")
        },
        _=>{
            let selected=match view {
                "files"=>"dir=0","folders"=>"dir=1 AND parent<>0",
                "old"=>"dir=0 AND modified>0 AND modified<unixepoch()-31536000",
                "cleanup"=>CANDIDATE,
                "children" if !req["parent"].is_i64()=>"parent=1",
                "all"|"children"=>"1",
                _=>return Err(format!("Unknown view {view}"))
            };
            format!("SELECT e.*,{hash} FROM entries e WHERE scan={scan} AND {selected} AND {cond} ORDER BY {sort} {dir},id {dir} {page}")
        }
    };
    read_rows(db, &sql, params, limit).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_and_sizes() {
        assert_eq!(bytes("1GiB").unwrap(), 1 << 30);
        assert_eq!(bytes("1.5GB").unwrap(), 1_500_000_000);
        assert_eq!(date("1970-01-01").unwrap(), 0);
        assert_eq!(
            date("2000-03-01").unwrap() - date("2000-02-28").unwrap(),
            172800
        );
        assert!(date("2026-02-29").is_err());
    }

    #[test]
    fn indexed_views_and_predicates() {
        let db = Connection::open_in_memory().unwrap();
        crate::database::init(&db).unwrap();
        db.execute_batch(r"INSERT INTO scans(id) VALUES(1),(2);
            INSERT INTO entries(scan,id,parent,path,name,dir,bytes,allocated,modified,created,attrs,ext,category,part)
            VALUES(1,2,1,'D:\تجربة.tmp','تجربة.tmp',0,1024,2048,100,10,2,'tmp','Projects','Cache'),
                  (2,2,1,'D:\تجربة.tmp','تجربة.tmp',0,2048,2048,200,10,2,'tmp','Projects','Cache'),
                  (2,3,1,'D:\app.exe','app.exe',0,200,200,100,10,0,'exe','Programs','Other');").unwrap();
        for view in [
            "groups",
            "changes",
            "growth",
            "old",
            "cleanup",
            "summary",
            "all",
            "children",
            "errors",
            "files",
            "folders",
            "duplicates",
        ] {
            let v = query(&db, &json!({"scan":2,"view":view,"before":1})).unwrap();
            if view == "changes" {
                assert_eq!(v["rows"][0]["delta"], 1024);
            }
            if view == "summary" {
                assert_eq!(v["potential"], 0);
            }
        }
        for q in [
            r"drive:D ext:zip,tmp AND attr:hidden size:>1KiB",
            r"regex:تجربة\.tmp$",
            "name:تج* OR category:games",
            "NOT ext:exe modified:>180d",
            "category:projects",
            "size:1KiB..2KiB",
        ] {
            let v = query(&db, &json!({"scan":2,"q":q})).unwrap();
            assert_eq!(v["rows"].as_array().unwrap().len(), 1, "{q}");
            assert_eq!(v["rows"][0]["id"], 2);
        }
        for q in ["regex:[", "test AND", "size:>1x", "modified:2025-02-29"] {
            assert!(query(&db, &json!({"scan":2,"q":q})).is_err());
        }
        assert_eq!(
            query(&db, &json!({"scan":2,"limit":1})).unwrap()["more"],
            true
        );
        assert_eq!(
            query(&db, &json!({"scan":2,"q":"name:';DROP"})).unwrap()["rows"],
            json!([])
        );
    }
}
