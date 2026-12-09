// Made by Phai Studio from rak.phf - do not change this file; change the form.
// Everything here is written again on every save. A form for Phai OS (platform = "phai"):
// phai-surface lays it out and draws it in water-drop glass.

#![allow(dead_code)]

use phai_surface::{Control, Form, Kind};

/// The form as designed.
pub static FORM: Form = Form {
    name: "Rak",
    title: "รากไผ่",
    size: [1100, 700],
    controls: &[
        Control { kind: Kind::Panel, id: "menubar", text: "file | ไฟล์\ndrive | ไดรฟ์\ndelete | ลบ\nfind | ค้นหา\nview | มุมมอง\nhelp | ช่วยเหลือ\n", bounds: [0, 0, 1100, 32], anchor: 7, class: "menubar", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::List, id: "tree", text: "เลือกไดรฟ์หรือโฟลเดอร์จากเมนู ไฟล์ หรือ ไดรฟ์ เพื่อเริ่มสแกน", bounds: [0, 34, 1100, 636], anchor: 15, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "map", text: "", bounds: [0, 34, 1100, 636], anchor: 15, class: "treemap", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "foot_line", text: "", bounds: [0, 670, 1100, 1], anchor: 13, class: "line", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "status", text: "", bounds: [12, 675, 600, 22], anchor: 13, class: "dim", image: "", font_size: 8, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "ticked", text: "", bounds: [620, 675, 330, 22], anchor: 12, class: "right", image: "", font_size: 8, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "delete_button", text: "ลบที่ติ๊กไว้", bounds: [958, 673, 134, 26], anchor: 12, class: "primary", image: "delete", font_size: 8, bold: false, on_click: "delete_clicked" },
        Control { kind: Kind::Button, id: "suggest_button", text: "ติ๊กให้", bounds: [958, 673, 134, 26], anchor: 12, class: "", image: "ok", font_size: 8, bold: false, on_click: "suggest_clicked" },
    ],
};

/// The languages the form has words in besides its own (Thai): a table beside it each
/// (`<form>.<lang>.phs`), and English from its controls' `text_en` too.
pub const LANGUAGES: &[&str] = &[];

/// The form's words in `lang` (`en`); none when it has none in that language: its own then.
pub fn words(lang: &str) -> Option<phai_surface::words::Table> {
    let _ = lang;
    None
}

/// Shows the form in `lang` (`en`; empty, or one it has no words in: its own, Thai): every
/// word changes at once, on the next drawing.
pub fn set_language(live: &mut phai_surface::Live, lang: &str) {
    live.set_words(lang, words(lang));
}

/// The form's title in the language of `table` (`live.words`).
pub fn title_in(table: Option<phai_surface::words::Table>) -> &'static str {
    phai_surface::words::word(table, "form.Title", FORM.title)
}

/// The form's theme as designed (its `theme`, the project's sheet): laid over Phai OS's own look.
pub const THEME_CSS: &str = "";
/// The controls' own looks (their properties, their states): over the theme.
pub const OWN_CSS: &str = "";
/// The form's sheet, read once: `live.css = sheet()` (None: Phai OS's own look alone).
pub fn sheet() -> Option<std::sync::Arc<phai_surface::sheet::Sheet>> {
    static SHEET: std::sync::OnceLock<Option<std::sync::Arc<phai_surface::sheet::Sheet>>> = std::sync::OnceLock::new();
    SHEET.get_or_init(|| phai_surface::sheet::layered(THEME_CSS, OWN_CSS)).clone()
}

/// A menu by its name (`file` for `menu_file`), for a menu bar's titles (a panel of class `menubar`),
/// in English when `english` (`live.english()`).
pub fn menu_named(name: &str, english: bool) -> Option<Vec<phai_surface::MenuItem>> {
    menu_named_in(name, if english { words("en") } else { None })
}

/// A menu by its name in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_named_in(name: &str, table: Option<phai_surface::words::Table>) -> Option<Vec<phai_surface::MenuItem>> {
    let _ = table;
    match name {
        "file" => Some(menu_file_in(table)),
        "delete" => Some(menu_delete_in(table)),
        "find" => Some(menu_find_in(table)),
        "view" => Some(menu_view_in(table)),
        "help" => Some(menu_help_in(table)),
        _ => None,
    }
}

/// The menu "file" as designed.
pub fn menu_file() -> Vec<phai_surface::MenuItem> {
    menu_file_in(None)
}

/// The menu "file", in English when `english`.
pub fn menu_file_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_file_in(if english { words("en") } else { None })
}

/// The menu "file" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_file_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("choose_folder", word(table, "menu.file.choose_folder", "เลือกโฟลเดอร์…")).icon("folder").keys("Ctrl+O"),
        MenuItem::new("rescan", word(table, "menu.file.rescan", "สแกนใหม่")).icon("update").keys("F5"),
        MenuItem::new("stop", word(table, "menu.file.stop", "หยุดสแกน (Esc)")).icon("cancel").keys(""),
        MenuItem::line(),
        MenuItem::new("open_location", word(table, "menu.file.open_location", "เปิดตำแหน่งใน Explorer")).icon("folder").keys("Ctrl+E"),
        MenuItem::new("export", word(table, "menu.file.export", "ส่งออกเป็น CSV…")).icon("share").keys("Ctrl+S"),
        MenuItem::line(),
        MenuItem::new("close", word(table, "menu.file.close", "ปิด")).icon("close").keys("Ctrl+W"),
    ]
}

/// The menu "delete" as designed.
pub fn menu_delete() -> Vec<phai_surface::MenuItem> {
    menu_delete_in(None)
}

/// The menu "delete", in English when `english`.
pub fn menu_delete_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_delete_in(if english { words("en") } else { None })
}

/// The menu "delete" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_delete_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("tick_build", word(table, "menu.delete.tick_build", "ติ๊กโฟลเดอร์ build ทั้งหมด (ล้างได้)")).icon("ok").keys("Ctrl+B"),
        MenuItem::new("tick_chosen", word(table, "menu.delete.tick_chosen", "ติ๊ก/เลิกติ๊กแถวที่เลือก (เว้นวรรค)")).icon("").keys(""),
        MenuItem::new("untick_all", word(table, "menu.delete.untick_all", "เลิกติ๊กทั้งหมด")).icon("cancel").keys(""),
        MenuItem::line(),
        MenuItem::new("delete_ticked", word(table, "menu.delete.delete_ticked", "ลบโฟลเดอร์ที่ติ๊กไว้…")).icon("delete").keys("Shift+Delete"),
    ]
}

/// The menu "find" as designed.
pub fn menu_find() -> Vec<phai_surface::MenuItem> {
    menu_find_in(None)
}

/// The menu "find", in English when `english`.
pub fn menu_find_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_find_in(if english { words("en") } else { None })
}

/// The menu "find" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_find_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("find", word(table, "menu.find.find", "ค้นหาโฟลเดอร์…")).icon("search").keys("Ctrl+F"),
        MenuItem::new("find_next", word(table, "menu.find.find_next", "ค้นหาถัดไป")).icon("").keys("F3"),
        MenuItem::line(),
        MenuItem::new("filter_size", word(table, "menu.find.filter_size", "ตัวกรอง: แสดงเฉพาะโฟลเดอร์ที่ใหญ่กว่า…")).icon("sort").keys(""),
        MenuItem::new("hide_empty", word(table, "menu.find.hide_empty", "ซ่อนโฟลเดอร์ว่าง")).icon("").keys(""),
        MenuItem::new("clear_filter", word(table, "menu.find.clear_filter", "ล้างตัวกรอง")).icon("cancel").keys(""),
    ]
}

/// The menu "view" as designed.
pub fn menu_view() -> Vec<phai_surface::MenuItem> {
    menu_view_in(None)
}

/// The menu "view", in English when `english`.
pub fn menu_view_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_view_in(if english { words("en") } else { None })
}

/// The menu "view" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_view_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("by_alloc", word(table, "menu.view.by_alloc", "เรียงตามพื้นที่บนดิสก์")).icon("").keys(""),
        MenuItem::new("by_size", word(table, "menu.view.by_size", "เรียงตามขนาดไฟล์")).icon("").keys(""),
        MenuItem::new("by_files", word(table, "menu.view.by_files", "เรียงตามจำนวนไฟล์")).icon("").keys(""),
        MenuItem::line(),
        MenuItem::new("unit_auto", word(table, "menu.view.unit_auto", "หน่วยอัตโนมัติ")).icon("").keys(""),
        MenuItem::new("unit_gb", word(table, "menu.view.unit_gb", "หน่วย GB")).icon("").keys(""),
        MenuItem::new("unit_mb", word(table, "menu.view.unit_mb", "หน่วย MB")).icon("").keys(""),
        MenuItem::new("unit_kb", word(table, "menu.view.unit_kb", "หน่วย KB")).icon("").keys(""),
        MenuItem::new("decimals_0", word(table, "menu.view.decimals_0", "ทศนิยม 0 ตำแหน่ง")).icon("").keys(""),
        MenuItem::new("decimals_1", word(table, "menu.view.decimals_1", "ทศนิยม 1 ตำแหน่ง")).icon("").keys(""),
        MenuItem::new("decimals_2", word(table, "menu.view.decimals_2", "ทศนิยม 2 ตำแหน่ง")).icon("").keys(""),
        MenuItem::line(),
        MenuItem::new("col_size", word(table, "menu.view.col_size", "คอลัมน์ ขนาด")).icon("").keys(""),
        MenuItem::new("col_alloc", word(table, "menu.view.col_alloc", "คอลัมน์ บนดิสก์")).icon("").keys(""),
        MenuItem::new("col_files", word(table, "menu.view.col_files", "คอลัมน์ ไฟล์")).icon("").keys(""),
        MenuItem::new("col_dirs", word(table, "menu.view.col_dirs", "คอลัมน์ โฟลเดอร์")).icon("").keys(""),
        MenuItem::new("col_tick", word(table, "menu.view.col_tick", "คอลัมน์ ช่องติ๊กลบ")).icon("").keys(""),
        MenuItem::new("col_percent", word(table, "menu.view.col_percent", "คอลัมน์ % ของโฟลเดอร์แม่")).icon("").keys(""),
        MenuItem::new("col_modified", word(table, "menu.view.col_modified", "คอลัมน์ แก้ไขล่าสุด")).icon("").keys(""),
        MenuItem::new("col_note", word(table, "menu.view.col_note", "คอลัมน์ หมายเหตุ")).icon("").keys(""),
        MenuItem::line(),
        MenuItem::new("bar_percent", word(table, "menu.view.bar_percent", "แถบแสดง % ของโฟลเดอร์แม่")).icon("").keys(""),
        MenuItem::new("bar_size", word(table, "menu.view.bar_size", "แถบแสดงขนาด")).icon("").keys(""),
        MenuItem::line(),
        MenuItem::new("treemap", word(table, "menu.view.treemap", "แสดงเป็น treemap")).icon("grid").keys("Ctrl+T"),
        MenuItem::line(),
        MenuItem::new("expand_1", word(table, "menu.view.expand_1", "กางหนึ่งชั้น")).icon("").keys(""),
        MenuItem::new("expand_2", word(table, "menu.view.expand_2", "กางสองชั้น")).icon("").keys(""),
        MenuItem::new("collapse_all", word(table, "menu.view.collapse_all", "พับทั้งหมด")).icon("").keys(""),
        MenuItem::new("up", word(table, "menu.view.up", "ไปโฟลเดอร์แม่ (Backspace)")).icon("up").keys(""),
        MenuItem::line(),
        MenuItem::new("theme_light", word(table, "menu.view.theme_light", "ธีมสว่าง")).icon("").keys(""),
        MenuItem::new("theme_dark", word(table, "menu.view.theme_dark", "ธีมมืด")).icon("").keys(""),
        MenuItem::new("theme_phai", word(table, "menu.view.theme_phai", "ธีมแก้วมรกต")).icon("").keys(""),
    ]
}

/// The menu "help" as designed.
pub fn menu_help() -> Vec<phai_surface::MenuItem> {
    menu_help_in(None)
}

/// The menu "help", in English when `english`.
pub fn menu_help_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_help_in(if english { words("en") } else { None })
}

/// The menu "help" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_help_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("help", word(table, "menu.help.help", "วิธีใช้")).icon("help").keys("F1"),
        MenuItem::new("about", word(table, "menu.help.about", "เกี่ยวกับรากไผ่")).icon("").keys(""),
    ]
}

/// What its controls do: the method each click calls, given the control clicked (as WinForms'
/// sender: buttons may share a method). Each does nothing until the program says.
pub trait RakEvents {
    fn delete_clicked(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn suggest_clicked(&mut self, sender: &Control) {
        let _ = sender;
    }
}

/// Calls the method of the control clicked (from `FORM.hit`).
pub fn clicked<E: RakEvents + ?Sized>(events: &mut E, c: &Control) {
    match c.on_click {
        "delete_clicked" => events.delete_clicked(c),
        "suggest_clicked" => events.suggest_clicked(c),
        _ => {}
    }
}
