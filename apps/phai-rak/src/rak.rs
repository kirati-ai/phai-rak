//! Rak: รากไผ่'s window. The folders scanned as a tree, the largest first, each with its tick
//! box; what is ticked is summed at the foot and deleted, after asking, by a thread of its own.
//! The form is rak_ui.rs (Studio writes it from rak.phf); the scanning is phai-rak-core's.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::rak_ui::{menu_named, RakEvents, FORM};
use phai_app::{Key, Order, Program};
use phai_rak_core::{self as core, Measure, Scan, Tree, Unit, BUILD, DENIED, LINK, NONE, OTHER_DISK, READ};
use phai_surface::{Column, Control, Dialog, Edit, Form, ListHit, Live, MenuItem, Painter, Rect, Row, Theme, View};

pub const TREE: &str = "tree";
/// How often the tree is shown again while a scan reads (its sums and order move).
const REFILL: Duration = Duration::from_millis(300);

/// A row of the tree: a folder, or a folder's own files in one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Dir(u32),
    Files(u32),
}

/// What the thread that deletes tells.
enum Gone {
    One(u32, PathBuf, Result<(), String>),
    Done,
}

pub struct Rak {
    live: Live,
    pub scan: Option<Scan>,
    /// The rows shown, as the list has them.
    pub lines: Vec<Line>,
    /// The folders opened.
    pub open: HashSet<u32>,
    /// The folders ticked to delete (never one under another ticked).
    pub ticked: BTreeSet<u32>,
    pub measure: Measure,
    pub unit: Unit,
    offset: i64,
    shown: (u64, bool),
    last_fill: Instant,
    deleting: Option<mpsc::Receiver<Gone>>,
    /// What deleting could not delete: (path, why).
    pub failed: Vec<(PathBuf, String)>,
    /// How much deleting gave back.
    pub freed: u64,
    order: Option<Order>,
    pub said: String,
    area: Rect,
}

impl RakEvents for Rak {
    fn delete_clicked(&mut self, _: &Control) {
        self.ask_delete();
    }
}

impl Default for Rak {
    fn default() -> Self {
        Rak::new()
    }
}

impl Rak {
    pub fn new() -> Rak {
        let mut r = Rak {
            // light, as the owner wants it (2026-12-09: "เอา theme แบบสว่างๆ"); มุมมอง changes it
            live: Live { css: crate::rak_ui::sheet(), focus: Some(TREE.into()), theme: Theme::LIGHT, ..Live::default() },
            scan: None,
            lines: Vec::new(),
            open: HashSet::new(),
            ticked: BTreeSet::new(),
            measure: Measure::Alloc,
            unit: Unit::Auto,
            offset: core::utc_offset(),
            shown: (u64::MAX, false),
            last_fill: Instant::now(),
            deleting: None,
            failed: Vec::new(),
            freed: 0,
            order: None,
            said: String::new(),
            area: Rect::new(0, 0, FORM.size[0], FORM.size[1]),
        };
        let l = r.live.lists.entry(TREE.into()).or_default();
        l.view = View::Details;
        l.columns = vec![
            Column::new("ชื่อ", 0),
            Column::new("ขนาด", 96).right(),
            Column::new("บนดิสก์", 96).right(),
            Column::new("ไฟล์", 86).right(),
            Column::new("โฟลเดอร์", 78).right(),
            Column::new("% ของโฟลเดอร์แม่", 128).right().meter(),
            Column::new("แก้ไขล่าสุด", 96),
            Column::new("หมายเหตุ", 150),
        ];
        l.sort = Some((2, true));
        r.say_ticked();
        r
    }

    /// Begins scanning `path` (what was scanned and ticked before is let go).
    pub fn scan(&mut self, path: &Path) {
        if self.deleting.is_some() {
            return self.say("กำลังลบอยู่ รอให้ลบเสร็จก่อน");
        }
        if !path.is_dir() {
            return self.say(&format!("ไม่พบโฟลเดอร์ {}", path.display()));
        }
        self.scan = Some(Scan::start(path, 0));
        self.open = [0].into();
        self.ticked.clear();
        self.failed.clear();
        self.freed = 0;
        self.shown = (u64::MAX, false);
        if let Some(l) = self.live.lists.get_mut(TREE) {
            l.chosen = Some(0);
            l.top = 0;
        }
        self.fill();
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.scan.as_ref().map(|s| s.tree().root.clone())
    }

    fn say(&mut self, what: &str) {
        self.said = what.to_string();
        self.live.set_text("status", what.to_string());
    }

    /// The rows again from the tree: the folders opened, each one's folders the largest first,
    /// its own files in a row after them.
    pub fn fill(&mut self) {
        let Some(scan) = &self.scan else { return };
        let ended = scan.ended().is_some() || scan.stopped();
        let t = scan.tree();
        let mut lines = Vec::new();
        let mut depths = Vec::new();
        let mut stack = vec![(Line::Dir(0), 0u16)];
        while let Some((line, d)) = stack.pop() {
            lines.push(line);
            depths.push(d);
            let Line::Dir(id) = line else { continue };
            if !self.open.contains(&id) {
                continue;
            }
            // pushed in reverse: the largest comes out first, the files row last
            if t.nodes[id as usize].own_files > 0 {
                stack.push((Line::Files(id), d + 1));
            }
            for c in t.sorted_children(id, self.measure).into_iter().rev() {
                stack.push((Line::Dir(c), d + 1));
            }
        }
        let rows: Vec<Row> = lines.iter().zip(&depths).map(|(line, d)| self.row(&t, *line, *d, ended)).collect();
        let changes = t.changes;
        drop(t);
        self.lines = lines;
        if let Some(l) = self.live.lists.get_mut(TREE) {
            l.set_rows(rows);
        }
        self.shown = (changes, ended);
        self.last_fill = Instant::now();
        self.say_status();
        self.say_ticked();
    }

    /// A row of the tree.
    fn row(&self, t: &Tree, line: Line, depth: u16, ended: bool) -> Row {
        let u = self.unit;
        let share = |v: u64, parent: u32| {
            let whole = t.nodes.get(parent as usize).map(|p| p.value(self.measure)).unwrap_or(v);
            (if whole == 0 { 0.0 } else { v as f32 / whole as f32 }, core::percent_text(v, whole))
        };
        match line {
            Line::Files(id) => {
                let n = &t.nodes[id as usize];
                let (m, pct) = share(n.own_value(self.measure), id);
                Row::new(format!("f{id}"), format!("[ไฟล์ {} ไฟล์]", core::thousands(n.own_files)))
                    .icon("file")
                    .depth(depth)
                    .meter(m)
                    .cells([core::size_text(n.own_size, u), core::size_text(n.own_alloc, u), core::thousands(n.own_files), String::new(), pct, String::new(), String::new()])
            }
            Line::Dir(id) => {
                let n = &t.nodes[id as usize];
                let (m, pct) = if id == 0 { (1.0, "100.0 %".to_string()) } else { share(n.value(self.measure), n.parent) };
                let note = if n.is(LINK) {
                    "ลิงก์ (ไม่ได้ตามเข้าไป)"
                } else if n.is(OTHER_DISK) {
                    "ดิสก์อื่น (ไม่ได้ตามเข้าไป)"
                } else if n.is(DENIED) {
                    "อ่านไม่ได้"
                } else if n.is(BUILD) {
                    "build · ล้างได้"
                } else if !n.is(READ) {
                    if ended {
                        "ยังไม่ได้อ่าน"
                    } else {
                        "กำลังอ่าน…"
                    }
                } else {
                    ""
                };
                let mut r = Row::new(format!("d{id}"), n.name.to_string()).icon(if id == 0 { "disk" } else { "folder" }).depth(depth).meter(m).cells([
                    core::size_text(n.size, u),
                    core::size_text(n.alloc, u),
                    core::thousands(n.files),
                    core::thousands(n.dirs),
                    pct,
                    core::date_text(n.modified, self.offset),
                    note.to_string(),
                ]);
                if !n.children.is_empty() || n.own_files > 0 {
                    r = r.fold(self.open.contains(&id));
                }
                if can_tick(t, id) {
                    r = r.check(self.ticked.iter().any(|&k| t.is_under(id, k)));
                }
                r
            }
        }
    }

    /// The folder of row `i`, if it is one.
    fn dir_at(&self, i: usize) -> Option<u32> {
        match self.lines.get(i) {
            Some(Line::Dir(id)) => Some(*id),
            _ => None,
        }
    }

    fn chosen_row(&self) -> Option<usize> {
        self.live.lists.get(TREE).and_then(|l| l.chosen)
    }

    /// Ticks folder `id`, or unticks it (what is under it ticked before is in it now).
    pub fn toggle_tick(&mut self, id: u32) {
        let Some(scan) = &self.scan else { return };
        let t = scan.tree();
        if !can_tick(&t, id) {
            return;
        }
        if self.ticked.contains(&id) {
            drop(t);
            self.ticked.remove(&id);
            return self.fill();
        }
        if let Some(&above) = self.ticked.iter().find(|&&k| t.is_under(id, k)) {
            let name = t.nodes[above as usize].name.to_string();
            drop(t);
            return self.say(&format!("โฟลเดอร์นี้อยู่ใน {name} ที่ติ๊กไว้แล้ว จะถูกลบไปด้วยกัน"));
        }
        let under: Vec<u32> = self.ticked.iter().copied().filter(|&k| t.is_under(k, id)).collect();
        drop(t);
        for k in under {
            self.ticked.remove(&k);
        }
        self.ticked.insert(id);
        self.fill();
    }

    /// Every folder a build leaves ticked (those under one ticked already are in it).
    pub fn tick_build(&mut self) {
        let Some(scan) = &self.scan else { return self.say("ยังไม่ได้สแกน") };
        let t = scan.tree();
        let mut n = 0;
        for id in t.build_folders() {
            if self.ticked.iter().any(|&k| t.is_under(id, k)) {
                continue;
            }
            self.ticked.retain(|&k| !t.is_under(k, id));
            self.ticked.insert(id);
            n += 1;
        }
        drop(t);
        self.fill();
        if n == 0 {
            self.say("ไม่พบโฟลเดอร์ build ที่ล้างได้ (target ข้าง Cargo.toml, node_modules ข้าง package.json, bin/obj ข้างโปรเจกต์ .NET)");
        } else {
            self.say(&format!("ติ๊กโฟลเดอร์ build {n} โฟลเดอร์ ตรวจดูก่อน แล้วกด ลบที่ติ๊กไว้"));
        }
    }

    /// What is ticked: how many folders, how much room.
    pub fn ticked_sum(&self) -> (usize, u64) {
        let Some(scan) = &self.scan else { return (0, 0) };
        let t = scan.tree();
        (self.ticked.len(), self.ticked.iter().map(|&k| t.nodes[k as usize].alloc).sum())
    }

    /// The foot's right: what is ticked; the button only when some.
    fn say_ticked(&mut self) {
        let (n, room) = self.ticked_sum();
        if self.deleting.is_some() {
            self.live.set_text("ticked", "กำลังลบ…".to_string());
            self.live.hidden.insert("delete_button".into());
        } else if n == 0 {
            self.live.set_text("ticked", "ติ๊กช่องหน้าโฟลเดอร์ที่จะลบ".to_string());
            self.live.hidden.insert("delete_button".into());
        } else {
            self.live.set_text("ticked", format!("ติ๊กไว้ {} โฟลเดอร์ · {}", core::thousands(n as u64), core::size_text(room, Unit::Auto)));
            self.live.hidden.remove("delete_button");
        }
    }

    /// The foot's words: how far the scan is, the disk's free room.
    fn say_status(&mut self) {
        let Some(scan) = &self.scan else { return };
        let (root, files, dirs, errors) = {
            let t = scan.tree();
            (t.root.clone(), t.nodes[0].files, t.nodes[0].dirs, t.errors)
        };
        let secs = scan.elapsed().as_secs();
        let took = if secs >= 60 { format!("{} นาที {} วินาที", secs / 60, secs % 60) } else { format!("{secs} วินาที") };
        let state = match (scan.ended().is_some(), scan.stopped()) {
            (_, true) => format!("หยุดสแกนแล้ว ({took})"),
            (true, _) => format!("สแกนเสร็จใน {took}"),
            _ => format!("กำลังสแกน… {took}"),
        };
        let space = core::disk_space(&root).map(|(free, all)| format!(" · ว่าง {} จาก {}", core::size_text(free, Unit::Auto), core::size_text(all, Unit::Auto))).unwrap_or_default();
        let bad = if errors > 0 { format!(" · อ่านไม่ได้ {} โฟลเดอร์", core::thousands(errors)) } else { String::new() };
        let freed = if self.freed > 0 { format!(" · ลบไปแล้ว {}", core::size_text(self.freed, Unit::Auto)) } else { String::new() };
        let s = format!("{state} · {} ไฟล์ {} โฟลเดอร์{bad}{space}{freed}", core::thousands(files), core::thousands(dirs));
        self.say(&s);
    }

    /// Asks before deleting what is ticked (for good: it says so, and how much).
    pub fn ask_delete(&mut self) {
        let (n, room) = self.ticked_sum();
        if n == 0 {
            return self.say("ยังไม่ได้ติ๊กโฟลเดอร์ที่จะลบ: คลิกช่องหน้าโฟลเดอร์ หรือ ลบ > ติ๊กโฟลเดอร์ build ทั้งหมด");
        }
        if self.deleting.is_some() {
            return;
        }
        let names: Vec<String> = match &self.scan {
            Some(s) => {
                let t = s.tree();
                self.ticked.iter().take(6).map(|&k| t.path(k).display().to_string()).collect()
            }
            None => return,
        };
        let more = if n > names.len() { format!("\nและอีก {} โฟลเดอร์", n - names.len()) } else { String::new() };
        let reading = self.scan.as_ref().is_some_and(|s| s.ended().is_none() && !s.stopped());
        let wait = if reading { "\n(การสแกนจะหยุดก่อนลบ)" } else { "" };
        self.live.dialog = Some(Dialog {
            title: "ลบโฟลเดอร์ที่ติ๊กไว้".into(),
            message: format!(
                "ลบ {} โฟลเดอร์ ได้พื้นที่คืน {} ลบแล้วนำกลับมาไม่ได้ (ไม่ผ่านถังรีไซเคิล)\n\n{}{more}{wait}",
                core::thousands(n as u64),
                core::size_text(room, Unit::Auto),
                names.join("\n")
            ),
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("delete_ok".into(), "ลบเลย".into())],
            cancel: Some(0),
            width: 620,
            ..Dialog::default()
        });
    }

    /// Deletes what is ticked, one folder after another, on a thread of its own.
    pub fn delete_ticked(&mut self) {
        let Some(scan) = &self.scan else { return };
        scan.stop();
        let (root, jobs): (PathBuf, Vec<(u32, PathBuf)>) = {
            let t = scan.tree();
            (t.root.clone(), self.ticked.iter().filter(|&&k| k != 0).map(|&k| (k, t.path(k))).collect())
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (id, path) in jobs {
                // never anything outside the folder scanned, never the folder itself
                let r = if path.starts_with(&root) && path != root { core::delete(&path).map_err(|e| e.to_string()) } else { Err("อยู่นอกโฟลเดอร์ที่สแกน".into()) };
                if tx.send(Gone::One(id, path, r)).is_err() {
                    return;
                }
            }
            let _ = tx.send(Gone::Done);
        });
        self.deleting = Some(rx);
        self.say_ticked();
        self.say("กำลังลบ…");
    }

    /// Waits until deleting has ended (pictures and tests).
    pub fn wait_deleted(&mut self) {
        while self.deleting.is_some() {
            if !self.take_deleted() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// What the deleting thread has done: each folder gone taken from the tree.
    fn take_deleted(&mut self) -> bool {
        let Some(rx) = &self.deleting else { return false };
        let mut gone = Vec::new();
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(Gone::One(id, path, r)) => gone.push((id, path, r)),
                Ok(Gone::Done) | Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if gone.is_empty() && !done {
            return false;
        }
        if let Some(scan) = &self.scan {
            let mut t = scan.tree();
            for (id, path, r) in gone {
                self.ticked.remove(&id);
                match r {
                    Ok(()) => {
                        self.freed += t.nodes[id as usize].alloc;
                        t.take_away(id);
                    }
                    Err(e) => self.failed.push((path, e)),
                }
            }
        }
        if done {
            self.deleting = None;
        }
        self.fill();
        if done && !self.failed.is_empty() {
            let list: Vec<String> = self.failed.iter().take(6).map(|(p, e)| format!("{}: {e}", p.display())).collect();
            let words = format!("{} โฟลเดอร์ลบไม่ได้ (มีโปรแกรมเปิดใช้อยู่ หรือไม่มีสิทธิ์)\n\n{}", self.failed.len(), list.join("\n"));
            self.live.dialog = Some(Dialog::alert("ลบไม่ได้บางโฟลเดอร์", &words, "ตกลง"));
            self.failed.clear();
        }
        true
    }

    fn set_measure(&mut self, m: Measure) {
        self.measure = m;
        if let Some(l) = self.live.lists.get_mut(TREE) {
            let col = match m {
                Measure::Size => 1,
                Measure::Alloc => 2,
                Measure::Files => 3,
            };
            l.sort = Some((col, true));
        }
        self.fill();
    }

    /// The folders open `levels` deep from the root (1: the root alone).
    pub fn expand(&mut self, levels: u16) {
        let Some(scan) = &self.scan else { return };
        let t = scan.tree();
        let mut open = HashSet::from([0u32]);
        let mut at = vec![(0u32, 0u16)];
        while let Some((id, d)) = at.pop() {
            if d >= levels {
                continue;
            }
            open.insert(id);
            at.extend(t.nodes[id as usize].children.iter().map(|&c| (c, d + 1)));
        }
        drop(t);
        self.open = open;
        self.fill();
    }

    /// Opens or closes folder `id` (None: the other way).
    pub fn fold(&mut self, id: u32, open: Option<bool>) {
        let now = self.open.contains(&id);
        let want = open.unwrap_or(!now);
        if want == now {
            return;
        }
        if want {
            self.open.insert(id);
        } else {
            self.open.remove(&id);
        }
        self.fill();
    }

    /// Chooses row `i` and keeps it in view.
    fn choose(&mut self, i: usize) {
        let r = FORM.rect_live(self.area, &self.live, TREE);
        if let (Some(r), Some(l)) = (r, self.live.lists.get_mut(TREE)) {
            l.click(i, false, false);
            phai_surface::list::keep_chosen_in_view(r, l);
        }
    }

    /// The row of the chosen row's folder above chosen.
    fn to_parent(&mut self) {
        let Some(i) = self.chosen_row() else { return };
        let above = match self.lines.get(i) {
            Some(Line::Files(id)) => Some(*id),
            Some(Line::Dir(id)) => self.scan.as_ref().map(|s| s.tree().nodes[*id as usize].parent).filter(|p| *p != NONE),
            None => None,
        };
        if let Some(i) = above.and_then(|id| self.lines.iter().position(|l| *l == Line::Dir(id))) {
            self.choose(i);
        }
    }

    /// The system's file manager at the chosen row's folder.
    fn open_location(&mut self) {
        let Some(scan) = &self.scan else { return };
        let path = match self.chosen_row().and_then(|i| self.lines.get(i).copied()) {
            Some(Line::Dir(id)) | Some(Line::Files(id)) => scan.tree().path(id),
            None => return,
        };
        #[cfg(windows)]
        let r = std::process::Command::new("explorer.exe").arg(&path).spawn();
        #[cfg(not(windows))]
        let r = std::process::Command::new("phai-files").arg(&path).spawn();
        if let Err(e) = r {
            self.say(&format!("เปิด {} ไม่ได้: {e}", path.display()));
        }
    }

    fn ask_folder(&mut self) {
        let now = self.root().map(|p| p.display().to_string()).unwrap_or_default();
        self.live.dialog = Some(Dialog {
            title: "เลือกโฟลเดอร์".into(),
            message: "ที่อยู่ของโฟลเดอร์ที่จะสแกน เช่น D:\\Project.Rust".into(),
            input: Some(Edit::new(&now)),
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("choose".into(), "สแกน".into())],
            cancel: Some(0),
            width: 560,
            ..Dialog::default()
        });
    }
}

/// Whether folder `id` may be ticked: not the folder scanned, not a link or another disk.
fn can_tick(t: &Tree, id: u32) -> bool {
    id != 0 && !t.nodes[id as usize].is(LINK) && !t.nodes[id as usize].is(OTHER_DISK)
}

impl Program for Rak {
    fn form(&self) -> &Form<'static> {
        &FORM
    }

    fn live(&self) -> &Live {
        &self.live
    }

    fn live_mut(&mut self) -> &mut Live {
        &mut self.live
    }

    fn busy(&self) -> bool {
        self.deleting.is_some() || self.scan.as_ref().is_some_and(|s| s.ended().is_none() && !s.stopped())
    }

    /// While a scan reads, its tree shown again now and then; once more when it ends.
    fn tick(&mut self) -> bool {
        let mut again = self.take_deleted();
        if let Some(scan) = &self.scan {
            let ended = scan.ended().is_some() || scan.stopped();
            let changes = scan.tree().changes;
            if (changes, ended) != self.shown && (ended || self.last_fill.elapsed() >= REFILL) {
                self.fill();
                again = true;
            } else if !ended && self.last_fill.elapsed() >= Duration::from_secs(1) {
                self.say_status();
                self.last_fill = Instant::now();
                again = true;
            }
        }
        again
    }

    fn clicked(&mut self, c: &Control<'static>) {
        crate::rak_ui::clicked(self, c);
    }

    /// The drives are this machine's; the view's choices marked.
    fn menu_named(&self, name: &str) -> Option<Vec<MenuItem>> {
        if name == "drive" {
            let items = core::drives()
                .into_iter()
                .map(|d| {
                    let words = if d.label.is_empty() { d.root.display().to_string() } else { format!("{}  {}", d.root.display(), d.label) };
                    let m = MenuItem::new(&format!("drive:{}", d.root.display()), &words).icon("disk");
                    match core::disk_space(&d.root) {
                        Some((free, all)) => m.detail(&format!("ว่าง {} จาก {}", core::size_text(free, Unit::Auto), core::size_text(all, Unit::Auto))),
                        None => m,
                    }
                })
                .collect();
            return Some(items);
        }
        let mut items = menu_named(name, false)?;
        for m in &mut items {
            m.checked = match m.id.as_str() {
                "by_alloc" => self.measure == Measure::Alloc,
                "by_size" => self.measure == Measure::Size,
                "by_files" => self.measure == Measure::Files,
                "unit_auto" => self.unit == Unit::Auto,
                "unit_gb" => self.unit == Unit::Gb,
                "unit_mb" => self.unit == Unit::Mb,
                "unit_kb" => self.unit == Unit::Kb,
                "theme_light" => self.live.theme == Theme::LIGHT,
                "theme_dark" => self.live.theme == Theme::DARK,
                "theme_phai" => self.live.theme == Theme::PHAI,
                _ => false,
            };
        }
        Some(items)
    }

    fn menu(&mut self, id: &str) {
        if let Some(root) = id.strip_prefix("drive:") {
            return self.scan(Path::new(root));
        }
        match id {
            "choose_folder" => self.ask_folder(),
            "rescan" => match self.root() {
                Some(r) => self.scan(&r),
                None => self.ask_folder(),
            },
            "stop" => {
                if let Some(s) = &self.scan {
                    s.stop();
                }
            }
            "open_location" => self.open_location(),
            "close" => self.order = Some(Order::Close),
            "tick_build" => self.tick_build(),
            "tick_chosen" => {
                if let Some(id) = self.chosen_row().and_then(|i| self.dir_at(i)) {
                    self.toggle_tick(id);
                }
            }
            "untick_all" => {
                self.ticked.clear();
                self.fill();
            }
            "delete_ticked" => self.ask_delete(),
            "by_alloc" => self.set_measure(Measure::Alloc),
            "by_size" => self.set_measure(Measure::Size),
            "by_files" => self.set_measure(Measure::Files),
            "unit_auto" | "unit_gb" | "unit_mb" | "unit_kb" => {
                self.unit = match id {
                    "unit_gb" => Unit::Gb,
                    "unit_mb" => Unit::Mb,
                    "unit_kb" => Unit::Kb,
                    _ => Unit::Auto,
                };
                self.fill();
            }
            "theme_light" => self.live.theme = Theme::LIGHT,
            "theme_dark" => self.live.theme = Theme::DARK,
            "theme_phai" => self.live.theme = Theme::PHAI,
            "expand_1" => self.expand(2),
            "expand_2" => self.expand(3),
            "collapse_all" => self.expand(1),
            "up" => self.to_parent(),
            "help" => self.say("ติ๊กช่องหน้าโฟลเดอร์ที่จะลบ แล้วกด ลบที่ติ๊กไว้ · เว้นวรรค ติ๊ก · ← → พับ/กาง · Backspace ไปโฟลเดอร์แม่ · F5 สแกนใหม่ · Esc หยุด · Ctrl+B ติ๊กโฟลเดอร์ build"),
            "about" => self.say("รากไผ่: ดูว่าพื้นที่ดิสก์หายไปไหน แล้วลบโฟลเดอร์ที่ไม่ใช้ · ไผ่ดิจิทัล ให้เป็นวิทยาทาน"),
            _ => {}
        }
    }

    fn dialog_closed(&mut self, id: &str, d: Dialog) {
        match id {
            "choose" => {
                let typed = d.input.map(|e| e.text).unwrap_or_default();
                let p = typed.trim().trim_matches('"');
                if !p.is_empty() {
                    self.scan(Path::new(p));
                }
            }
            "delete_ok" => self.delete_ticked(),
            _ => {}
        }
    }

    fn open_row(&mut self, id: &str, index: usize) {
        if id == TREE {
            if let Some(d) = self.dir_at(index) {
                self.fold(d, None);
            }
        }
    }

    fn list_part(&mut self, id: &str, hit: ListHit) {
        if id != TREE {
            return;
        }
        match hit {
            ListHit::Fold(i) => {
                if let Some(d) = self.dir_at(i) {
                    self.fold(d, None);
                }
            }
            ListHit::Check(i) => {
                if let Some(d) = self.dir_at(i) {
                    self.toggle_tick(d);
                }
            }
            ListHit::Head(1) => self.set_measure(Measure::Size),
            ListHit::Head(2) => self.set_measure(Measure::Alloc),
            ListHit::Head(3) => self.set_measure(Measure::Files),
            _ => {}
        }
    }

    fn key(&mut self, k: Key) {
        let dir = self.chosen_row().and_then(|i| self.dir_at(i));
        match k {
            Key::Char(' ') => {
                if let Some(d) = dir {
                    self.toggle_tick(d);
                }
            }
            Key::Right | Key::Enter => {
                if let Some(d) = dir {
                    self.fold(d, Some(true));
                }
            }
            Key::Left => match dir {
                Some(d) if self.open.contains(&d) => self.fold(d, Some(false)),
                _ => self.to_parent(),
            },
            Key::Backspace => self.to_parent(),
            Key::Escape => {
                if let Some(s) = &self.scan {
                    s.stop();
                }
            }
            _ => {}
        }
    }

    fn paint(&mut self, _p: &mut dyn Painter, area: Rect) {
        self.area = area;
    }

    fn order(&mut self) -> Option<Order> {
        self.order.take()
    }

    fn closing(&mut self) {
        if let Some(s) = &self.scan {
            s.stop();
        }
    }
}

#[cfg(test)]
mod tests;
