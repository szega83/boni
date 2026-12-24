//! Batch naming patterns, destination conflicts and overwrite planning.

use super::*;

pub(crate) fn expand_name(pat: &str, stem: &str, dir: &str, n: u64) -> String {
    let mut chars = pat.chars().peekable();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '$' => {
                let replacement = match chars.peek() {
                    Some('N' | 'F') => stem,
                    Some('D') => dir,
                    _ => {
                        out.push(ch);
                        continue;
                    }
                };
                chars.next();
                out.push_str(replacement);
            }
            '#' => {
                let mut width = 1;
                while chars.next_if_eq(&'#').is_some() {
                    width += 1;
                }
                out.push_str(&format!("{n:0width$}"));
            }
            ch => out.push(ch),
        }
    }
    out
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

pub(super) fn dest_for(o: &Opts, i: usize, src: &Path) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext_old = src
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir_name = src
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let counter = o.start as u64 + i as u64 * o.incr as u64;
    let mut name = if o.work == Work::Convert {
        stem
    } else {
        expand_name(&o.pattern, &stem, &dir_name, counter)
    };
    if o.work != Work::Convert {
        for (s, r) in &o.search {
            if !s.is_empty() {
                name = name.replace(s.as_str(), r);
            }
        }
    }
    let name = sanitize(&name);
    let ext = if o.work == Work::Rename {
        ext_old
    } else {
        o.ext.clone()
    };
    let dir = if o.work == Work::Rename && o.ren_mode == RenMode::InPlace {
        src.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    } else {
        o.outdir.clone()
    };
    if ext.is_empty() {
        dir.join(name)
    } else {
        dir.join(format!("{name}.{ext}"))
    }
}

/// Chooses the destination of every job entry before any work starts, in input order, so that the result does not
/// depend on which worker is quicker. Besides files that exist on disk, a destination must not be one that an earlier
/// entry already claimed, and (when overwriting) not another file that is still waiting in the list.
pub(super) fn plan_destinations(o: &Opts) -> Vec<Result<PathBuf, String>> {
    use std::collections::HashSet;
    let queued: HashSet<PathBuf> = o.files.iter().map(|f| fileops::identity(f)).collect();
    let mut claimed: HashSet<PathBuf> = HashSet::new();
    let mut plan = Vec::with_capacity(o.files.len());
    for (i, src) in o.files.iter().enumerate() {
        let wanted = dest_for(o, i, src);
        let src_id = fileops::identity(src);
        // renaming a file to its own name changes nothing (and must not be numbered as a collision)
        if o.work == Work::Rename && fileops::identity(&wanted) == src_id {
            plan.push(Ok(wanted));
            continue;
        }
        let taken = |p: &Path| {
            let id = fileops::identity(p);
            claimed.contains(&id) || fileops::occupied(p) || (queued.contains(&id) && id != src_id)
        };
        let chosen = if !taken(&wanted) {
            Ok(wanted)
        } else {
            let id = fileops::identity(&wanted);
            match o.conflict {
                Conflict::Error => Err(format!("\"{}\" already exists", wanted.display())),
                // writing over a file that is waiting in the list, or over one that this job wrote a moment ago, loses data
                Conflict::Overwrite if queued.contains(&id) && id != src_id => Err(format!(
                    "\"{}\" is another file of this job and would be overwritten",
                    wanted.display()
                )),
                Conflict::Overwrite if claimed.contains(&id) => Err(format!(
                    "\"{}\" is already the destination of another file of this job",
                    wanted.display()
                )),
                Conflict::Overwrite => Ok(wanted),
                Conflict::Duplicate => numbered(&wanted, |p| !taken(p)),
            }
        };
        if let Ok(p) = &chosen {
            claimed.insert(fileops::identity(p));
        }
        plan.push(chosen);
    }
    plan
}

/// "name (1).ext", "name (2).ext", ... - the first one `free` accepts.
fn numbered(dest: &Path, free: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = dest.extension().map(|s| s.to_string_lossy().to_string());
    for n in 1..10000 {
        let name = match &ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let p = dest.with_file_name(name);
        if free(&p) {
            return Ok(p);
        }
    }
    Err("no free duplicate name".into())
}
