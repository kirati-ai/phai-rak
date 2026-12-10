use super::*;
use std::fs;

fn place(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("phai-rak-app-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn file(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

fn scanned(root: &Path) -> Rak {
    let mut r = Rak::new();
    r.scan(root);
    while r.scan.as_ref().unwrap().ended().is_none() {
        std::thread::sleep(Duration::from_millis(10));
    }
    r.tick();
    r
}

fn row_of(r: &Rak, name: &str) -> usize {
    let l = &r.live().lists[TREE];
    l.rows.iter().position(|x| x.words == name).unwrap_or_else(|| panic!("{name} in {:?}", l.rows.iter().map(|x| &x.words).collect::<Vec<_>>()))
}

/// The tree as shown: the root open, its folders the largest first, its own files last; a fold
/// opens a folder; the root has no tick box, a link none either.
#[test]
fn the_tree_largest_first_with_tick_boxes() {
    let root = place("tree");
    file(&root.join("small/a"), 10);
    file(&root.join("big/b"), 100_000);
    file(&root.join("big/inner/c"), 5);
    file(&root.join("loose.txt"), 3);
    let mut r = scanned(&root);
    let l = &r.live().lists[TREE];
    let words: Vec<&str> = l.rows.iter().map(|x| x.words.as_str()).collect();
    assert_eq!(words[1..], ["big", "small", "[ไฟล์ 1 ไฟล์]"], "largest first, the root's own files last");
    assert_eq!(l.rows[0].check, None, "the folder scanned cannot be ticked");
    assert_eq!(l.rows[1].check, Some(false));
    assert_eq!(l.rows[1].fold, Some(false), "big has folders under it, closed");
    assert_eq!(l.rows[1].depth, 1);
    assert!(l.rows[1].meter.unwrap() > 0.9, "big is most of the root");
    r.list_part(TREE, ListHit::Fold(1));
    assert_eq!(r.live().lists[TREE].rows[2].words, "inner", "opened: its folder under it");
    assert_eq!(r.live().lists[TREE].rows[2].depth, 2);
    let _ = fs::remove_dir_all(&root);
}

/// Ticking: a folder ticked shows ticked with all under it; ticking a folder takes in those ticked
/// under it; the foot sums what is ticked; Space ticks the row chosen; the build folders are
/// ticked at once; deleting asks first, then deletes only what is ticked and the tree follows.
#[test]
fn tick_then_delete_what_is_ticked() {
    let root = place("delete");
    file(&root.join("app/Cargo.toml"), 50);
    file(&root.join("app/target/debug/app.exe"), 200_000);
    file(&root.join("app/src/main.rs"), 70);
    file(&root.join("web/package.json"), 20);
    file(&root.join("web/node_modules/x/index.js"), 30_000);
    file(&root.join("photos/a.jpg"), 90_000);
    let mut r = scanned(&root);
    r.expand(3);
    let photos = row_of(&r, "photos");
    r.list_part(TREE, ListHit::Check(photos));
    assert_eq!(r.ticked_sum().0, 1);
    assert!(r.live().text["ticked"].starts_with("ติ๊กไว้ 1 โฟลเดอร์"), "{}", r.live().text["ticked"]);
    assert!(!r.live().hidden.contains("delete_button"), "the button shows when something is ticked");
    r.list_part(TREE, ListHit::Check(row_of(&r, "photos")));
    assert_eq!(r.ticked_sum().0, 0, "again: unticked");
    assert!(r.live().hidden.contains("delete_button"));

    // a folder inside, then the folder around it: one tick, the inner shown ticked with it
    r.list_part(TREE, ListHit::Check(row_of(&r, "debug")));
    r.list_part(TREE, ListHit::Check(row_of(&r, "target")));
    assert_eq!(r.ticked.len(), 1, "target takes debug in");
    assert_eq!(r.live().lists[TREE].rows[row_of(&r, "debug")].check, Some(true), "shown ticked as part of target");
    r.list_part(TREE, ListHit::Check(row_of(&r, "debug")));
    assert_eq!(r.ticked.len(), 1, "a tick inside one ticked changes nothing");
    r.menu("untick_all");
    assert!(r.ticked.is_empty());

    // Space ticks the row chosen
    let i = row_of(&r, "photos");
    r.live_mut().lists.get_mut(TREE).unwrap().chosen = Some(i);
    r.key(Key::Char(' '));
    assert_eq!(r.ticked.len(), 1);
    r.key(Key::Char(' '));
    assert!(r.ticked.is_empty());

    // the build folders, then delete: asked first
    r.menu("tick_build");
    assert_eq!(r.ticked.len(), 2, "target and node_modules");
    let before = r.scan.as_ref().unwrap().tree().nodes[0].alloc;
    let (_, room) = r.ticked_sum();
    r.menu("delete_ticked");
    let d = r.live().dialog.clone().expect("asked first");
    assert!(d.message.contains("นำกลับมาไม่ได้"), "it says it is for good: {}", d.message);
    assert!(root.join("app/target").exists(), "nothing deleted before the answer");
    r.live_mut().dialog = None;
    r.dialog_closed("delete_ok", d);
    r.wait_deleted();
    assert!(!root.join("app/target").exists() && !root.join("web/node_modules").exists());
    assert!(root.join("app/src/main.rs").exists() && root.join("photos/a.jpg").exists(), "nothing else");
    assert!(r.ticked.is_empty());
    assert_eq!(r.freed, room);
    assert_eq!(r.scan.as_ref().unwrap().tree().nodes[0].alloc, before - room, "the tree follows");
    assert!(r.live().lists[TREE].rows.iter().all(|x| x.words != "target"), "gone from the rows");
    assert!(r.said.contains("ลบไปแล้ว"), "{}", r.said);
    let _ = fs::remove_dir_all(&root);
}

/// Cancel deletes nothing; a folder not there is said, not scanned.
#[test]
fn what_if_cancelled_or_not_there() {
    let root = place("cancel");
    file(&root.join("keep/a"), 10);
    let mut r = scanned(&root);
    r.list_part(TREE, ListHit::Check(row_of(&r, "keep")));
    r.ask_delete();
    let d = r.live_mut().dialog.take().unwrap();
    r.dialog_closed("cancel", d);
    assert!(root.join("keep/a").exists());
    assert_eq!(r.ticked.len(), 1, "still ticked");
    r.scan(&root.join("no-such"));
    assert!(r.said.contains("ไม่พบโฟลเดอร์"));
    assert_eq!(r.ticked.len(), 1, "the scan before stays");
    let _ = fs::remove_dir_all(&root);
}

/// Every row of every menu does something (none falls through unheard), before and after a scan.
#[test]
fn every_menu_row_is_heard() {
    let root = place("menus");
    file(&root.join("a/b/c"), 10);
    let ids: Vec<String> = ["file", "delete", "view", "help"].iter().flat_map(|m| crate::rak_ui::menu_named(m, false).unwrap()).filter(|i| !i.id.is_empty()).map(|i| i.id).collect();
    assert!(ids.len() >= 25, "{ids:?}");
    let handled = include_str!("../rak.rs");
    for id in &ids {
        assert!(handled.contains(&format!("\"{id}\"")), "{id} has no answer in rak.rs");
    }
    let mut empty = Rak::new();
    let mut r = scanned(&root);
    for id in ids.iter().filter(|i| !matches!(i.as_str(), "close" | "open_location" | "rescan" | "stop")) {
        empty.menu(id);
        r.menu(id);
        r.live_mut().dialog = None;
    }
    r.menu("theme_dark");
    assert_eq!(r.live().theme, Theme::DARK);
    assert!(r.menu_named("view").unwrap().iter().any(|m| m.id == "theme_dark" && m.checked), "the theme in force is marked");
    assert!(!r.menu_named("drive").unwrap().is_empty(), "this machine's drives");
    let _ = fs::remove_dir_all(&root);
}

/// ค้นหา opens the folders down to a match and chooses it, F3 the next; the filters leave out
/// what is small or empty (the root never); columns come and go with their cells; decimals.
#[test]
fn find_filter_columns_and_decimals() {
    let root = place("find");
    file(&root.join("a/deep/node_modules/x"), 5000);
    file(&root.join("b/node_modules/y"), 9000);
    file(&root.join("c/tiny"), 1);
    fs::create_dir_all(root.join("empty")).unwrap();
    let mut r = scanned(&root);
    r.menu("col_percent"); // hidden at first: shown for this test
    r.search = "NODE_mod".into();
    r.find_next();
    let l = &r.live().lists[TREE];
    let chosen = l.chosen.map(|i| l.rows[i].words.clone());
    assert_eq!(chosen.as_deref(), Some("node_modules"));
    assert!(r.said.starts_with("พบ 1 จาก 2"), "{}", r.said);
    assert!(r.said.contains(&format!("b{}node_modules", std::path::MAIN_SEPARATOR)), "the largest first: {}", r.said);
    r.menu("find_next");
    assert!(r.said.contains("deep"), "F3: the next: {}", r.said);
    assert!(r.live().lists[TREE].rows.iter().any(|x| x.words == "deep"), "opened down to it");
    r.menu("find_next");
    assert!(r.said.starts_with("พบ 1 จาก 2"), "round again: {}", r.said);
    r.search = "ไม่มีแน่นอน".into();
    r.find_next();
    assert!(r.said.contains("ไม่พบ"));

    let names = |r: &Rak| r.live().lists[TREE].rows.iter().filter(|x| x.depth == 1).map(|x| x.words.clone()).collect::<Vec<_>>();
    r.expand(1);
    r.expand(2);
    assert!(names(&r).contains(&"empty".to_string()));
    r.menu("hide_empty");
    assert!(!names(&r).contains(&"empty".to_string()), "empty left out");
    r.dialog_closed("filter_ok", Dialog { input: Some(Edit::new("5 KB")), ..Dialog::default() });
    let shown = names(&r);
    assert!(shown.contains(&"a".to_string()) && !shown.contains(&"c".to_string()), "c takes one cluster (4 KB), less than 5 KB: {shown:?} {}", r.said);
    r.dialog_closed("filter_ok", Dialog { input: Some(Edit::new("lots")), ..Dialog::default() });
    assert!(r.said.contains("ไม่ใช่ขนาด"));
    r.menu("clear_filter");
    assert_eq!(names(&r).len(), 4);

    // a column away: the header and every row lose it; the header's sort follows
    let cols = |r: &Rak| r.live().lists[TREE].columns.iter().map(|c| c.words.clone()).collect::<Vec<_>>();
    assert_eq!(cols(&r).len(), 9);
    r.menu("col_size");
    assert_eq!(cols(&r).len(), 8);
    assert!(!cols(&r).contains(&"ขนาด".to_string()));
    assert!(r.live().lists[TREE].rows.iter().all(|x| x.cells.len() == 7));
    assert_eq!(r.live().lists[TREE].sort, Some((2, true)), "บนดิสก์ now after the name and ลบ");
    r.list_part(TREE, ListHit::Head(3));
    assert_eq!(r.measure, Measure::Files, "after ชื่อ, ลบ, บนดิสก์: ไฟล์");
    r.menu("col_size");
    assert_eq!(cols(&r).len(), 9);
    r.menu("decimals_2");
    assert!(r.live().lists[TREE].rows[0].cells[0].contains(".00 KB") || r.live().lists[TREE].rows[0].cells[0].matches('.').count() == 1, "{:?}", r.live().lists[TREE].rows[0].cells);
    assert!(r.live().lists[TREE].rows[0].cells[5].ends_with(".00 %"), "{:?}", r.live().lists[TREE].rows[0].cells);
    r.menu("decimals_0");
    assert_eq!(r.live().lists[TREE].rows[0].cells[5], "100 %");
    let _ = fs::remove_dir_all(&root);
}

/// The rows shown, as CSV: a header, a line a row, Thai and commas kept whole.
#[test]
fn export_the_rows_as_csv() {
    let root = place("csv");
    file(&root.join("รูป, ปี 2569/a.jpg"), 3000);
    file(&root.join("app/Cargo.toml"), 10);
    file(&root.join("app/target/x"), 10);
    let mut r = scanned(&root);
    r.expand(3);
    let to = root.join("out.csv");
    let n = r.export(&to).unwrap();
    assert_eq!(n, r.lines.len());
    let text = fs::read_to_string(&to).unwrap();
    assert!(text.starts_with("\u{feff}ที่อยู่,ชื่อ,"));
    assert_eq!(text.lines().count(), n + 1);
    assert!(text.contains("\"รูป, ปี 2569\""), "a comma in a name: quoted");
    assert!(text.lines().any(|l| l.contains("target") && l.ends_with("build ล้างได้")));
    assert!(text.lines().nth(1).unwrap().contains(",100.00,"), "the root is all of itself");
    r.dialog_closed("export_ok", Dialog { input: Some(Edit::new(&root.join("no-such-folder/x.csv").display().to_string())), ..Dialog::default() });
    assert!(r.said.contains("ไม่ได้"), "{}", r.said);
    let _ = fs::remove_dir_all(&root);
}

/// The treemap: the root's folders as tiles with theirs inside; a press chooses, a second goes
/// into it, Backspace back out; the tree comes back.
#[test]
fn the_treemap_goes_in_and_out() {
    let root = place("map");
    file(&root.join("big/one/x"), 80_000);
    file(&root.join("big/two/y"), 40_000);
    file(&root.join("small/z"), 9_000);
    let mut r = scanned(&root);
    r.menu("treemap");
    assert!(r.map && r.live().hidden.contains(TREE) && !r.live().hidden.contains(MAP));
    let m = r.live().treemaps[MAP].clone();
    assert_eq!(m.tiles.iter().map(|t| t.words.as_str()).collect::<Vec<_>>(), ["big", "small"]);
    assert_eq!(m.tiles[0].tiles.len(), 2, "big's folders inside it");
    let area = Rect::new(0, 0, FORM.size[0], FORM.size[1]);
    let mr = FORM.rect_live(area, r.live(), MAP).unwrap();
    let place = treemap::places(mr, &m).into_iter().find(|(p, _)| p == &vec![0]).unwrap().1;
    let (x, y) = (place.x + 4, place.y + 6);
    assert!(r.pointer(Pointer::Down(x, y, 0x110)));
    assert!(r.live().treemaps[MAP].chosen.as_deref().is_some_and(|c| c.starts_with('d')));
    assert!(r.said.ends_with("big"), "{}", r.said);
    r.pointer(Pointer::Down(x, y, 0x110));
    assert_eq!(r.live().treemaps[MAP].tiles.iter().map(|t| t.words.as_str()).collect::<Vec<_>>(), ["one", "two"], "gone into big");
    r.key(Key::Backspace);
    assert_eq!(r.live().treemaps[MAP].tiles.len(), 2);
    assert_eq!(r.map_root, 0);
    r.key(Key::Backspace);
    assert_eq!(r.map_root, 0, "the root: no further out");
    r.menu("treemap");
    assert!(!r.map && !r.live().hidden.contains(TREE) && r.live().hidden.contains(MAP));
    let _ = fs::remove_dir_all(&root);
}

/// The tick boxes in their own column after โฟลเดอร์, a ticked row washed; with that column
/// hidden the boxes go back beside the fold.
#[test]
fn the_tick_column_after_size() {
    let root = place("tickcol");
    file(&root.join("a/x"), 5000);
    let mut r = scanned(&root);
    r.expand(2);
    let l = &r.live().lists[TREE];
    let words: Vec<&str> = l.columns.iter().map(|c| c.words.as_str()).collect();
    let k = words.iter().position(|w| *w == "ลบ").unwrap();
    assert_eq!(words[k - 1], "ขนาด", "right after ขนาด: {words:?}");
    assert!(l.columns[k].check);
    let area = Rect::new(0, 0, FORM.size[0], FORM.size[1]);
    let lr = FORM.rect_live(area, r.live(), TREE).unwrap();
    let col = phai_surface::list::column_rects(lr, l)[k];
    let a = l.rows.iter().position(|x| x.words == "a").unwrap();
    let y = lr.y + phai_surface::list::HEAD_H + a as i32 * phai_surface::list::DETAIL_H + 10;
    assert_eq!(phai_surface::list::hit_part(lr, l, col.x + col.w / 2, y), Some(ListHit::Check(a)));
    r.list_part(TREE, ListHit::Check(a));
    assert_eq!(r.live().lists[TREE].rows[a].check, Some(true));
    r.menu("col_tick");
    assert!(!r.live().lists[TREE].columns.iter().any(|c| c.check), "hidden: back beside the fold");
    assert_eq!(r.live().lists[TREE].rows[a].check, Some(true), "still ticked");
    let _ = fs::remove_dir_all(&root);
}

/// Once the scan ends the foot helps: what can be cleaned with a button that ticks it, and the
/// folder chosen told whole (where, how large, its share, what it is).
#[test]
fn the_foot_helps_once_the_scan_ends() {
    let root = place("foot");
    file(&root.join("app/Cargo.toml"), 10);
    file(&root.join("app/target/x"), 50_000);
    file(&root.join("photos/a.jpg"), 9_000);
    let mut r = scanned(&root);
    assert!(!r.live().hidden.contains("suggest_button"), "the button is there");
    assert!(r.live().hidden.contains("delete_button"));
    let words = r.live().text.get("ticked").cloned().unwrap_or_default();
    assert!(words.contains("ล้างได้ 1 โฟลเดอร์"), "{words}");
    let suggest = FORM.controls.iter().find(|c| c.id == "suggest_button").unwrap();
    r.clicked(suggest);
    assert_eq!(r.ticked.len(), 1);
    assert!(r.live().hidden.contains("suggest_button") && !r.live().hidden.contains("delete_button"), "ticked: now the delete button");
    r.menu("untick_all");
    assert!(!r.live().hidden.contains("suggest_button"), "back");
    r.expand(2);
    let i = row_of(&r, "photos");
    r.live_mut().lists.get_mut(TREE).unwrap().chosen = Some(i);
    r.chose(TREE, i);
    assert!(r.said.contains("photos") && r.said.contains("ของโฟลเดอร์แม่") && r.said.contains("1 ไฟล์"), "{}", r.said);
    let i = row_of(&r, "target");
    r.live_mut().lists.get_mut(TREE).unwrap().chosen = Some(i);
    r.chose(TREE, i);
    assert!(r.said.contains("build: ลบได้"), "{}", r.said);
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn frame_time() {
    let mut r = Rak::new();
    r.scan(Path::new(r"D:\Project.Rust\phai-studio"));
    while r.scan.as_ref().unwrap().ended().is_none() {
        std::thread::sleep(Duration::from_millis(20));
    }
    r.tick();
    r.expand(2);
    let mut c = phai_display::canvas::Canvas::new(1100, 700);
    let mut look = phai_ui::drawn::new_look();
    let mut time = |r: &mut Rak, what: &str| {
        phai_ui::drawn::render(&mut c, &mut look, r, None);
        let a = Instant::now();
        for _ in 0..5 {
            phai_ui::drawn::render(&mut c, &mut look, r, None);
        }
        eprintln!("{what}: {:?} a frame", a.elapsed() / 5);
    };
    time(&mut r, "all");
    r.live_mut().menu = phai_ui::drawn::Program::menu_named(&r, "view").map(|items| phai_surface::Menu::from_bar(items, "view", Rect::new(220, 0, 60, 32)));
    time(&mut r, "view menu open");
    r.live_mut().menu = None;
    for id in ["tree", "menubar", "status", "ticked", "delete_button", "suggest_button", "foot_line"] {
        r.live_mut().hidden.insert(id.into());
        time(&mut r, &format!("without {id} too"));
    }
}

/// The bar column says the share in percent or the size itself, as chosen; the bar stays the share.
#[test]
fn the_bar_says_percent_or_size() {
    let root = place("bar");
    file(&root.join("a/x"), 300_000);
    file(&root.join("b/y"), 100_000);
    let mut r = scanned(&root);
    r.menu("col_percent"); // hidden at first: shown for this test
    r.expand(2);
    let k = |r: &Rak| r.live().lists[TREE].columns.iter().position(|c| c.words.contains("โฟลเดอร์แม่")).unwrap();
    let cell = |r: &Rak, name: &str| {
        let l = &r.live().lists[TREE];
        l.rows.iter().find(|x| x.words == name).unwrap().cells[k(r) - 1].clone()
    };
    assert!(cell(&r, "a").ends_with('%'), "{}", cell(&r, "a"));
    let bar = r.live().lists[TREE].rows.iter().find(|x| x.words == "a").unwrap().meter;
    r.menu("bar_size");
    assert!(cell(&r, "a").ends_with("KB"), "{}", cell(&r, "a"));
    assert_eq!(r.live().lists[TREE].columns[k(&r)].words, "ส่วนของโฟลเดอร์แม่");
    assert!(r.live().lists[TREE].columns[k(&r)].units, "inked by unit too");
    assert_eq!(r.live().lists[TREE].rows.iter().find(|x| x.words == "a").unwrap().meter, bar, "the bar still the share");
    r.set_measure(Measure::Files);
    assert_eq!(cell(&r, "a"), "1 ไฟล์");
    r.set_measure(Measure::Alloc);
    r.menu("bar_percent");
    assert!(cell(&r, "a").ends_with('%'));
    let _ = fs::remove_dir_all(&root);
}

/// The choices kept and taken back: what is not understood stays as it was; a folder no longer
/// there is not scanned.
#[test]
fn the_choices_are_remembered() {
    let root = place("remember");
    file(&root.join("a/x"), 10);
    let ini = root.join("cfg/phai-rak.ini");
    let (mut r, folder) = Rak::remembered(ini.clone());
    assert_eq!(folder, None, "nothing kept yet");
    r.scan(&root);
    r.menu("theme_dark");
    r.menu("by_files");
    r.menu("unit_mb");
    r.menu("decimals_2");
    r.menu("bar_size");
    r.menu("col_note");
    r.menu("hide_empty");
    r.dialog_closed("filter_ok", Dialog { input: Some(Edit::new("1 MB")), ..Dialog::default() });
    r.closing();
    let text = fs::read_to_string(&ini).unwrap();
    assert!(text.contains("theme = dark") && text.contains("columns = col_size,col_tick,col_alloc,col_files,col_dirs,col_modified
"), "{text}");
    let (back, folder) = Rak::remembered(ini.clone());
    assert_eq!(back.live().theme, Theme::DARK);
    assert_eq!((back.measure, back.unit, back.decimals, back.bar_size, back.hide_empty), (Measure::Files, Unit::Mb, 2, true, true));
    assert_eq!(back.min_size, Some(1 << 20));
    assert!(!back.cols[7] && back.cols[0]);
    assert!(!back.live().lists[TREE].columns.iter().any(|c| c.words == "หมายเหตุ"), "the header follows");
    assert_eq!(folder.as_deref(), Some(root.as_path()));
    // nonsense, a folder gone
    let mut odd = Rak::new();
    let f = odd.take_settings("theme = rainbow\ndecimals = 9\nunit = parsec\nfolder = Z:\not\there\nno equals sign\n");
    assert_eq!((odd.live().theme, odd.decimals, odd.unit, f), (Theme::LIGHT, 2, Unit::Auto, None));
    // tests and pictures keep nothing
    Rak::new().keep_settings();
    let _ = fs::remove_dir_all(&root);
}

/// The bar is behind the column sorted by, and moves with the sort.
#[test]
fn the_bar_behind_the_sorted_column() {
    let root = place("barcol");
    file(&root.join("a/x"), 10);
    let mut r = scanned(&root);
    let meters = |r: &Rak| r.live().lists[TREE].columns.iter().filter(|c| c.meter).map(|c| c.words.clone()).collect::<Vec<_>>();
    assert_eq!(meters(&r), ["บนดิสก์"]);
    r.menu("by_size");
    assert_eq!(meters(&r), ["ขนาด"]);
    r.menu("by_files");
    assert_eq!(meters(&r), ["ไฟล์"]);
    r.menu("col_files");
    assert!(meters(&r).is_empty(), "its column hidden: no bar");
    let _ = fs::remove_dir_all(&root);
}

/// A longer bar is a larger folder, wherever it is in the tree (bars are shares of everything
/// scanned; a folder's bar never longer than its parent's).
#[test]
fn a_longer_bar_is_a_larger_folder() {
    let root = place("bars");
    file(&root.join("big/inner/x"), 300_000);
    file(&root.join("big/y"), 10_000);
    file(&root.join("other/z"), 400_000);
    let mut r = scanned(&root);
    r.expand(3);
    let l = &r.live().lists[TREE];
    let bar = |name: &str| l.rows.iter().find(|x| x.words == name).unwrap().meter.unwrap();
    assert!(bar("inner") < bar("big"), "a folder's bar never longer than its parent's");
    assert!(bar("other") > bar("big"), "larger, longer");
    assert!((bar("other") + bar("big") - 1.0).abs() < 0.05);
    let _ = fs::remove_dir_all(&root);
}

/// ช่วยเหลือ > เกี่ยวกับ: the name, the version, who makes it and the terms, as Phai Studio's About.
#[test]
fn about_says_who_and_what() {
    let mut r = Rak::new();
    r.menu("about");
    let d = r.live().dialog.clone().expect("a dialog");
    assert!(d.title.contains("รากไผ่"));
    for w in [env!("CARGO_PKG_VERSION"), "Monrak Net", "phai-studio.monrak.net", "MIT"] {
        assert!(d.message.contains(w), "{w}: {}", d.message);
    }
    assert_eq!(d.buttons.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["about_site", "ok"]);
}
