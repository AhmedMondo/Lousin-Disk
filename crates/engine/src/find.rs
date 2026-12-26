//! One replaceable in-memory index. Keep parent paths once, never hash or open file contents.
use crate::{
    classify::{key, under},
    scan::SKIP,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
    time::Instant,
};
#[derive(Default)]
pub struct Index {
    parents: Vec<PathBuf>,
    names: String,
    folded: String,
    items: Vec<Item>,
    errors: usize,
    elapsed: u128,
    root: String,
}
struct Item {
    parent: u32,
    start: u32,
    fold: u32,
    dir: bool,
}
impl Index {
    pub fn stats(&self) -> Value {
        json!({"count":self.items.len(),"errors":self.errors,"elapsed":self.elapsed,"root":self.root})
    }
    pub fn path(&self, i: usize) -> Option<PathBuf> {
        let item = self.items.get(i)?;
        let end = self
            .items
            .get(i + 1)
            .map_or(self.names.len(), |x| x.start as usize);
        Some(self.parents[item.parent as usize].join(&self.names[item.start as usize..end]))
    }
    pub fn search(&self, query: &str) -> Value {
        let start = Instant::now();
        let q = query.trim().to_lowercase();
        let mut rows = vec![];
        let mut more = false;
        if !q.is_empty() {
            for (i, it) in self.items.iter().enumerate() {
                let end = self
                    .items
                    .get(i + 1)
                    .map_or(self.folded.len(), |x| x.fold as usize);
                if self.folded[it.fold as usize..end].contains(&q) {
                    if rows.len() == 100 {
                        more = true;
                        break;
                    }
                    rows.push(json!({"id":i,"path":self.path(i),"dir":it.dir}));
                }
            }
        }
        json!({"rows":rows,"ms":start.elapsed().as_secs_f64()*1000.0,"more":more})
    }
}
pub fn build(
    root: &Path,
    settings: &Value,
    control: &AtomicU8,
    progress: impl Fn(usize),
) -> Result<Index, String> {
    let excluded: Vec<_> = settings["exclusions"]
        .as_str()
        .unwrap_or("")
        .lines()
        .map(|v| key(v.trim()))
        .filter(|v| !v.is_empty())
        .collect();
    let blocked = |p: &Path| {
        let s = key(&p.to_string_lossy());
        excluded.iter().any(|e| under(&s, e))
    };
    if !root.is_absolute() || blocked(root) {
        return Err("Select an included folder".into());
    }
    let mask = SKIP
        | if settings["hidden"] == false { 2 } else { 0 }
        | if settings["system"] == false { 4 } else { 0 };
    let threads = if settings["low"] == true {
        1
    } else {
        settings["threads"].as_u64().unwrap_or(4).clamp(1, 16) as usize
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let mut index = Index {
        root: root.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let mut todo = vec![root.to_path_buf()];
    let start = Instant::now();
    let mut last = start;
    let mut budget = 256usize << 20;
    while !todo.is_empty() {
        if control.load(Ordering::Relaxed) != 0 {
            return Err("Cancelled".into());
        }
        let dirs = todo.split_off(todo.len().saturating_sub(threads * 4));
        let batches = pool.install(|| {
            dirs.into_par_iter()
                .map(|path| {
                    let mut errors = 0;
                    let mut children = Vec::new();
                    let safe = path
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_dir() && m.file_attributes() & SKIP == 0);
                    if let Some(iter) = safe.then(|| fs::read_dir(&path).ok()).flatten() {
                        for f in iter {
                            if control.load(Ordering::Relaxed) != 0 {
                                break;
                            }
                            let Ok(f) = f else {
                                errors += 1;
                                continue;
                            };
                            let Ok(m) = f.metadata() else {
                                errors += 1;
                                continue;
                            };
                            if m.file_attributes() & mask != 0 {
                                errors += usize::from(m.file_attributes() & SKIP != 0);
                                continue;
                            }
                            if !excluded.is_empty() && blocked(&f.path()) {
                                continue;
                            }
                            if let Ok(name) = f.file_name().into_string() {
                                children.push((name, m.is_dir()))
                            } else {
                                errors += 1
                            }
                        }
                    } else {
                        errors += 1
                    }
                    (path, children, errors)
                })
                .collect::<Vec<_>>()
        });
        for (parent, children, errors) in batches {
            index.errors += errors;
            let id = index.parents.len() as u32;
            for (name, dir) in children {
                let lower = name.to_lowercase();
                let cost = name.len()
                    + lower.len()
                    + size_of::<Item>()
                    + if dir {
                        parent.as_os_str().len() + name.len() + 32
                    } else {
                        0
                    };
                budget = budget
                    .checked_sub(cost)
                    .ok_or("Index too large. Choose a smaller folder.")?;
                if dir {
                    todo.push(parent.join(&name))
                }
                index.items.push(Item {
                    parent: id,
                    start: index.names.len() as u32,
                    fold: index.folded.len() as u32,
                    dir,
                });
                index.names.push_str(&name);
                index.folded.push_str(&lower);
            }
            index.parents.push(parent);
        }
        if last.elapsed().as_millis() > 180 {
            progress(index.items.len());
            last = Instant::now()
        }
    }
    index.elapsed = start.elapsed().as_millis();
    Ok(index)
}
#[test]
fn names_and_exclusions() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("Media")).unwrap();
    fs::write(dir.path().join("Media").join("فيلم.MP4"), []).unwrap();
    fs::write(dir.path().join("skip.mp4"), []).unwrap();
    let idx = build(
        dir.path(),
        &json!({"exclusions":dir.path().join("skip.mp4")}),
        &AtomicU8::new(0),
        |_| {},
    )
    .unwrap();
    assert_eq!(idx.search(".mp4")["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        idx.search("فيلم")["rows"][0]["path"],
        json!(dir.path().join("Media").join("فيلم.MP4"))
    );
    assert!(build(dir.path(), &json!({}), &AtomicU8::new(2), |_| {}).is_err());
}
