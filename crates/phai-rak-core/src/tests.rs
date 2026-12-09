use super::*;
use std::fs;

/// A fresh folder of the test's own under the system's temp folder.
fn place(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("phai-rak-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn file(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

fn find(t: &Tree, path: &[&str]) -> u32 {
    let mut at = 0u32;
    for name in path {
        at = *t.nodes[at as usize].children.iter().find(|&&c| &*t.nodes[c as usize].name == *name).unwrap_or_else(|| panic!("{name} under {}", t.nodes[at as usize].name));
    }
    at
}

/// Sizes, files and folders summed up the tree; each folder's own files apart; the room in whole
/// clusters; a project's build folder known; Thai names; paths past 260 letters.
#[test]
fn a_folder_is_read_into_its_tree() {
    let root = place("tree");
    file(&root.join("a.txt"), 10);
    file(&root.join("โครงการ/Cargo.toml"), 100);
    file(&root.join("โครงการ/target/debug/big.bin"), 5000);
    file(&root.join("โครงการ/src/main.rs"), 300);
    file(&root.join("other/target/x"), 7);
    fs::create_dir_all(root.join("empty")).unwrap();
    // a path past 260 letters
    let mut deep = root.join("deep");
    for _ in 0..12 {
        deep.push("ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่ไผ่");
    }
    assert!(deep.to_string_lossy().chars().count() > 260);
    file(&deep.join("leaf.txt"), 1);

    let t = Scan::start(&root, 4).wait();
    let c = t.cluster;
    assert!(c >= 512, "the disk's cluster: {c}");
    let r = &t.nodes[0];
    assert_eq!(r.size, 10 + 100 + 5000 + 300 + 7 + 1);
    assert_eq!(r.files, 6);
    assert_eq!(r.own_files, 1, "a.txt alone is the root's own");
    assert_eq!(r.alloc, round_up(10, c) + round_up(100, c) + round_up(5000, c) + round_up(300, c) + round_up(7, c) + round_up(1, c));
    let p = find(&t, &["โครงการ"]);
    assert_eq!(t.nodes[p as usize].size, 5400);
    assert_eq!(t.nodes[p as usize].dirs, 3, "target, debug, src");
    let target = find(&t, &["โครงการ", "target"]);
    assert!(t.nodes[target as usize].is(BUILD), "target beside a Cargo.toml is a build's");
    assert!(!t.nodes[find(&t, &["other", "target"]) as usize].is(BUILD), "a target with no Cargo.toml beside it is not");
    assert_eq!(t.build_folders(), vec![target]);
    assert_eq!(t.path(target), root.join("โครงการ").join("target"));
    assert_eq!(t.depth(target), 2);
    assert!(t.nodes.iter().all(|n| n.is(READ) && !n.is(DENIED)), "every folder read");
    assert_eq!(t.nodes[find(&t, &["empty"]) as usize].size, 0);
    assert_eq!(t.sorted_children(0, Measure::Size)[0], p, "the largest first");
    assert_eq!(t.largest_files()[0].0, 5000);
    assert!(t.largest_files()[0].1.ends_with("big.bin"));
    assert!(r.modified > 1_700_000_000, "the newest change is known");
    // the build folder deleted: its sums leave every folder above it, nothing else changes
    let mut t = t;
    let before = (t.nodes[0].size, t.nodes[0].files, t.nodes[0].dirs);
    assert!(t.is_under(find(&t, &["โครงการ", "target", "debug"]), target) && !t.is_under(p, target));
    t.take_away(target);
    assert_eq!((t.nodes[0].size, t.nodes[0].files, t.nodes[0].dirs), (before.0 - 5000, before.1 - 1, before.2 - 2));
    assert_eq!(t.nodes[p as usize].size, 400);
    assert!(!t.nodes[p as usize].children.contains(&target));
    t.take_away(target);
    assert_eq!(t.nodes[p as usize].size, 400, "twice: nothing more");
    t.take_away(0);
    assert_eq!(t.nodes[0].size, before.0 - 5000, "the root stays");
    let _ = fs::remove_dir_all(&root);
}

/// A folder that is not there: marked and counted, no panic; a link back up is never followed.
#[test]
fn what_if_it_cannot_be_read_or_leads_back() {
    let gone = std::env::temp_dir().join("phai-rak-no-such-folder-here");
    let t = Scan::start(&gone, 2).wait();
    assert!(t.nodes[0].is(DENIED));
    assert_eq!(t.errors, 1);

    let root = place("link");
    file(&root.join("in/x.bin"), 50);
    // a junction (Windows) or a symbolic link (Linux) back to the root
    #[cfg(windows)]
    let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(root.join("in/back")).arg(&root).output().map(|o| o.status.success()).unwrap_or(false);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&root, root.join("in/back")).is_ok();
    #[cfg(not(any(windows, unix)))]
    let made = false;
    let t = Scan::start(&root, 4).wait();
    assert_eq!(t.nodes[0].size, 50, "the link adds nothing");
    if made {
        let back = find(&t, &["in", "back"]);
        assert!(t.nodes[back as usize].is(LINK) && t.nodes[back as usize].children.is_empty(), "shown, not followed");
    }
    let _ = fs::remove_dir_all(&root);
}

/// Thousands of folders: read by many threads, every one counted once; stopped half way, what
/// was read stays and ends; the largest kept are only a hundred.
#[test]
fn many_folders_and_a_stop() {
    let root = place("many");
    for i in 0..40 {
        for j in 0..50 {
            file(&root.join(format!("d{i}/e{j}/f.bin")), 1 + i * 50 + j);
        }
    }
    let t = Scan::start(&root, 8).wait();
    assert_eq!(t.nodes.len(), 1 + 40 + 40 * 50);
    assert_eq!(t.nodes[0].files, 2000);
    assert_eq!(t.nodes[0].dirs, 2040);
    assert_eq!(t.nodes[0].size, (1..=2000u64).sum::<u64>());
    assert_eq!(t.largest.len(), LARGEST);
    assert_eq!(t.largest_files()[0].0, 2000);
    assert_eq!(t.largest_files()[99].0, 1901, "the hundred largest, no other");

    let s = Scan::start(&root, 2);
    s.stop();
    let t = s.wait();
    assert!(t.nodes[0].files <= 2000, "stopped: what was read, no more");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn numbers_sizes_and_days_as_people_read_them() {
    assert_eq!(thousands(2_141_096), "2,141,096");
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(size_text(69_148_000_000, Unit::Auto), "64.4 GB");
    assert_eq!(size_text(892_928, Unit::Auto), "872.0 KB");
    assert_eq!(size_text(0, Unit::Auto), "0.0 KB");
    assert_eq!(size_text(5 * 1024 * 1024 * 1024 * 1024, Unit::Auto), "5.0 TB");
    assert_eq!(size_text(69_138_000_000, Unit::Mb), "65,935 MB");
    assert_eq!(size_text(1536, Unit::Kb), "2 KB");
    assert_eq!(percent_text(458, 1000), "45.8 %");
    assert_eq!(percent_text(5, 0), "0.0 %");
    assert_eq!(date_text(0, 0), "");
    assert_eq!(date_text(1_796_774_400, 0), "2026-12-09");
    assert_eq!(date_text(1_796_774_400 - 1, 7 * 3600), "2026-12-09", "Bangkok: 7 hours ahead");
    assert_eq!(date_text(951_782_400, 0), "2000-02-29", "a leap day");
    assert_eq!(size_text_d(69_148_000_000, Unit::Auto, 0), "64 GB");
    assert_eq!(size_text_d(69_148_000_000, Unit::Auto, 2), "64.40 GB");
    assert_eq!(size_text_d(69_138_000_000, Unit::Mb, 2), "65,935.13 MB");
    assert_eq!(size_text_d(5_000_000_000_000, Unit::Gb, 0), "4,657 GB");
    assert_eq!(percent_text_d(458, 1000, 0), "46 %");
    assert_eq!(percent_text_d(458, 1000, 2), "45.80 %");
    assert_eq!(parse_size("100 MB"), Some(100 * 1024 * 1024));
    assert_eq!(parse_size("1.5gb"), Some(1_610_612_736));
    assert_eq!(parse_size("500k"), Some(512_000));
    assert_eq!(parse_size("2,048"), Some(2048));
    assert_eq!(parse_size("1 TB"), Some(1 << 40));
    assert_eq!(parse_size("ร้อยเมก"), None);
    assert_eq!(parse_size("12 parsecs"), None);
    assert_eq!(parse_size(""), None);
    assert_eq!(round_up(1, 4096), 4096);
    assert_eq!(round_up(0, 4096), 0);
    assert_eq!(round_up(8192, 4096), 8192);
}

/// Deleting a ticked folder: read-only files go too; a link inside is taken away, what it leads
/// to stays; a link itself, a file or a folder not there is refused.
#[test]
fn a_folder_is_deleted_for_good_and_what_links_lead_to_stays() {
    let root = place("delete");
    let keep = root.join("keep");
    file(&keep.join("precious.txt"), 9);
    let gone = root.join("target");
    file(&gone.join("a/b/c.bin"), 100);
    let ro = gone.join("a/readonly.pack");
    file(&ro, 10);
    let mut perm = fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&ro, perm).unwrap();
    #[cfg(windows)]
    let linked = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(gone.join("to-keep")).arg(&keep).output().map(|o| o.status.success()).unwrap_or(false);
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&keep, gone.join("to-keep")).is_ok();
    #[cfg(not(any(windows, unix)))]
    let linked = false;
    if linked {
        assert!(delete(&gone.join("to-keep")).is_err(), "a link itself is refused");
    }
    delete(&gone).unwrap();
    assert!(!gone.exists());
    assert_eq!(fs::read(keep.join("precious.txt")).unwrap().len(), 9, "what the link led to stays");
    assert!(delete(&gone).is_err(), "not there");
    assert!(delete(&keep.join("precious.txt")).is_err(), "a file is refused");
    let _ = fs::remove_dir_all(&root);
}
