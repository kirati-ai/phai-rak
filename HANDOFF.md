# Handoff: รากไผ่ (phai-rak), 2026-12-09

> ตอบเจ้านายเป็นภาษาไทย เรียก "เจ้านาย" · อ่าน D:\Project.Rust\CLAUDE.md ก่อน

## มันคืออะไร
ดูว่าพื้นที่ดิสก์หายไปไหน เป็นต้นไม้ของโฟลเดอร์ เรียงจากใหญ่สุด แล้ว **ติ๊กโฟลเดอร์ที่จะลบ** แล้วลบ (เจ้านาย 2026-12-09:
"mark folder ที่จะลบได้ และมีช่องให้ติ๊กว่า จะลบไหม ... นั่นคือ point ที่ user ต้องการที่สุด"; "ไม่เอา ribbon ดีกว่า เอา menubar";
"บน windows ก็ใช้ได้ด้วยนะ") ชื่อรากไผ่: ไผ่โตจากรากที่มองไม่เห็น ดิสก์เต็มเพราะของที่ซ่อนข้างใต้

## โครง
- `crates/phai-rak-core` ตัวสแกน (MIT, ไม่มี dependency, Windows + Linux): `Scan::start(root, threads)` อ่านหลาย thread
  ต้นไม้ `Tree` เก็บเฉพาะโฟลเดอร์ (ไฟล์รวมเป็นผลรวมของโฟลเดอร์ ~120 ไบต์ต่อโฟลเดอร์) + ไฟล์ใหญ่สุด 100 ไฟล์;
  ลิงก์/junction/mount point ไม่ตามเข้าไป (`LINK`); อ่านไม่ได้ = `DENIED`; build folder (`target` ข้าง Cargo.toml,
  `node_modules` ข้าง package.json, `bin`/`obj` ข้างโปรเจกต์ .NET) = `BUILD`; พื้นที่บนดิสก์: ปัดขึ้นเป็น cluster
  ไฟล์บีบอัด/sparse/cloud ถาม `GetCompressedFileSizeW`; `delete()` ลบถาวร (ไฟล์ read-only ด้วย, ปฏิเสธลิงก์);
  `Tree::take_away` หักผลรวมออกหลังลบ
- `apps/phai-rak` หน้าต่าง: ฟอร์ม `rak.phf` (platform phai, รันด้วย phai-app ทั้ง Windows และ Phai Desktop) แถบเมนู
  ไฟล์ / ไดรฟ์ / ลบ / มุมมอง / ช่วยเหลือ, รายการ `tree` แบบ Details (ต้นไม้ ช่องติ๊ก แถบ % ของ Studio), ท้ายจอบอกสถานะ
  และ "ติ๊กไว้ N โฟลเดอร์ · ขนาด" กับปุ่ม "ลบที่ติ๊กไว้" (ถามยืนยันก่อน บอกว่านำกลับไม่ได้ ลบใน thread แยก)
- Studio โตเพื่อรากไผ่ (phai-studio commit เดียวกันวันนี้): `Row::depth/fold/check`, `ListHit::Fold/Check`, `Column::meter`

## ทดสอบแล้ว
- `cargo test` : core 5 ข้อ (ต้นไม้ ผลรวม build folder path ยาวเกิน 260 ชื่อไทย junction ย้อนกลับ 2,000 โฟลเดอร์ หยุดกลางทาง
  ลบ read-only ลิงก์ไม่โดนลบ), หน้าต่าง 3 ข้อ (เรียง ติ๊ก ติ๊กซ้อน Space build ลบจริงแล้วต้นไม้ตาม ยกเลิกไม่ลบ)
- ภาพจริง `shots/rak-project-rust.png`: `phai-rak D:\Project.Rust --picture ... --expand 2 --tick-build`
  436,806 ไฟล์ 33,098 โฟลเดอร์ 56.7 GB ใน 20 วินาที (debug build, 8 thread) ติ๊ก build ได้ 14 โฟลเดอร์ 27.6 GB (ไม่ได้ลบ)
- ยังไม่ได้: เปิดหน้าต่างจริงแล้วคลิกด้วยมือ, build แบบ release แล้วจับเวลา, บน Phai OS

## ยังไม่ทำ / ช่องโหว่ที่รู้
- เลือกโฟลเดอร์ด้วยการพิมพ์ที่อยู่ (phai-app ยังไม่มี `Order::PickFolder`: ทำใน phai-os/Studio)
- ลบถาวรเท่านั้น ยังไม่มีลงถังรีไซเคิล; ลบไฟล์เดี่ยวยังไม่ได้ (ติ๊กได้เฉพาะโฟลเดอร์)
- NTFS: ไฟล์เล็กที่อยู่ใน MFT นับเป็น 1 cluster (จริงคือ 0), hard link บน Windows นับซ้ำ, ดิสก์จานหมุนยังใช้ 8 thread
- Linux: พื้นที่ว่างของดิสก์ (`disk_space`) และเขตเวลายังไม่รู้ (ได้ None / UTC)
- คัดลอกที่อยู่ (clipboard จาก Program ยังไม่มีทาง), treemap, ไฟล์ใหญ่สุด 100 อันดับยังไม่มีหน้า (core เก็บแล้ว), ภาษาอังกฤษ (.en.phs)
