//! รากไผ่'s scanner: a folder read into a tree of folders, each with its size, the space it takes
//! on the disk, its files and folders under it, and its newest change; read by many threads at
//! once, shown while it is read, stopped at any time.
//!
//! What it bears (the owner's "what if", 2026-12-06):
//! - millions of files: files are never kept one by one, only summed into their folder (one
//!   [`Node`] a folder, about 120 bytes); the hundred largest are kept by name ([`Tree::largest`]).
//! - a link that leads back (a junction to a parent, as D:\Project.NET\phai-studio to here):
//!   links and mount points are never followed, only shown ([`LINK`]).
//! - a folder it may not read: marked [`DENIED`] and counted, the rest goes on.
//! - paths past 260 letters, Thai names, odd letters: std reads them; ours are made `\\?\` long.
//! - files kept by the disk in less room, or more (compressed, sparse, cloud placeholders):
//!   asked of Windows one by one ([`allocated`]), all others rounded up to the disk's cluster.
//! - stopped half way: what was read stays, the folders not read yet are not [`READ`].
//! - a folder's work never grows as the square of anything: a folder read adds its sums to its
//!   parents, one step each (the tree's depth), under one short lock.
//!
//! Not yet (HANDOFF): NTFS's tiny files kept inside the file table (no cluster of their own),
//! Windows' hard links counted once, a spinning disk read by fewer threads.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The folder has been read.
pub const READ: u8 = 1;
/// The folder could not be read (no right to, gone while read).
pub const DENIED: u8 = 2;
/// A link or a mount point to somewhere else: shown, never followed.
pub const LINK: u8 = 4;
/// What a build leaves and makes again (Rust's `target` beside a Cargo.toml, `node_modules`
/// beside a package.json, .NET's `bin` and `obj` beside a project file): safe to clean.
pub const BUILD: u8 = 8;
/// Another disk mounted inside (Linux): not followed.
pub const OTHER_DISK: u8 = 16;

/// How many files are kept by name, the largest.
pub const LARGEST: usize = 100;

/// No parent: the root.
pub const NONE: u32 = u32::MAX;

/// A folder and what is under it (sums of everything below, `own_*` of its own files only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: Box<str>,
    pub parent: u32,
    pub children: Vec<u32>,
    /// The files' sizes under it.
    pub size: u64,
    /// The room they take on the disk.
    pub alloc: u64,
    pub files: u64,
    /// Folders under it (all depths).
    pub dirs: u64,
    pub own_files: u64,
    pub own_size: u64,
    pub own_alloc: u64,
    /// The newest change under it, seconds since 1970 (0: none known).
    pub modified: i64,
    pub flags: u8,
}

impl Node {
    pub fn is(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
    /// Its measure `m`.
    pub fn value(&self, m: Measure) -> u64 {
        match m {
            Measure::Size => self.size,
            Measure::Alloc => self.alloc,
            Measure::Files => self.files,
        }
    }
    /// Its own files' measure `m` (the "[n ไฟล์]" row under it).
    pub fn own_value(&self, m: Measure) -> u64 {
        match m {
            Measure::Size => self.own_size,
            Measure::Alloc => self.own_alloc,
            Measure::Files => self.own_files,
        }
    }
}

/// What the tree is sorted and shared by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Measure {
    Size,
    #[default]
    Alloc,
    Files,
}

/// The folders read so far.
#[derive(Debug, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
    /// The folder scanned (node 0 is it).
    pub root: PathBuf,
    /// The disk's cluster: a file takes whole clusters.
    pub cluster: u64,
    /// Folders that could not be read.
    pub errors: u64,
    /// The largest files seen, smallest on top: (size, path).
    pub largest: BinaryHeap<Reverse<(u64, String)>>,
    /// One more each time a folder is read (the window draws again when it moved).
    pub changes: u64,
    /// Files with more than one name, counted once (Linux: device, inode).
    seen: HashSet<(u64, u64)>,
}

impl Tree {
    /// A tree of the one folder `root`, not read yet.
    pub fn new(root: &Path) -> Tree {
        let name: Box<str> = root.to_string_lossy().into();
        Tree {
            nodes: vec![Node { name, parent: NONE, ..Node::default() }],
            root: root.to_path_buf(),
            cluster: cluster_of(root).max(1),
            ..Tree::default()
        }
    }

    /// Node `id`'s path on the disk.
    pub fn path(&self, id: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut at = id;
        while at != 0 && at != NONE {
            let n = &self.nodes[at as usize];
            names.push(&*n.name);
            at = n.parent;
        }
        let mut p = self.root.clone();
        for n in names.iter().rev() {
            p.push(n);
        }
        p
    }

    /// How deep node `id` is (the root: 0).
    pub fn depth(&self, id: u32) -> u16 {
        let mut d = 0;
        let mut at = self.nodes[id as usize].parent;
        while at != NONE {
            d += 1;
            at = self.nodes[at as usize].parent;
        }
        d
    }

    /// Node `id`'s folders, the largest by `m` first (ties by name).
    pub fn sorted_children(&self, id: u32, m: Measure) -> Vec<u32> {
        let mut v = self.nodes[id as usize].children.clone();
        v.sort_by(|a, b| {
            let (a, b) = (&self.nodes[*a as usize], &self.nodes[*b as usize]);
            b.value(m).cmp(&a.value(m)).then_with(|| a.name.cmp(&b.name))
        });
        v
    }

    /// The folders a build leaves, the largest first.
    pub fn build_folders(&self) -> Vec<u32> {
        let mut v: Vec<u32> = (0..self.nodes.len() as u32).filter(|&i| self.nodes[i as usize].is(BUILD)).collect();
        v.sort_by(|a, b| self.nodes[*b as usize].alloc.cmp(&self.nodes[*a as usize].alloc));
        v
    }

    /// The largest files, the largest first: (size, path).
    pub fn largest_files(&self) -> Vec<(u64, String)> {
        let mut v: Vec<(u64, String)> = self.largest.iter().map(|Reverse(x)| x.clone()).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        v
    }

    /// Folder `id` gone from the disk (deleted): its sums taken from every folder above it, it
    /// taken from its parent's folders and kept as an empty node no one points to (the ids of the
    /// others stay). The root is never taken away.
    pub fn take_away(&mut self, id: u32) {
        if id == 0 || id as usize >= self.nodes.len() {
            return;
        }
        let n = &self.nodes[id as usize];
        let (size, alloc, files, dirs, parent) = (n.size, n.alloc, n.files, n.dirs + 1, n.parent);
        if parent == NONE {
            return;
        }
        self.nodes[parent as usize].children.retain(|&c| c != id);
        let mut at = parent;
        while at != NONE {
            let n = &mut self.nodes[at as usize];
            n.size = n.size.saturating_sub(size);
            n.alloc = n.alloc.saturating_sub(alloc);
            n.files = n.files.saturating_sub(files);
            n.dirs = n.dirs.saturating_sub(dirs);
            at = n.parent;
        }
        let n = &mut self.nodes[id as usize];
        n.children.clear();
        (n.size, n.alloc, n.files, n.dirs) = (0, 0, 0, 0);
        n.parent = NONE;
        self.changes += 1;
    }

    /// Whether `id` is under `above` (or is it).
    pub fn is_under(&self, id: u32, above: u32) -> bool {
        let mut at = id;
        while at != NONE {
            if at == above {
                return true;
            }
            at = self.nodes[at as usize].parent;
        }
        false
    }

    /// Folder `id` read as `l`: its folders added (those to read returned with their names), its
    /// own files summed into it and every folder above it.
    fn merge(&mut self, id: u32, l: Listing) -> Vec<(u32, String)> {
        let mut next = Vec::new();
        let mut size = l.size;
        let mut alloc = l.alloc;
        let mut files = l.files;
        for (dev, ino, s, a) in l.linked {
            if self.seen.insert((dev, ino)) {
                size += s;
                alloc += a;
                files += 1;
            }
        }
        for (s, p) in l.big {
            self.largest.push(Reverse((s, p)));
            if self.largest.len() > LARGEST {
                self.largest.pop();
            }
        }
        let dirs = l.dirs.len() as u64;
        for (name, flags) in l.dirs {
            let cid = self.nodes.len() as u32;
            let follow = flags & (LINK | OTHER_DISK) == 0;
            let flags = if follow { flags } else { flags | READ };
            if follow {
                next.push((cid, name.clone()));
            }
            self.nodes.push(Node { name: name.into(), parent: id, flags, ..Node::default() });
            self.nodes[id as usize].children.push(cid);
        }
        let n = &mut self.nodes[id as usize];
        n.own_files = files;
        n.own_size = size;
        n.own_alloc = alloc;
        n.flags |= READ | if l.denied { DENIED } else { 0 };
        if l.denied {
            self.errors += 1;
        }
        let mut at = id;
        while at != NONE {
            let n = &mut self.nodes[at as usize];
            n.size += size;
            n.alloc += alloc;
            n.files += files;
            n.dirs += dirs;
            n.modified = n.modified.max(l.newest);
            at = n.parent;
        }
        self.changes += 1;
        next
    }
}

/// One folder as read: its folders (name, flags), its files' sums, the largest of them by path.
#[derive(Debug, Default)]
struct Listing {
    dirs: Vec<(String, u8)>,
    files: u64,
    size: u64,
    alloc: u64,
    newest: i64,
    denied: bool,
    big: Vec<(u64, String)>,
    /// Files with more than one name: (device, inode, size, room), counted once by the tree.
    linked: Vec<(u64, u64, u64, u64)>,
}

/// Seconds since 1970 of `t`.
fn secs(t: std::io::Result<SystemTime>) -> i64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// `size` rounded up to whole clusters.
pub fn round_up(size: u64, cluster: u64) -> u64 {
    if cluster <= 1 {
        size
    } else {
        size.div_ceil(cluster) * cluster
    }
}

/// Reads folder `dir`: `bigger` is the size a file must pass to be kept by name; `dev` the disk
/// the scan began on (Linux: other disks inside are not followed).
fn read(dir: &Path, cluster: u64, bigger: u64, dev: u64) -> Listing {
    let mut l = Listing::default();
    let Ok(rd) = std::fs::read_dir(dir) else {
        l.denied = true;
        return l;
    };
    let mut file_names: Vec<String> = Vec::new();
    for e in rd {
        let Ok(e) = e else {
            l.denied = true;
            continue;
        };
        let Ok(ft) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        if ft.is_symlink() {
            // a link (a junction, a mount point, a symbolic link): never followed, never summed
            if std::fs::metadata(e.path()).map(|m| m.is_dir()).unwrap_or(false) || is_dir_link(&e) {
                l.dirs.push((name, LINK));
            }
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        l.newest = l.newest.max(secs(m.modified()));
        if ft.is_dir() {
            let other = other_disk(&m, dev);
            l.dirs.push((name, if other { OTHER_DISK } else { 0 }));
            continue;
        }
        let size = m.len();
        let room = allocated(&e.path(), &m, cluster);
        if let Some((d, i)) = many_names(&m) {
            l.linked.push((d, i, size, room));
        } else {
            l.files += 1;
            l.size += size;
            l.alloc += room;
        }
        if size > bigger {
            l.big.push((size, e.path().to_string_lossy().into_owned()));
        }
        file_names.push(name);
    }
    // what a build leaves, known by the project file beside it
    let has = |f: &dyn Fn(&str) -> bool| file_names.iter().any(|n| f(n));
    let cargo = has(&|n| n == "Cargo.toml");
    let node = has(&|n| n == "package.json");
    let dotnet = has(&|n| [".csproj", ".vbproj", ".fsproj"].iter().any(|x| n.to_ascii_lowercase().ends_with(x)));
    for (name, flags) in &mut l.dirs {
        if *flags & LINK != 0 {
            continue;
        }
        let built = (cargo && name == "target") || (node && name == "node_modules") || (dotnet && (name == "bin" || name == "obj"));
        if built {
            *flags |= BUILD;
        }
    }
    l
}

#[cfg(windows)]
fn is_dir_link(e: &std::fs::DirEntry) -> bool {
    // a link whose target is gone is still a folder link when Windows made it as one
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(e.path()).map(|m| m.file_attributes() & 0x10 != 0).unwrap_or(false)
}
#[cfg(not(windows))]
fn is_dir_link(_: &std::fs::DirEntry) -> bool {
    false
}

#[cfg(unix)]
fn other_disk(m: &std::fs::Metadata, dev: u64) -> bool {
    use std::os::unix::fs::MetadataExt;
    dev != 0 && m.dev() != dev
}
#[cfg(not(unix))]
fn other_disk(_: &std::fs::Metadata, _: u64) -> bool {
    false
}

#[cfg(unix)]
fn many_names(m: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    (m.nlink() > 1).then(|| (m.dev(), m.ino()))
}
#[cfg(not(unix))]
fn many_names(_: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// The disk the scan of `root` begins on (Linux), 0 elsewhere.
fn disk_of(root: &Path) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(root).map(|m| m.dev()).unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = root;
        0
    }
}

#[cfg(windows)]
mod win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCompressedFileSizeW(name: *const u16, high: *mut u32) -> u32;
        pub fn GetVolumePathNameW(name: *const u16, out: *mut u16, len: u32) -> i32;
        pub fn GetDiskFreeSpaceW(root: *const u16, spc: *mut u32, bps: *mut u32, free: *mut u32, total: *mut u32) -> i32;
        pub fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        pub fn GetLogicalDrives() -> u32;
        pub fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, max_part: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> i32;
        pub fn GetTimeZoneInformation(tz: *mut u8) -> u32;
    }

    /// `p` as Windows wants it: wide, ended by 0, `\\?\` before a long absolute path.
    pub fn wide(p: &std::path::Path) -> Vec<u16> {
        let s = p.to_string_lossy();
        let s = if s.len() >= 248 && !s.starts_with(r"\\") && s.as_bytes().get(1) == Some(&b':') { format!(r"\\?\{s}") } else { s.into_owned() };
        s.encode_utf16().chain([0]).collect()
    }
}

/// The room file `path` takes on the disk: asked of Windows for files kept in less room or more
/// (compressed, sparse, offline, cloud placeholders), else its size in whole clusters; Linux's
/// blocks as they are.
pub fn allocated(path: &Path, m: &std::fs::Metadata, cluster: u64) -> u64 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // compressed, sparse, offline, recall on open, recall on data access
        const ODD: u32 = 0x800 | 0x200 | 0x1000 | 0x40000 | 0x400000;
        if m.file_attributes() & ODD != 0 {
            let w = win::wide(path);
            let mut high = 0u32;
            let low = unsafe { win::GetCompressedFileSizeW(w.as_ptr(), &mut high) };
            if !(low == u32::MAX && std::io::Error::last_os_error().raw_os_error().unwrap_or(0) != 0) {
                return round_up(((high as u64) << 32) | low as u64, cluster);
            }
        }
        round_up(m.len(), cluster)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = (path, cluster);
        m.blocks() * 512
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        round_up(m.len(), cluster)
    }
}

/// The cluster of the disk `path` is on (Windows), else 4096 (a file system block).
pub fn cluster_of(path: &Path) -> u64 {
    #[cfg(windows)]
    {
        let mut vol = [0u16; 1024];
        let w = win::wide(path);
        if unsafe { win::GetVolumePathNameW(w.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) } != 0 {
            let (mut spc, mut bps, mut f, mut t) = (0u32, 0u32, 0u32, 0u32);
            if unsafe { win::GetDiskFreeSpaceW(vol.as_ptr(), &mut spc, &mut bps, &mut f, &mut t) } != 0 && spc > 0 && bps > 0 {
                return spc as u64 * bps as u64;
            }
        }
        4096
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        4096
    }
}

/// The disk `path` is on: (free for this user, all), when known.
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        let w = win::wide(path);
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        (unsafe { win::GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) } != 0).then_some((avail, total))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// A disk of this machine: its root (`D:\`), its name (MONRAK-DATA) and file system (NTFS).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drive {
    pub root: PathBuf,
    pub label: String,
    pub fs: String,
}

/// This machine's disks (Windows: every drive letter; Linux: `/`).
pub fn drives() -> Vec<Drive> {
    #[cfg(windows)]
    {
        let mask = unsafe { win::GetLogicalDrives() };
        (0..26u8)
            .filter(|k| mask & (1 << k) != 0)
            .map(|k| {
                let root = PathBuf::from(format!("{}:\\", (b'A' + k) as char));
                let (mut name, mut fs) = ([0u16; 261], [0u16; 64]);
                let w = win::wide(&root);
                let (mut serial, mut max, mut flags) = (0u32, 0u32, 0u32);
                let ok = unsafe { win::GetVolumeInformationW(w.as_ptr(), name.as_mut_ptr(), name.len() as u32, &mut serial, &mut max, &mut flags, fs.as_mut_ptr(), fs.len() as u32) } != 0;
                let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
                Drive { root, label: if ok { text(&name) } else { String::new() }, fs: if ok { text(&fs) } else { String::new() } }
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![Drive { root: PathBuf::from("/"), ..Drive::default() }]
    }
}

/// This machine's clock's distance from UTC, in seconds (Windows: its time zone's bias, daylight
/// saving left out; elsewhere 0 until Phai OS says its zone).
pub fn utc_offset() -> i64 {
    #[cfg(windows)]
    {
        // TIME_ZONE_INFORMATION: Bias (minutes, UTC = local + bias) first, 172 bytes in all
        let mut tz = [0u8; 172];
        unsafe { win::GetTimeZoneInformation(tz.as_mut_ptr()) };
        let bias = i32::from_le_bytes([tz[0], tz[1], tz[2], tz[3]]);
        -(bias as i64) * 60
    }
    #[cfg(not(windows))]
    {
        0
    }
}

struct Work {
    dirs: Vec<(u32, PathBuf)>,
    busy: usize,
}

struct Shared {
    tree: Mutex<Tree>,
    work: Mutex<Work>,
    wake: Condvar,
    stop: AtomicBool,
    /// The size a file must pass to be among the largest (the smallest kept, once full).
    bigger: AtomicU64,
    ended: Mutex<Option<Duration>>,
}

/// A scan going on: its tree, read while it grows.
pub struct Scan {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    started: Instant,
}

impl Scan {
    /// Begins reading `root` with `threads` threads (0: as many as the machine has, at most 8).
    pub fn start(root: &Path, threads: usize) -> Scan {
        let threads = if threads == 0 { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8) } else { threads };
        let tree = Tree::new(root);
        let cluster = tree.cluster;
        let dev = disk_of(root);
        let shared = Arc::new(Shared {
            tree: Mutex::new(tree),
            work: Mutex::new(Work { dirs: vec![(0, root.to_path_buf())], busy: 0 }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            bigger: AtomicU64::new(0),
            ended: Mutex::new(None),
        });
        let started = Instant::now();
        let threads = (0..threads.max(1))
            .map(|_| {
                let s = shared.clone();
                std::thread::spawn(move || work(&s, cluster, dev, started))
            })
            .collect();
        Scan { shared, threads, started }
    }

    /// The tree as read so far (held briefly: the readers wait while it is).
    pub fn tree(&self) -> MutexGuard<'_, Tree> {
        self.shared.tree.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stops reading (what was read stays).
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake.notify_all();
    }

    pub fn stopped(&self) -> bool {
        self.shared.stop.load(Ordering::SeqCst)
    }

    /// Every folder read, or stopped: how long it took.
    pub fn ended(&self) -> Option<Duration> {
        *self.shared.ended.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How long it has been reading.
    pub fn elapsed(&self) -> Duration {
        self.ended().unwrap_or_else(|| self.started.elapsed())
    }

    /// Waits until it has ended.
    pub fn wait(mut self) -> Tree {
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        let tree = std::mem::take(&mut *self.tree());
        tree
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.stop();
    }
}

fn work(s: &Shared, cluster: u64, dev: u64, started: Instant) {
    loop {
        let (id, path) = {
            let mut w = s.work.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if s.stop.load(Ordering::SeqCst) {
                    end(s, started, w.busy == 0);
                    return;
                }
                if let Some(x) = w.dirs.pop() {
                    w.busy += 1;
                    break x;
                }
                if w.busy == 0 {
                    end(s, started, true);
                    s.wake.notify_all();
                    return;
                }
                w = s.wake.wait_timeout(w, Duration::from_millis(100)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
            }
        };
        let l = read(&path, cluster, s.bigger.load(Ordering::Relaxed), dev);
        let next = {
            let mut t = s.tree.lock().unwrap_or_else(|e| e.into_inner());
            let next = t.merge(id, l);
            if t.largest.len() >= LARGEST {
                if let Some(Reverse((min, _))) = t.largest.peek() {
                    s.bigger.store(*min, Ordering::Relaxed);
                }
            }
            next
        };
        let mut w = s.work.lock().unwrap_or_else(|e| e.into_inner());
        w.busy -= 1;
        let more = !next.is_empty();
        for (cid, name) in next {
            w.dirs.push((cid, path.join(name)));
        }
        if more || w.busy == 0 {
            s.wake.notify_all();
        }
    }
}

/// The scan has ended (`all`: every reader is done): its time kept once.
fn end(s: &Shared, started: Instant, all: bool) {
    if all {
        let mut e = s.ended.lock().unwrap_or_else(|e| e.into_inner());
        if e.is_none() {
            *e = Some(started.elapsed());
        }
    }
}

/// Deletes folder `dir` and everything in it, for good (not to the recycle bin): files marked
/// read-only too (as git's objects are); a link inside is taken away, never followed. A link
/// itself is refused: only real folders are deleted here.
pub fn delete(dir: &Path) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(dir)?;
    if m.file_type().is_symlink() || !m.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "ไม่ใช่โฟลเดอร์จริง (ลิงก์หรือไฟล์)"));
    }
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(_) => {
            // read-only files in the way: made writable, then once more
            clear_read_only(dir);
            std::fs::remove_dir_all(dir)
        }
    }
}

fn clear_read_only(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && !ft.is_symlink() {
                stack.push(e.path());
            } else if let Ok(m) = e.metadata() {
                let mut p = m.permissions();
                if p.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    p.set_readonly(false);
                    let _ = std::fs::set_permissions(e.path(), p);
                }
            }
        }
    }
}

/// The units sizes are shown in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Unit {
    /// The unit that suits each size (KB, MB, GB, TB), one decimal.
    #[default]
    Auto,
    Gb,
    Mb,
    Kb,
}

/// `n` with a comma every three digits (2,141,096).
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `bytes` in `unit` (1 KB = 1024 bytes): "64.4 GB", "872.0 KB", "65,934 MB".
pub fn size_text(bytes: u64, unit: Unit) -> String {
    size_text_d(bytes, unit, if unit == Unit::Auto { 1 } else { 0 })
}

/// `bytes` in `unit` with `decimals` places (0 to 3) after the point: "64 GB", "64.42 GB",
/// "65,934.25 MB".
pub fn size_text_d(bytes: u64, unit: Unit, decimals: u8) -> String {
    let d = decimals.min(3) as usize;
    let with = |v: f64, u: &str| {
        let s = format!("{v:.d$}");
        let (whole, part) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
        format!("{}{part} {u}", thousands(whole.parse().unwrap_or(0)))
    };
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if unit == Unit::Auto {
        let (v, u) = if b >= K * K * K * K {
            (b / (K * K * K * K), "TB")
        } else if b >= K * K * K {
            (b / (K * K * K), "GB")
        } else if b >= K * K {
            (b / (K * K), "MB")
        } else {
            (b / K, "KB")
        };
        return with(v, u);
    }
    match unit {
        Unit::Gb => with(b / (K * K * K), "GB"),
        Unit::Mb => with(b / (K * K), "MB"),
        _ => with(b / K, "KB"),
    }
}

/// `part` of `whole` in percent with `decimals` places; nothing of nothing is 0.
pub fn percent_text_d(part: u64, whole: u64, decimals: u8) -> String {
    let d = decimals.min(3) as usize;
    let v = if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 };
    format!("{v:.d$} %")
}

/// A size typed by a person: "100 MB", "1.5gb", "500k", "2 GB" (1 KB = 1024); a bare number is
/// bytes. None: not a size.
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_lowercase().replace([',', ' '], "");
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (n, u) = s.split_at(split);
    let n: f64 = n.parse().ok()?;
    let k = match u.trim_end_matches('b') {
        "" if u.is_empty() || u == "b" => 1.0,
        "k" => 1024.0,
        "m" => 1024.0 * 1024.0,
        "g" => 1024.0 * 1024.0 * 1024.0,
        "t" => 1024.0f64.powi(4),
        _ => return None,
    };
    (n >= 0.0).then(|| (n * k).round() as u64)
}

/// `part` of `whole` in percent, one decimal ("45.8 %"); nothing of nothing is 0.
pub fn percent_text(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "0.0 %".into();
    }
    format!("{:.1} %", part as f64 * 100.0 / whole as f64)
}

/// Seconds since 1970 as a day, `offset` seconds from UTC: "2026-12-09"; 0 is no day ("").
pub fn date_text(secs: i64, offset: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    // days to a civil date (Howard Hinnant's days_from_civil, inverted)
    let z = (secs + offset).div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests;
