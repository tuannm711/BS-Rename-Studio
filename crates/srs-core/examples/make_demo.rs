//! Creates a demo folder with realistic files for trying Smart Rename Studio:
//!   cargo run -p srs-core --example make_demo -- <target folder>
//! JPEGs carry real EXIF (date taken, camera), plus text files, a CSV mapping
//! table and names that exercise Unicode and case-only changes.

use srs_core::testdata::{photo, Photo};
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: make_demo <folder>"));
    let base = root.join("Ảnh Huế");
    let days = [("Ngày 1", "2024:05:01", "Canon", "EOS R6"), ("Ngày 2", "2024:05:02", "FUJIFILM", "X-T5")];
    for (di, (day, date, make, model)) in days.iter().enumerate() {
        let dir = base.join(day);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 1..=5 {
            let n = if di == 0 { format!("IMG_{:04}.JPG", i) } else { format!("IMG_{:04}.jpg", 100 + i) };
            let time = format!("{date} {:02}:{:02}:00", 8 + i, 10 * i);
            std::fs::write(dir.join(n), photo(&Photo {
                size: if i % 2 == 0 { (480, 720) } else { (720, 480) },
                left: [(40 * i) as u8, 90 + 60 * di as u8, 160],
                right: [220, (45 * i) as u8, 80],
                preview: (i == 5).then_some([240, 180, 60]),
                date_taken: &time,
                make,
                model,
                ..Default::default()
            })).unwrap();
        }
    }
    std::fs::write(base.join("Ảnh bìa  Đường phố.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    std::fs::write(base.join("a.txt"), "A").unwrap();
    std::fs::write(base.join("b.txt"), "B").unwrap();
    std::fs::write(
        root.join("bang-ma.csv"),
        "\u{feff}File,Ma,Ten\nNgày 1/IMG_0001.JPG,SP-0001,Nón lá\nNgày 1/IMG_0002.JPG,SP-0002,Áo dài\nNgày 1/IMG_0003.JPG,SP-0001,Trùng mã\nNgày 9/IMG_9999.JPG,SP-0099,Không có file\n,SP-0100,Khoá trống\n",
    )
    .unwrap();
    println!("Demo files written to {}", root.display());
}
