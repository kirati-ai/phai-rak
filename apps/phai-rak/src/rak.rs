//! Rak: รากไผ่'s window. The folders scanned as a tree, the largest first, each with its tick
//! box; what is ticked is summed at the foot and deleted, after asking, by a thread of its own.
//! The form is rak_ui.rs (Studio writes it from rak.phf); the scanning is phai-rak-core's.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::rak_ui::{menu_named, RakEvents, FORM};
use phai_ui::drawn::{Key, Order, Pointer, Program};
use phai_rak_core::{self as core, Measure, Scan, Tree, Unit, BUILD, DENIED, LINK, NONE, OTHER_DISK, READ};
use phai_surface::treemap::{self, Map, Tile};
use phai_surface::{Column, Control, Dialog, Edit, Form, ListHit, Live, MenuItem, Painter, Rect, Row, Theme, View};

pub const TREE: &str = "tree";
pub const MAP: &str = "map";
/// The columns shown at first: all but the share of the parent (the owner, 2026-12-09: "กี่ %
/// ของ folder แม่ ไม่เอาได้ไหม"); มุมมอง brings it back.
const SHOWN: [bool; 8] = [true, true, true, true, true, false, true, true];

/// The columns after the name, in their order: (menu id, header, width, right, meter, tick
/// boxes). The tick boxes right after ขนาด (the owner, 2026-12-09: "ช่องติ๊ก เอาไมาไว้ ถัดจาก
/// ขนาด"); with that column hidden they go back beside each folder's ▸. Kept in this order:
/// `set_columns`' measure index, the header's sort and the rows' cells follow it.
const COLUMNS: [(&str, &str, i32, bool, bool, bool); 8] = [
    ("col_size", "ขนาด", 110, true, false, false),
    ("col_tick", "ลบ", 48, false, false, true),
    ("col_alloc", "บนดิสก์", 110, true, false, false),
    ("col_files", "ไฟล์", 86, true, false, false),
    ("col_dirs", "โฟลเดอร์", 78, true, false, false),
    ("col_percent", "% ของโฟลเดอร์แม่", 128, true, true, false),
    ("col_modified", "แก้ไขล่าสุด", 96, false, false, false),
    ("col_note", "หมายเหตุ", 150, false, false, false),
];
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
    /// Places after the point in sizes and shares (มุมมอง > ทศนิยม).
    pub decimals: u8,
    /// Which of [`COLUMNS`] are shown.
    pub cols: [bool; 8],
    /// Folders with nothing in them left out (ค้นหา > ซ่อนโฟลเดอร์ว่าง).
    pub hide_empty: bool,
    /// Only folders at least this large by the measure (ค้นหา > ตัวกรอง).
    pub min_size: Option<u64>,
    /// What ค้นหา looks for, and how many matches it has gone past.
    pub search: String,
    found: usize,
    /// Shown as a treemap, whose tiles are this folder's.
    pub map: bool,
    pub map_root: u32,
    last_map_click: Option<(String, Instant)>,
    /// The bar column's words: the size (or files) instead of the share in percent (มุมมอง >
    /// แถบแสดงขนาด; the owner, 2026-12-09: "ให้เลือกได้ ว่าจะเอา percent หรือ size").
    pub bar_size: bool,
    /// Where the choices are kept between runs ([`Rak::remembered`]); none: not kept (tests).
    pub settings: Option<PathBuf>,
    /// The build folders the scan found, how many and how much room (worked out once it ends;
    /// none again after a new scan or a delete).
    cleanable: Option<(usize, u64)>,
}

impl RakEvents for Rak {
    fn delete_clicked(&mut self, _: &Control) {
        self.ask_delete();
    }
    fn suggest_clicked(&mut self, _: &Control) {
        self.tick_build();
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
            decimals: 1,
            cols: SHOWN,
            hide_empty: false,
            min_size: None,
            search: String::new(),
            found: 0,
            map: false,
            map_root: 0,
            last_map_click: None,
            bar_size: false,
            settings: None,
            cleanable: None,
        };
        let l = r.live.lists.entry(TREE.into()).or_default();
        l.view = View::Details;
        // as the form's font_size, so the list is not copied to be drawn smaller
        l.font = FORM.controls.iter().find(|c| c.id == TREE).map_or(0.0, |c| c.font_size as f32 * 4.0 / 3.0);
        r.live.hidden.insert(MAP.into());
        r.set_columns();
        r.say_ticked();
        r
    }

    /// The header from the columns shown, the measure's column marked as sorted by.
    fn set_columns(&mut self) {
        let mut cols = vec![Column::new("ชื่อ", 0)];
        let mut sort = None;
        let by = match self.measure {
            Measure::Size => 0,
            Measure::Alloc => 2,
            Measure::Files => 3,
        };
        for (k, (_, words, w, right, meter, tick)) in COLUMNS.iter().enumerate() {
            if !self.cols[k] {
                continue;
            }
            let words = if *meter && self.bar_size { "ส่วนของโฟลเดอร์แม่" } else { *words };
            let mut c = Column::new(words, *w);
            if *right {
                c = c.right();
            }
            // the share of the parent as a bar behind the column sorted by (บนดิสก์ at first), not
            // a column of its own (the owner, 2026-12-09: "Bar in size column")
            if k == by {
                c = c.meter();
            }
            if *tick {
                c = c.check();
            }
            // sizes inked by their unit (the owner, 2026-12-09: "แสดงเป็น gb, mb, kb", ใส่สีตามหน่วย)
            if k == 0 || k == 2 || (*meter && self.bar_size && self.measure != Measure::Files) {
                c = c.units();
            }
            if k == by {
                sort = Some((cols.len(), true));
            }
            cols.push(c);
        }
        if let Some(l) = self.live.lists.get_mut(TREE) {
            // widths the person dragged stay where the column stays
            for c in cols.iter_mut().skip(1) {
                if let Some(old) = l.columns.iter().find(|o| o.words == c.words) {
                    c.width = old.width;
                }
            }
            l.columns = cols;
            l.sort = sort;
        }
    }

    /// The window with the choices of the last run (the owner, 2026-12-09: "ให้จำค่าที่เลือกไว้ด้วย"),
    /// kept in `path` from now on; the folder it last scanned, if any.
    pub fn remembered(path: PathBuf) -> (Rak, Option<PathBuf>) {
        let mut r = Rak::new();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let folder = r.take_settings(&text);
        r.settings = Some(path);
        (r, folder)
    }

    /// Where the choices are kept: `%APPDATA%\Phai\phai-rak.ini` on Windows,
    /// `$XDG_CONFIG_HOME/phai/phai-rak.ini` (or `~/.config/...`) elsewhere.
    pub fn settings_path() -> Option<PathBuf> {
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        };
        base.map(|b| b.join(if cfg!(windows) { "Phai" } else { "phai" }).join("phai-rak.ini"))
    }

    /// The choices as lines `key = value`.
    pub fn settings_text(&self) -> String {
        let measure = match self.measure {
            Measure::Size => "size",
            Measure::Alloc => "alloc",
            Measure::Files => "files",
        };
        let unit = match self.unit {
            Unit::Auto => "auto",
            Unit::Gb => "gb",
            Unit::Mb => "mb",
            Unit::Kb => "kb",
        };
        let cols: Vec<&str> = COLUMNS.iter().zip(self.cols).filter(|(_, on)| *on).map(|(c, _)| c.0).collect();
        let mut out = format!(
            "# รากไผ่: ค่าที่เลือกไว้ (เขียนเองทุกครั้งที่เปลี่ยน)\ntheme = {}\nmeasure = {measure}\nunit = {unit}\ndecimals = {}\nbar = {}\nhide_empty = {}\nmin_size = {}\ncolumns = {}\n",
            self.live.theme.name,
            self.decimals,
            if self.bar_size { "size" } else { "percent" },
            self.hide_empty,
            self.min_size.unwrap_or(0),
            cols.join(",")
        );
        if let Some(root) = self.root() {
            out.push_str(&format!("folder = {}\n", root.display()));
        }
        out
    }

    /// Takes the choices from `text` (what is not there or not understood stays as it is); the
    /// folder last scanned, if it is still there.
    pub fn take_settings(&mut self, text: &str) -> Option<PathBuf> {
        let mut folder = None;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "theme" => {
                    if let Some(t) = [Theme::LIGHT, Theme::DARK, Theme::PHAI].into_iter().find(|t| t.name == v) {
                        self.live.theme = t;
                    }
                }
                "measure" => {
                    self.measure = match v {
                        "size" => Measure::Size,
                        "files" => Measure::Files,
                        "alloc" => Measure::Alloc,
                        _ => self.measure,
                    }
                }
                "unit" => {
                    self.unit = match v {
                        "auto" => Unit::Auto,
                        "gb" => Unit::Gb,
                        "mb" => Unit::Mb,
                        "kb" => Unit::Kb,
                        _ => self.unit,
                    }
                }
                "decimals" => self.decimals = v.parse::<u8>().map(|d| d.min(2)).unwrap_or(self.decimals),
                "bar" => self.bar_size = v == "size",
                "hide_empty" => self.hide_empty = v == "true",
                "min_size" => self.min_size = v.parse::<u64>().ok().filter(|&m| m > 0),
                // the columns shown (a file of 2026-12-09 kept the hidden ones: not read, the
                // columns start as SHOWN)
                "columns" => {
                    for (k, c) in COLUMNS.iter().enumerate() {
                        self.cols[k] = v.split(',').any(|x| x.trim() == c.0);
                    }
                }
                "folder" => folder = Some(PathBuf::from(v)).filter(|p| p.is_dir()),
                _ => {}
            }
        }
        self.set_columns();
        folder
    }

    /// Keeps the choices (when there is somewhere to), quietly: a disk that cannot be written
    /// to loses only the remembering.
    pub fn keep_settings(&self) {
        let Some(path) = &self.settings else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = self.settings_text();
        if std::fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
            let _ = std::fs::write(path, text);
        }
    }

    /// The bar column's words for `v` of `whole`: its share in percent, or itself as a size (as
    /// files when sorted by files).
    fn bar_words(&self, v: u64, whole: u64) -> String {
        match (self.bar_size, self.measure) {
            (false, _) => core::percent_text_d(v, whole, self.decimals),
            (true, Measure::Files) => format!("{} ไฟล์", core::thousands(v)),
            (true, _) => core::size_text_d(v, self.unit, self.decimals),
        }
    }

    /// Which of [`COLUMNS`] the header's column `k` is.
    fn column_kind(&self, k: usize) -> Option<usize> {
        (0..COLUMNS.len()).filter(|&i| self.cols[i]).nth(k.checked_sub(1)?)
    }

    /// Whether folder `id` is left out by the filters (never the root).
    fn left_out(&self, t: &Tree, id: u32) -> bool {
        let n = &t.nodes[id as usize];
        id != 0 && ((self.hide_empty && n.files == 0 && n.dirs == 0 && n.is(READ)) || self.min_size.is_some_and(|m| n.value(self.measure) < m))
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
        self.cleanable = None;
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
                if !self.left_out(&t, c) {
                    stack.push((Line::Dir(c), d + 1));
                }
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
        if self.map {
            self.fill_map();
        }
        self.say_status();
        self.say_ticked();
    }

    /// A row of the tree.
    fn row(&self, t: &Tree, line: Line, depth: u16, ended: bool) -> Row {
        let (u, dec) = (self.unit, self.decimals);
        let size = |b: u64| core::size_text_d(b, u, dec);
        // the bar: the share of everything scanned, so a longer bar is always a larger folder (the
        // owner, 2026-12-09: "14gb มากกว่า 23 gb ได้ยังไง": the share of the parent made a 14.7 GB
        // folder's bar longer than its 22.3 GB parent's); the words: the share of the parent
        let all = t.nodes.first().map(|n| n.value(self.measure)).unwrap_or(0);
        let share = |v: u64, parent: u32| {
            let whole = t.nodes.get(parent as usize).map(|p| p.value(self.measure)).unwrap_or(v);
            (if all == 0 { 0.0 } else { v as f32 / all as f32 }, self.bar_words(v, whole))
        };
        let shown = |cells: [String; 8]| -> Vec<String> { cells.into_iter().zip(self.cols).filter(|(_, on)| *on).map(|(c, _)| c).collect() };
        match line {
            Line::Files(id) => {
                let n = &t.nodes[id as usize];
                let (m, pct) = share(n.own_value(self.measure), id);
                Row::new(format!("f{id}"), format!("[ไฟล์ {} ไฟล์]", core::thousands(n.own_files)))
                    .icon("file")
                    .depth(depth)
                    .meter(m)
                    .cells(shown([size(n.own_size), String::new(), size(n.own_alloc), core::thousands(n.own_files), String::new(), pct, String::new(), String::new()]))
            }
            Line::Dir(id) => {
                let n = &t.nodes[id as usize];
                let (m, pct) = if id == 0 { (1.0, self.bar_words(n.value(self.measure), n.value(self.measure))) } else { share(n.value(self.measure), n.parent) };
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
                let mut r = Row::new(format!("d{id}"), n.name.to_string()).icon(if id == 0 { "disk" } else { "folder" }).depth(depth).meter(m).cells(shown([
                    size(n.size),
                    String::new(),
                    size(n.alloc),
                    core::thousands(n.files),
                    core::thousands(n.dirs),
                    pct,
                    core::date_text(n.modified, self.offset),
                    note.to_string(),
                ]));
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
        self.live.hidden.insert("suggest_button".into());
        if self.deleting.is_some() {
            self.live.set_text("ticked", "กำลังลบ…".to_string());
            self.live.hidden.insert("delete_button".into());
        } else if n == 0 {
            // once the scan has ended: what can be cleaned, and a button that ticks it (the owner,
            // 2026-12-09: "มันไม่ได้ช่วยอะไรเลย โหลดเสร็จ ก็ยุอย่างนั้น")
            let ended = self.scan.as_ref().is_some_and(|s| s.ended().is_some() && !s.stopped());
            if ended && self.cleanable.is_none() {
                let t = self.scan.as_ref().unwrap().tree();
                let found = t.build_folders();
                let room = found.iter().map(|&k| t.nodes[k as usize].alloc).sum();
                drop(t);
                self.cleanable = Some((found.len(), room));
            }
            self.live.hidden.insert("delete_button".into());
            match self.cleanable.filter(|c| ended && c.0 > 0) {
                Some((k, room)) => {
                    self.live.set_text("ticked", format!("พบ build ที่ล้างได้ {} โฟลเดอร์ · {}", core::thousands(k as u64), core::size_text(room, Unit::Auto)));
                    self.live.hidden.remove("suggest_button");
                }
                None => self.live.set_text("ticked", "ติ๊กช่องในคอลัมน์ ลบ ของโฟลเดอร์ที่จะลบ".to_string()),
            }
        } else {
            self.live.set_text("ticked", format!("ติ๊กไว้ {} โฟลเดอร์ · {}", core::thousands(n as u64), core::size_text(room, Unit::Auto)));
            self.live.hidden.remove("delete_button");
        }
    }

    /// The foot's words: how far the scan is, the disk's free room.
    fn say_status(&mut self) {
        if self.say_chosen() {
            return;
        }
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
        let filter = if self.hide_empty || self.min_size.is_some() { " · มีตัวกรอง" } else { "" };
        let at = if self.map { format!(" · treemap ของ {} (ดับเบิลคลิกเข้าไป, Backspace ออก)", scan.tree().path(self.map_root).display()) } else { String::new() };
        let s = format!("{state} · {} ไฟล์ {} โฟลเดอร์{bad}{space}{freed}{filter}{at}", core::thousands(files), core::thousands(dirs));
        self.say(&s);
    }

    /// Once the scan has ended, the foot tells of the folder chosen: where it is, how large, its
    /// share, what is in it, when it last changed, and what can be done with it. False: nothing
    /// to tell (still scanning, nothing chosen, the treemap shown).
    fn say_chosen(&mut self) -> bool {
        let Some(scan) = &self.scan else { return false };
        if self.map || scan.ended().is_none() && !scan.stopped() {
            return false;
        }
        let Some(&line) = self.chosen_row().and_then(|i| self.lines.get(i)) else { return false };
        let (u, dec) = (self.unit, self.decimals);
        let t = scan.tree();
        let s = match line {
            Line::Dir(id) => {
                let n = &t.nodes[id as usize];
                let share = if n.parent == NONE { String::new() } else { format!(" · {} ของโฟลเดอร์แม่", core::percent_text_d(n.value(self.measure), t.nodes[n.parent as usize].value(self.measure), dec)) };
                let what = if n.is(BUILD) {
                    " · build: ลบได้ สร้างใหม่ได้ (Space ติ๊ก)"
                } else if n.is(LINK) {
                    " · ลิงก์: ไม่ได้ตามเข้าไป ไม่นับ ลบไม่ได้จากที่นี่"
                } else if n.is(DENIED) {
                    " · อ่านไม่ได้ทั้งหมด (สิทธิ์ไม่พอ)"
                } else {
                    ""
                };
                format!(
                    "{} · {} (บนดิสก์ {}){share} · {} ไฟล์ {} โฟลเดอร์ · แก้ไข {}{what}",
                    t.path(id).display(),
                    core::size_text_d(n.size, u, dec),
                    core::size_text_d(n.alloc, u, dec),
                    core::thousands(n.files),
                    core::thousands(n.dirs),
                    core::date_text(n.modified, self.offset)
                )
            }
            Line::Files(id) => {
                let n = &t.nodes[id as usize];
                format!("ไฟล์ที่อยู่ใน {} เอง (ไม่นับโฟลเดอร์ย่อย) · {} ไฟล์ · {}", t.path(id).display(), core::thousands(n.own_files), core::size_text_d(n.own_size, u, dec))
            }
        };
        drop(t);
        self.say(&s);
        true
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
    #[cfg_attr(not(test), allow(dead_code))]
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
                    self.cleanable = None;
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
        if done {
            let room = core::size_text(self.freed, Unit::Auto);
            let left = self.scan.as_ref().and_then(|s| core::disk_space(&s.tree().root)).map(|(free, _)| format!(" · ดิสก์ว่าง {}", core::size_text(free, Unit::Auto))).unwrap_or_default();
            self.say(&format!("ลบเสร็จ · ลบไปแล้ว {room}{left}"));
        }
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
        self.set_columns();
        self.fill();
    }

    /// The treemap's tiles: the map root's folders, each with its own folders inside.
    pub fn fill_map(&mut self) {
        let Some(scan) = &self.scan else { return };
        let t = scan.tree();
        let root = if (self.map_root as usize) < t.nodes.len() && (self.map_root == 0 || t.nodes[self.map_root as usize].parent != NONE) { self.map_root } else { 0 };
        let m = self.measure;
        let (u, dec) = (self.unit, self.decimals);
        let tile = |id: u32, kids: Vec<Tile>| {
            let n = &t.nodes[id as usize];
            let more = if m == Measure::Files { format!("{} ไฟล์", core::thousands(n.files)) } else { core::size_text_d(n.value(m), u, dec) };
            Tile::new(format!("d{id}"), n.name.to_string(), n.value(m)).more(more).tiles(kids)
        };
        let files_tile = |id: u32| {
            let n = &t.nodes[id as usize];
            Tile::new("", format!("[ไฟล์ {} ไฟล์]", core::thousands(n.own_files)), n.own_value(m))
        };
        let tiles: Vec<Tile> = t
            .nodes[root as usize]
            .children
            .iter()
            .filter(|&&c| !self.left_out(&t, c))
            .map(|&c| {
                let mut kids: Vec<Tile> = t.nodes[c as usize].children.iter().filter(|&&g| !self.left_out(&t, g)).map(|&g| tile(g, Vec::new())).collect();
                if t.nodes[c as usize].own_value(m) > 0 && !kids.is_empty() {
                    kids.push(files_tile(c));
                }
                tile(c, kids)
            })
            .chain((t.nodes[root as usize].own_value(m) > 0).then(|| files_tile(root)))
            .collect();
        drop(t);
        self.map_root = root;
        let chosen = self.live.treemaps.get(MAP).and_then(|x| x.chosen.clone());
        self.live.treemaps.insert(MAP.into(), Map { tiles, chosen });
    }

    /// Shows the treemap, or the tree again.
    pub fn show_map(&mut self, on: bool) {
        self.map = on;
        if on {
            self.live.hidden.insert(TREE.into());
            self.live.hidden.remove(MAP);
            self.live.focus = None;
            self.fill_map();
        } else {
            self.live.hidden.remove(TREE);
            self.live.hidden.insert(MAP.into());
            self.live.focus = Some(TREE.into());
        }
        self.say_status();
    }

    /// A press on the treemap at (x, y): the tile chosen; pressed twice, gone into.
    fn press_map(&mut self, x: i32, y: i32) -> bool {
        let Some(r) = FORM.rect_live(self.area, &self.live, MAP) else { return false };
        if !r.contains(x, y) {
            return false;
        }
        let Some(map) = self.live.treemaps.get_mut(MAP) else { return true };
        let id = treemap::hit(r, map, x, y);
        map.chosen = id.clone();
        let Some(id) = id else { return true };
        let twice = self.last_map_click.as_ref().is_some_and(|(k, at)| *k == id && at.elapsed() < Duration::from_millis(500));
        self.last_map_click = Some((id.clone(), Instant::now()));
        let node: Option<u32> = id.strip_prefix('d').and_then(|n| n.parse().ok());
        if let Some(n) = node {
            let path = self.scan.as_ref().map(|s| s.tree().path(n).display().to_string()).unwrap_or_default();
            self.say(&path);
            if twice && self.scan.as_ref().is_some_and(|s| !s.tree().nodes[n as usize].children.is_empty()) {
                self.map_root = n;
                self.last_map_click = None;
                self.fill_map();
            }
        }
        true
    }

    /// The treemap one folder out.
    fn map_up(&mut self) {
        let parent = self.scan.as_ref().map(|s| s.tree().nodes[self.map_root as usize].parent).unwrap_or(NONE);
        if parent != NONE {
            self.map_root = parent;
            self.fill_map();
        }
    }

    /// The next folder whose name holds what is looked for (largest first), opened to and chosen.
    pub fn find_next(&mut self) {
        let Some(scan) = &self.scan else { return self.say("ยังไม่ได้สแกน") };
        if self.search.is_empty() {
            return self.ask_find();
        }
        let want = self.search.to_lowercase();
        let t = scan.tree();
        let mut hits: Vec<u32> = (1..t.nodes.len() as u32).filter(|&i| t.nodes[i as usize].parent != NONE && t.nodes[i as usize].name.to_lowercase().contains(&want)).collect();
        hits.sort_by(|a, b| t.nodes[*b as usize].value(self.measure).cmp(&t.nodes[*a as usize].value(self.measure)).then(a.cmp(b)));
        if hits.is_empty() {
            drop(t);
            return self.say(&format!("ไม่พบโฟลเดอร์ที่ชื่อมี \"{}\"", self.search));
        }
        let k = self.found % hits.len();
        let id = hits[k];
        let mut at = t.nodes[id as usize].parent;
        let mut up = Vec::new();
        while at != NONE {
            up.push(at);
            at = t.nodes[at as usize].parent;
        }
        let path = t.path(id).display().to_string();
        let left_out = self.left_out(&t, id);
        drop(t);
        self.found = k + 1;
        if left_out {
            self.hide_empty = false;
            self.min_size = None;
        }
        self.open.extend(up);
        if self.map {
            self.show_map(false);
        }
        self.fill();
        if let Some(i) = self.lines.iter().position(|l| *l == Line::Dir(id)) {
            self.choose(i);
        }
        self.say(&format!("พบ {} จาก {}: {path} (F3 ถัดไป)", k + 1, hits.len()));
    }

    fn ask_find(&mut self) {
        let now = self.search.clone();
        self.live.dialog = Some(Dialog {
            title: "ค้นหาโฟลเดอร์".into(),
            message: "ส่วนของชื่อโฟลเดอร์ เช่น node_modules หรือ เอกสาร (ไม่สนตัวพิมพ์ใหญ่เล็ก)".into(),
            input: Some(Edit::new(&now)),
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("find_ok".into(), "ค้นหา".into())],
            cancel: Some(0),
            ..Dialog::default()
        });
    }

    fn ask_filter(&mut self) {
        let now = self.min_size.map(|m| core::size_text(m, Unit::Auto)).unwrap_or_else(|| "100 MB".into());
        self.live.dialog = Some(Dialog {
            title: "ตัวกรอง".into(),
            message: "แสดงเฉพาะโฟลเดอร์ที่ใหญ่อย่างน้อย (ตามที่เรียงอยู่) เช่น 100 MB, 1.5 GB, 500 KB".into(),
            input: Some(Edit::new(&now)),
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("filter_ok".into(), "กรอง".into())],
            cancel: Some(0),
            ..Dialog::default()
        });
    }

    /// The path a CSV goes to by default: Documents, named for the folder and the day.
    fn export_path(&self) -> PathBuf {
        let docs = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).map(|h| h.join("Documents")).filter(|d| d.is_dir()).unwrap_or_else(std::env::temp_dir);
        let name = self.root().and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "ดิสก์".into());
        let day = core::date_text(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0), self.offset);
        docs.join(format!("รากไผ่ {name} {day}.csv"))
    }

    fn ask_export(&mut self) {
        if self.scan.is_none() {
            return self.say("ยังไม่ได้สแกน");
        }
        let now = self.export_path().display().to_string();
        self.live.dialog = Some(Dialog {
            title: "ส่งออกเป็น CSV".into(),
            message: "บันทึกแถวที่แสดงอยู่ (โฟลเดอร์ที่กางไว้) เป็นไฟล์ CSV เปิดด้วยปล้องไผ่หรือโปรแกรมตารางคำนวณได้".into(),
            input: Some(Edit::new(&now)),
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("export_ok".into(), "บันทึก".into())],
            cancel: Some(0),
            width: 620,
            ..Dialog::default()
        });
    }

    /// The rows shown written as CSV (UTF-8 with its mark, so spreadsheets read Thai): the full
    /// path, the name, bytes, room in bytes, files, folders, the share, the day, the note.
    pub fn export(&mut self, to: &Path) -> std::io::Result<usize> {
        let Some(scan) = &self.scan else { return Ok(0) };
        let t = scan.tree();
        let q = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let mut out = String::from("\u{feff}ที่อยู่,ชื่อ,ขนาด (ไบต์),บนดิสก์ (ไบต์),ไฟล์,โฟลเดอร์,% ของโฟลเดอร์แม่,แก้ไขล่าสุด,หมายเหตุ\r\n");
        let mut n = 0;
        for line in &self.lines {
            let (id, name, size, alloc, files, dirs, whole, part, day) = match *line {
                Line::Dir(id) => {
                    let x = &t.nodes[id as usize];
                    let whole = if id == 0 { x.value(self.measure) } else { t.nodes[x.parent as usize].value(self.measure) };
                    (id, x.name.to_string(), x.size, x.alloc, x.files, x.dirs.to_string(), whole, x.value(self.measure), core::date_text(x.modified, self.offset))
                }
                Line::Files(id) => {
                    let x = &t.nodes[id as usize];
                    (id, format!("[ไฟล์ {} ไฟล์]", x.own_files), x.own_size, x.own_alloc, x.own_files, String::new(), x.value(self.measure), x.own_value(self.measure), String::new())
                }
            };
            let note = match *line {
                Line::Dir(i) if t.nodes[i as usize].is(BUILD) => "build ล้างได้",
                Line::Dir(i) if t.nodes[i as usize].is(LINK) => "ลิงก์",
                Line::Dir(i) if t.nodes[i as usize].is(DENIED) => "อ่านไม่ได้",
                _ => "",
            };
            let path = t.path(id).display().to_string();
            out.push_str(&format!("{},{},{size},{alloc},{files},{dirs},{},{},{}\r\n", q(&path), q(&name), core::percent_text_d(part, whole, 2).trim_end_matches(" %"), day, q(note)));
            n += 1;
        }
        drop(t);
        std::fs::write(to, out)?;
        Ok(n)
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
        self.say_chosen();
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

    /// ช่วยเหลือ > เกี่ยวกับ: what รากไผ่ is, its version, and Phai Studio's own About's words -
    /// who makes it, its website, the terms (the owner, 2026-12-09: "about us ใช้ ของ phai studio
    /// ได้เลย"); a button to the website.
    pub fn about(&mut self) {
        let message = format!(
            "รากไผ่ (Rak Phai) รุ่น {}
ดูว่าพื้นที่ดิสก์หายไปไหน แล้วติ๊กลบโฟลเดอร์ที่ไม่ใช้

สร้างด้วย Phai Studio · phai-studio.monrak.net
Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)
รากไผ่ใช้ได้ฟรีทุกงาน สัญญาอนุญาต MIT
ไผ่ดิจิทัล ให้เป็นวิทยาทาน",
            env!("CARGO_PKG_VERSION")
        );
        self.live.dialog = Some(Dialog {
            title: "เกี่ยวกับรากไผ่".into(),
            message,
            buttons: vec![("about_site".into(), "เว็บไซต์".into()), ("ok".into(), "ตกลง".into())],
            cancel: Some(1),
            ..Dialog::default()
        });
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

impl Rak {
    fn menu_chosen(&mut self, id: &str) {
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
            "export" => self.ask_export(),
            "find" => self.ask_find(),
            "find_next" => self.find_next(),
            "filter_size" => self.ask_filter(),
            "hide_empty" => {
                self.hide_empty = !self.hide_empty;
                self.fill();
            }
            "clear_filter" => {
                self.hide_empty = false;
                self.min_size = None;
                self.fill();
                self.say("ล้างตัวกรองแล้ว แสดงทุกโฟลเดอร์");
            }
            "decimals_0" | "decimals_1" | "decimals_2" => {
                self.decimals = id.as_bytes()[9] - b'0';
                self.fill();
            }
            c if c.starts_with("col_") => {
                if let Some(k) = COLUMNS.iter().position(|x| x.0 == c) {
                    self.cols[k] = !self.cols[k];
                    self.set_columns();
                    self.fill();
                }
            }
            "bar_percent" | "bar_size" => {
                self.bar_size = id == "bar_size";
                self.set_columns();
                self.fill();
            }
            "treemap" => {
                let on = !self.map;
                self.show_map(on);
            }
            "theme_light" => self.live.theme = Theme::LIGHT,
            "theme_dark" => self.live.theme = Theme::DARK,
            "theme_phai" => self.live.theme = Theme::PHAI,
            "expand_1" => self.expand(2),
            "expand_2" => self.expand(3),
            "collapse_all" => self.expand(1),
            "up" => self.to_parent(),
            "help" => self.say("ติ๊กช่องในคอลัมน์ ลบ แล้วกด ลบที่ติ๊กไว้ · เว้นวรรค ติ๊ก · ← → พับ/กาง · Backspace ไปโฟลเดอร์แม่ · F5 สแกนใหม่ · Esc หยุด · Ctrl+B ติ๊กโฟลเดอร์ build"),
            "about" => self.about(),
            _ => {}
        }
    }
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

    fn chose(&mut self, id: &str, _index: usize) {
        if id == TREE {
            self.say_chosen();
        }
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
                "decimals_0" => self.decimals == 0,
                "decimals_1" => self.decimals == 1,
                "decimals_2" => self.decimals == 2,
                "hide_empty" => self.hide_empty,
                "filter_size" => self.min_size.is_some(),
                "treemap" => self.map,
                "bar_percent" => !self.bar_size,
                "bar_size" => self.bar_size,
                c if c.starts_with("col_") => COLUMNS.iter().position(|x| x.0 == c).is_some_and(|k| self.cols[k]),
                "theme_light" => self.live.theme == Theme::LIGHT,
                "theme_dark" => self.live.theme == Theme::DARK,
                "theme_phai" => self.live.theme == Theme::PHAI,
                _ => false,
            };
        }
        Some(items)
    }

    fn menu(&mut self, id: &str) {
        self.menu_chosen(id);
        self.keep_settings();
    }

    fn closing(&mut self) {
        self.keep_settings();
        if let Some(s) = &self.scan {
            s.stop();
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
            "about_site" => {
                const SITE: &str = "https://phai-studio.monrak.net";
                #[cfg(windows)]
                let r = std::process::Command::new("explorer.exe").arg(SITE).spawn();
                #[cfg(not(windows))]
                let r = std::process::Command::new("xdg-open").arg(SITE).spawn();
                if let Err(e) = r {
                    self.say(&format!("เปิด {SITE} ไม่ได้: {e}"));
                }
            }
            "find_ok" => {
                self.search = d.input.map(|e| e.text.trim().to_string()).unwrap_or_default();
                self.found = 0;
                if !self.search.is_empty() {
                    self.find_next();
                }
            }
            "filter_ok" => {
                let typed = d.input.map(|e| e.text).unwrap_or_default();
                match core::parse_size(&typed) {
                    Some(m) => {
                        self.min_size = Some(m);
                        self.fill();
                        self.say(&format!("แสดงเฉพาะโฟลเดอร์ที่ใหญ่อย่างน้อย {} (ค้นหา > ล้างตัวกรอง)", core::size_text(m, Unit::Auto)));
                    }
                    None => self.say(&format!("\"{}\" ไม่ใช่ขนาด: พิมพ์เช่น 100 MB หรือ 1.5 GB", typed.trim())),
                }
            }
            "export_ok" => {
                let typed = d.input.map(|e| e.text).unwrap_or_default();
                let to = PathBuf::from(typed.trim().trim_matches('"'));
                match self.export(&to) {
                    Ok(n) => self.say(&format!("บันทึก {} แถวไว้ที่ {}", core::thousands(n as u64), to.display())),
                    Err(e) => self.say(&format!("บันทึก {} ไม่ได้: {e}", to.display())),
                }
            }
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
            ListHit::Head(k) => match self.column_kind(k) {
                Some(0) => self.set_measure(Measure::Size),
                Some(2) => self.set_measure(Measure::Alloc),
                Some(3) => self.set_measure(Measure::Files),
                _ => {}
            },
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
            Key::Backspace if self.map => self.map_up(),
            Key::Backspace => self.to_parent(),
            Key::Escape => {
                if let Some(s) = &self.scan {
                    s.stop();
                }
            }
            _ => {}
        }
    }

    fn pointer(&mut self, p: Pointer) -> bool {
        const LEFT: u32 = 0x110;
        match p {
            Pointer::Down(x, y, LEFT) if self.map => self.press_map(x, y),
            _ => false,
        }
    }

    fn paint(&mut self, _p: &mut dyn Painter, area: Rect) {
        self.area = area;
    }

    fn order(&mut self) -> Option<Order> {
        self.order.take()
    }

}

#[cfg(test)]
mod tests;
