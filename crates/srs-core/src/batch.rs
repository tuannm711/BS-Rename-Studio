//! The last checks between a preview and its execution, shared by every front end.
//!
//! [`prepare`] drops what cannot be renamed right now, validates the rest again
//! against the disk as it is, captures file identities and builds the plan that
//! [`crate::exec::execute`] runs.

use crate::exec::{mtime_ns, ExecItem, ExecRequest};
use crate::fsops;
use crate::journal::RunKind;
use crate::plan::{self, Check, DiskView, Proposal};
use std::collections::HashMap;
use std::time::SystemTime;

/// id → (size, modified) from the scan, so a file edited after it was listed is
/// skipped instead of renamed.
pub type Snapshot = HashMap<u64, (u64, Option<SystemTime>)>;

/// What a run is called in History.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunLabels {
    pub label: String,
    pub workspace: String,
    pub rule_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub id: u64,
    pub name: String,
    /// Stable code for scripts: `FILE_LOCKED`, `READ_FAILED` or a code of [`plan::validate`].
    pub code: &'static str,
    pub vi: String,
    pub en: String,
}

pub struct PreparedBatch {
    pub request: ExecRequest,
    pub skipped: Vec<Skipped>,
}

/// `fresh_disk` returns a view that has read nothing yet; it is asked for a new one
/// each time something drops out.
pub fn prepare(proposals: Vec<Proposal>, snapshot: &Snapshot, labels: RunLabels, fresh_disk: &dyn Fn() -> Box<dyn DiskView>) -> PreparedBatch {
    let mut skipped = Vec::new();
    let mut cur = Vec::new();
    for p in proposals {
        if fsops::is_locked(&p.source) {
            skipped.push(Skipped {
                id: p.id,
                name: p.current_name(),
                code: "FILE_LOCKED",
                vi: "Đang bị ứng dụng khác mở/khoá — chưa đổi".into(),
                en: "Open/locked by another app — not renamed".into(),
            });
        } else {
            cur.push(p);
        }
    }
    let mut ids: HashMap<u64, fsops::FileIdentity> = HashMap::new();
    // Repeat while something drops out: losing one member can block a chain that
    // depended on it.
    let (valid, disk) = loop {
        let disk = fresh_disk();
        let before = cur.len();
        let checks = plan::validate(&cur, disk.as_ref());
        let mut next = Vec::new();
        for (p, c) in cur.into_iter().zip(checks) {
            match c {
                Check::Ok { .. } => match fsops::identity(&p.source) {
                    Ok(id) => {
                        ids.insert(p.id, id);
                        next.push(p);
                    }
                    Err(e) => {
                        let (vi, en) = fsops::explain(&e);
                        skipped.push(Skipped { id: p.id, name: p.current_name(), code: "READ_FAILED", vi, en });
                    }
                },
                Check::Unchanged => {}
                Check::Error { code, vi, en } => skipped.push(Skipped { id: p.id, name: p.current_name(), code, vi, en }),
            }
        }
        cur = next;
        if cur.len() == before {
            break (cur, disk);
        }
    };
    let items = valid
        .iter()
        .map(|p| {
            let (size, modified) = snapshot.get(&p.id).copied().unwrap_or((0, None));
            ExecItem {
                id: p.id,
                from: p.source.clone(),
                to: p.target(),
                identity: ids.get(&p.id).copied(),
                size: if p.is_dir { 0 } else { size },
                mtime_ns: if p.is_dir { None } else { mtime_ns(modified) },
            }
        })
        .collect();
    let tag = format!("{:04x}", SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_micros()).unwrap_or(7) & 0xffff);
    let plan = plan::build_plan(&valid, disk.as_ref(), &tag);
    PreparedBatch {
        request: ExecRequest { kind: RunKind::Rename, label: labels.label, workspace: labels.workspace, rule_summary: labels.rule_summary, source_run: None, items, plan },
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::RealDisk;
    use std::path::Path;

    fn prop(d: &Path, id: u64, from: &str, to: &str) -> Proposal {
        Proposal { id, source: d.join(from), new_name: to.into(), is_dir: false, dest_dir: None }
    }

    fn go(props: Vec<Proposal>) -> PreparedBatch {
        prepare(props, &Snapshot::new(), RunLabels::default(), &|| Box::new(RealDisk::new()))
    }

    #[test]
    fn a_missing_file_breaks_the_chain_that_needs_it() {
        // a → b → c, but b is gone and something else now sits at c.
        let d = tempfile::tempdir().unwrap();
        for n in ["a", "c", "x"] {
            std::fs::write(d.path().join(n), n).unwrap();
        }
        let r = go(vec![prop(d.path(), 1, "a", "c"), prop(d.path(), 2, "c", "gone/no"), prop(d.path(), 3, "x", "y"), prop(d.path(), 4, "lost", "z")]);
        let codes: HashMap<u64, &str> = r.skipped.iter().map(|s| (s.id, s.code)).collect();
        assert_eq!(codes[&1], "TARGET_EXISTS");
        assert_eq!(codes[&2], "NAME_INVALID_CHAR");
        assert_eq!(codes[&4], "SOURCE_MISSING");
        assert_eq!(r.request.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![3]);
        assert_eq!(r.request.plan.steps.len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_drops_out_and_blocks_its_chain() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tempfile::tempdir().unwrap();
        for n in ["a", "b", "x"] {
            std::fs::write(d.path().join(n), n).unwrap();
        }
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.path().join("b")).unwrap();
        let r = go(vec![prop(d.path(), 1, "a", "b"), prop(d.path(), 2, "b", "c"), prop(d.path(), 3, "x", "y")]);
        drop(hold);
        let codes: HashMap<u64, &str> = r.skipped.iter().map(|s| (s.id, s.code)).collect();
        assert_eq!(codes[&2], "FILE_LOCKED");
        assert_eq!(codes[&1], "TARGET_EXISTS");
        assert_eq!(r.request.items.len(), 1);
    }
}
