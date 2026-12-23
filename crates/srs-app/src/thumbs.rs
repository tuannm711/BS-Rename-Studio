//! Thumbnails for the rows on screen.
//!
//! Every frame says which files are visible. What is missing is decoded on two
//! background threads, newest request first; requests for rows that scrolled away
//! are dropped. At most [`CAPACITY`] textures are kept, least recently used out first.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use srs_core::model::FileEntry;
use srs_core::thumb::{self, Thumb};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::time::SystemTime;

pub const SIDE: u32 = 192;
const CAPACITY: usize = 256;
/// A 100-megapixel picture takes 300 MB while it is decoded, so not on all cores.
const WORKERS: usize = 2;

/// Changes when the file does, so a damaged picture is tried again once replaced.
type Stamp = (u64, Option<SystemTime>);
type Loader = fn(&Path) -> Result<Thumb, String>;

struct Request {
    id: u64,
    stamp: Stamp,
    path: PathBuf,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Request>,
    /// Being decoded, or decoded and not yet picked up.
    busy: HashSet<u64>,
    closed: bool,
}

struct Entry {
    stamp: Stamp,
    /// `None`: cannot be shown.
    texture: Option<TextureHandle>,
    used: u64,
}

pub struct Thumbs {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<(u64, Stamp, Result<Thumb, String>)>,
    cache: HashMap<u64, Entry>,
    wanted: Vec<Request>,
    frame: u64,
}

impl Thumbs {
    pub fn new(ctx: &Context) -> Thumbs {
        Thumbs::with_loader(ctx, |p| thumb::load(p, SIDE))
    }

    fn with_loader(ctx: &Context, load: Loader) -> Thumbs {
        let queue: Arc<(Mutex<Queue>, Condvar)> = Default::default();
        let (tx, done) = channel();
        for _ in 0..WORKERS {
            let (queue, tx, ctx) = (queue.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let next = {
                    let mut q = queue.0.lock().unwrap();
                    loop {
                        if q.closed {
                            return;
                        }
                        if let Some(r) = q.waiting.pop_front() {
                            q.busy.insert(r.id);
                            break r;
                        }
                        q = queue.1.wait(q).unwrap();
                    }
                };
                if tx.send((next.id, next.stamp, load(&next.path))).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Thumbs { queue, done, cache: HashMap::new(), wanted: Vec::new(), frame: 0 }
    }

    /// Call before drawing: takes in what was decoded since the last frame.
    pub fn begin(&mut self, ctx: &Context) {
        self.frame += 1;
        while let Ok((id, stamp, result)) = self.done.try_recv() {
            self.queue.0.lock().unwrap().busy.remove(&id);
            let texture = result.ok().map(|t| ctx.load_texture(format!("thumb-{id}"), ColorImage::from_rgba_unmultiplied([t.width, t.height], &t.rgba), TextureOptions::LINEAR));
            self.cache.insert(id, Entry { stamp, texture, used: self.frame });
        }
    }

    /// The thumbnail of a visible file, if it is ready; otherwise asks for it.
    pub fn get(&mut self, f: &FileEntry) -> Option<TextureHandle> {
        if f.is_dir || !thumb::supported(&f.path.extension()?.to_str()?.to_ascii_lowercase()) {
            return None;
        }
        let stamp = (f.size, f.modified);
        if let Some(e) = self.cache.get_mut(&f.id) {
            e.used = self.frame;
            if e.stamp == stamp {
                return e.texture.clone();
            }
        }
        self.wanted.push(Request { id: f.id, stamp, path: f.path.clone() });
        None
    }

    /// Call after drawing: passes on the requests of this frame and frees old textures.
    pub fn end(&mut self) {
        let wanted = std::mem::take(&mut self.wanted);
        {
            let mut q = self.queue.0.lock().unwrap();
            let before: HashMap<u64, usize> = q.waiting.iter().enumerate().map(|(i, r)| (r.id, i + 1)).collect();
            let mut seen = HashSet::new();
            let mut next: Vec<Request> = wanted.into_iter().filter(|r| !q.busy.contains(&r.id) && seen.insert(r.id)).collect();
            // New ones first, then the rest in their old order.
            next.sort_by_key(|r| before.get(&r.id).copied().unwrap_or(0));
            q.waiting = next.into();
            if !q.waiting.is_empty() {
                self.queue.1.notify_all();
            }
        }
        let mut shown: Vec<(u64, u64)> = self.cache.iter().filter(|(_, e)| e.texture.is_some()).map(|(id, e)| (e.used, *id)).collect();
        if shown.len() > CAPACITY {
            shown.sort_unstable();
            for (_, id) in &shown[..shown.len() - CAPACITY] {
                self.cache.remove(id);
            }
        }
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        if let Ok(mut q) = self.queue.0.lock() {
            q.closed = true;
        }
        self.queue.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    static BAD: AtomicUsize = AtomicUsize::new(0);

    fn fake(p: &Path) -> Result<Thumb, String> {
        if p.to_string_lossy().contains("bad") {
            BAD.fetch_add(1, Ordering::SeqCst);
            return Err("damaged".into());
        }
        std::thread::sleep(Duration::from_millis(1));
        Ok(Thumb { width: 1, height: 1, rgba: vec![0; 4] })
    }

    fn file(id: u64, name: &str, size: u64) -> FileEntry {
        FileEntry::new(id, PathBuf::from("/x").join(name), PathBuf::from("/x"), false, size, None, None)
    }

    fn frame(t: &mut Thumbs, ctx: &Context, files: &[FileEntry]) -> usize {
        t.begin(ctx);
        let n = files.iter().filter(|f| t.get(f).is_some()).count();
        t.end();
        n
    }

    fn until(t: &mut Thumbs, ctx: &Context, files: &[FileEntry], n: usize) {
        for _ in 0..2000 {
            if frame(t, ctx, files) == n {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("never got {n}");
    }

    #[test]
    fn scrolling_through_20_000_files_keeps_little_and_shows_the_end_soon() {
        let ctx = Context::default();
        let mut t = Thumbs::with_loader(&ctx, fake);
        let files: Vec<FileEntry> = (0..20_000).map(|i| file(i, &format!("{i}.jpg"), 1)).collect();
        for top in (0..19_970).step_by(10) {
            frame(&mut t, &ctx, &files[top..top + 30]);
            assert!(t.queue.0.lock().unwrap().waiting.len() <= 30, "rows scrolled away are dropped");
            assert!(t.cache.len() <= CAPACITY);
        }
        until(&mut t, &ctx, &files[19_970..], 30);
        // slowly now, so that everything is loaded
        for top in (0..600).step_by(30) {
            until(&mut t, &ctx, &files[top..top + 30], 30);
        }
        assert_eq!(t.cache.len(), CAPACITY);
        assert_eq!(frame(&mut t, &ctx, &files[570..600]), 30, "the latest ones are still there");
    }

    #[test]
    fn a_damaged_file_is_tried_once_until_it_changes() {
        let ctx = Context::default();
        let mut t = Thumbs::with_loader(&ctx, fake);
        for tries in 1..=2 {
            // Ask until it was tried, however busy the computer is, then 30 times more.
            let f = file(1, "bad.png", tries as u64);
            let mut more = 0;
            for _ in 0..5000 {
                frame(&mut t, &ctx, std::slice::from_ref(&f));
                std::thread::sleep(Duration::from_millis(1));
                more += (BAD.load(Ordering::SeqCst) >= tries) as usize;
                if more > 30 {
                    break;
                }
            }
            assert_eq!(BAD.load(Ordering::SeqCst), tries);
        }
        until(&mut t, &ctx, &[file(1, "good.png", 3)], 1);
        frame(&mut t, &ctx, &[file(2, "a.txt", 1), file(3, "none", 1)]);
        assert!(t.queue.0.lock().unwrap().waiting.is_empty());
    }
}
