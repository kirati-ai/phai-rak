<p align="center">
  <img src="shots/rak-icon.png" width="96" alt="รากไผ่">
</p>

<h1 align="center">รากไผ่ · Rak Phai</h1>

<p align="center">
  <b>ดูว่าพื้นที่ดิสก์หายไปไหน แล้วติ๊กลบโฟลเดอร์ที่ไม่ใช้ ในหน้าต่างเดียว</b><br>
  เร็ว ใช้ได้ฟรี ภาษาไทยก่อน · Windows และ Phai OS · เขียนด้วย Rust ผ่าน <a href="https://phai-studio.monrak.net">Phai Studio</a>
</p>

<p align="center">
  <img src="shots/rak-hero.png" alt="รากไผ่ ธีมมืด: ต้นไม้ของโฟลเดอร์ เรียงใหญ่สุดก่อน แถบสีตามหน่วย โฟลเดอร์ build ถูกติ๊กและแถวเปลี่ยนสี">
</p>

> **ไผ่โตจากรากที่มองไม่เห็น ดิสก์เต็มก็เพราะของที่ซ่อนอยู่ข้างใต้**
> รากไผ่ขุดให้เห็นว่าอะไรกินที่ แล้วให้เลือกลบได้ในหน้าต่างเดียว

---

## ทำอะไรได้

| | |
|---|---|
| 🌳 **ต้นไม้ของโฟลเดอร์** | เรียงใหญ่สุดก่อน กางและพับได้ ทุกระดับบอกขนาด พื้นที่บนดิสก์ จำนวนไฟล์ จำนวนโฟลเดอร์ และวันที่แก้ไขล่าสุด |
| ☑️ **ติ๊กแล้วลบ** | ติ๊กโฟลเดอร์ที่จะลบ แถวที่ติ๊กเปลี่ยนสีให้เห็นชัด ท้ายจอบอกว่าจะได้ที่คืนเท่าไร ลบได้ในคลิกเดียว (ถามยืนยันก่อนทุกครั้ง) |
| 🧹 **ติ๊กให้** | สแกนเสร็จแล้วบอกทันทีว่ามีโฟลเดอร์ build ที่ล้างได้ (`target` ของ Rust, `node_modules`, `bin`/`obj` ของ .NET) และติ๊กให้ทั้งหมดได้ในปุ่มเดียว |
| 🎨 **สีตามหน่วย** | GB ส้มแดง MB เหลืองอำพัน KB เขียว ทั้งตัวเลขและแถบ เห็นปราดเดียวว่าตัวไหนใหญ่ แถบยาวกว่าแปลว่าใหญ่กว่าจริง |
| 🟥 **treemap** | ดูทั้งดิสก์เป็นแผ่นสี่เหลี่ยม แต่ละแผ่นใหญ่ตามขนาดจริง ดับเบิลคลิกเพื่อเข้าไปข้างใน กด Backspace เพื่อออก |
| 🔎 **ค้นหาและกรอง** | หาโฟลเดอร์จากชื่อ (Ctrl+F, F3 ไปที่ถัดไป) แสดงเฉพาะโฟลเดอร์ที่ใหญ่กว่าที่กำหนด หรือซ่อนโฟลเดอร์ว่าง |
| 📄 **ส่งออก CSV** | บันทึกแถวที่แสดงอยู่เป็น CSV ภาษาไทยไม่เพี้ยน เปิดในโปรแกรมตารางคำนวณได้ |
| ⚡ **เร็ว** | อ่านพร้อมกันหลาย thread สแกนไฟล์ 4.6 แสนไฟล์ในราว 2 วินาที (รุ่น release, SSD) ทั้งต้นไม้ใช้หน่วยความจำราว 120 ไบต์ต่อโฟลเดอร์ |
| 🛡️ **ปลอดภัย** | ไม่ตามลิงก์หรือ junction เข้าไป (ไม่นับซ้ำ และไม่ลบของที่ลิงก์ชี้ไป) ไม่ลบโฟลเดอร์ราก ไม่ลบอะไรนอกโฟลเดอร์ที่สแกน |
| 💾 **จำค่าที่เลือก** | ธีม (สว่าง มืด แก้วมรกต) การเรียง หน่วย ทศนิยม คอลัมน์ ตัวกรอง และโฟลเดอร์ล่าสุด |

<p align="center">
  <img src="shots/rak-treemap.png" width="49%" alt="treemap ของทั้งโฟลเดอร์">
  <img src="shots/rak-menu-find.png" width="49%" alt="เมนูค้นหาและตัวกรอง">
</p>

## ดาวน์โหลด

<p align="center">
  <a href="https://github.com/kirati-ai/phai-rak/releases/latest"><b>⬇️ ดาวน์โหลดรากไผ่ สำหรับ Windows</b></a>
</p>

| ไฟล์ | สำหรับ |
|---|---|
| `PhaiRak-0.1.0-setup.exe` | ตัวติดตั้ง ไม่ต้องใช้สิทธิ์ผู้ดูแลระบบ มีทางลัดใน Start menu ถอนการติดตั้งได้จาก Settings > Apps |
| `PhaiRak-0.1.0-portable.exe` | ไฟล์เดียว ไม่ต้องติดตั้ง ดับเบิลคลิกแล้วใช้ได้เลย |

Windows 10 / 11 (64 บิต) · ถ้า Windows ขึ้น "Windows protected your PC" ให้กด **More info** แล้ว **Run anyway** (โปรแกรมยังไม่ได้ลงลายเซ็นดิจิทัล)

## ใช้งาน

```
phai-rak                 เปิดหน้าต่าง แล้วสแกนโฟลเดอร์ล่าสุด
phai-rak D:\             เปิดหน้าต่าง แล้วสแกน D:\
```

| ปุ่ม | ทำอะไร |
|---|---|
| `Space` | ติ๊กหรือเลิกติ๊กโฟลเดอร์ที่เลือกอยู่ |
| `→` / `←` | กางหรือพับ (`←` บนโฟลเดอร์ที่พับอยู่ จะไปที่โฟลเดอร์แม่) |
| `Backspace` | ไปที่โฟลเดอร์แม่ (ในมุมมอง treemap คือออกมาหนึ่งชั้น) |
| `Ctrl+B` | ติ๊กโฟลเดอร์ build ทั้งหมด |
| `Ctrl+F` · `F3` | ค้นหา · ไปที่ถัดไป |
| `Ctrl+T` | สลับระหว่างต้นไม้กับ treemap |
| `Ctrl+S` | ส่งออก CSV |
| `F5` · `Esc` | สแกนใหม่ · หยุดสแกน |

> ⚠️ **ลบที่ติ๊กไว้ คือลบถาวร** ไม่ผ่านถังรีไซเคิล (กำลังจะเพิ่มให้ลงถังได้) ก่อนลบตรวจดูทุกครั้ง

## สร้างเอง

รากไผ่สร้างด้วยไลบรารีของ Phai Studio ต้องวางสามโปรเจกต์นี้ไว้ข้างกันในโฟลเดอร์เดียว:

```
git clone https://github.com/kirati-ai/phai-rak.git
git clone https://github.com/kirati-ai/phai-studio.git   # phai-surface: วาดหน้าจอ
git clone https://github.com/kirati-ai/phai-os.git       # phai-app: หน้าต่างบน Windows และ Phai Desktop
cd phai-rak
cargo build --release
cargo test
```

ได้ `target/release/phai-rak.exe` ไฟล์เดียว ไอคอนฝังมาในไฟล์แล้ว

## ข้างใน

```
crates/phai-rak-core   ตัวสแกน: อ่านหลาย thread ต้นไม้ของโฟลเดอร์ ขนาดบนดิสก์ (cluster, ไฟล์บีบอัดหรือ sparse)
                       หาโฟลเดอร์ build ลบ และตัวเลขแบบที่คนอ่าน ไม่มี dependency (ไลบรารีมาตรฐานของ Rust อย่างเดียว)
apps/phai-rak          หน้าต่าง:
  src/rak.phf          ฟอร์ม ออกแบบใน Phai Studio (เมนู รายการ treemap ท้ายจอ)
  src/rak_ui.rs        โค้ดของฟอร์ม Phai Studio เขียนให้ (ห้ามแก้เอง)
  src/rak.rs           โค้ดของโปรแกรม: ให้ข้อมูลและตอบเหตุการณ์ ไม่ได้วาดหน้าจอเอง
  art/phai-rak.svg     ไอคอน (`phai-icon ico` ของ Studio ทำเป็น .ico)
```

ทุกหน้าจอมาจาก Phai Studio ทั้งหมด เช่น รายการแบบต้นไม้พร้อมช่องติ๊ก แถบสีตามหน่วย และ treemap
ฟีเจอร์ที่รากไผ่ต้องใช้ถูกเพิ่มเข้าไปใน Studio โปรแกรมอื่นที่สร้างด้วย Studio จึงใช้ได้ทันที

## เอาไปต่อยอดได้ฟรี

รากไผ่เป็น **ซอฟต์แวร์เสรี สัญญาอนุญาต [MIT](LICENSE)**: ใช้ แก้ แจก รวมเข้ากับงานของตัวเอง หรือขายก็ได้ เพียงคงข้อความลิขสิทธิ์ไว้
อยากให้เป็นไผ่ดิจิทัลที่ปลูกไว้ให้ทุกคน เอาไปใช้ เรียนรู้ และต่อยอดได้ฟรี **ให้เป็นวิทยาทาน** 🎋

ยินดีรับ issue และ pull request ทุกขนาด ตั้งแต่แก้คำผิดจนถึงฟีเจอร์ใหม่

---

## English

**Rak Phai** ("bamboo root") shows where your disk space went, as a tree of folders with the largest first,
and lets you **tick the folders to delete** and delete them in one window. It runs on Windows and Phai OS,
and it is written in Rust, its window designed in [Phai Studio](https://phai-studio.monrak.net).

- Folder tree sorted by size, with size, size on disk, files, folders and last change at every level
- Tick boxes, a coloured row once ticked, and the room you will get back, shown before you delete
- One click ticks every build folder (`target`, `node_modules`, `bin`/`obj`)
- Sizes and bars coloured by unit (GB, MB, KB), treemap view, find, filters, CSV export
- Fast multi-threaded scan, about 120 bytes per folder; links and junctions are never followed or deleted
- Remembers your theme, sort, units, columns, filters and last folder

Download: [Releases](https://github.com/kirati-ai/phai-rak/releases/latest) (a setup, or one portable .exe; Windows 10/11, 64-bit).

Build: clone `phai-rak`, `phai-studio` and `phai-os` side by side, then `cargo build --release` in `phai-rak`.

**MIT licensed.** Use it, change it, build on it and ship it, free. Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun).
