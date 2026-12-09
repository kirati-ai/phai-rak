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
