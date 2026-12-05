//! Converts assets/photos/*.png to raw premultiplied BGRA at build time so the
//! kernel needs no PNG decoder. Emits $OUT_DIR/photos.rs.
use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    let mut list = String::from("pub const PHOTOS: &[(&str, usize, usize, &[u8])] = &[\n");
    let mut files: Vec<_> = fs::read_dir("assets/photos").unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    files.sort();
    for p in &files {
        println!("cargo:rerun-if-changed={}", p.display());
        let dec = png::Decoder::new(std::io::BufReader::new(fs::File::open(p).unwrap()));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        let ch = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            t => panic!("unsupported {:?}", t),
        };
        let mut raw = Vec::with_capacity(info.width as usize * info.height as usize * 4);
        for px in buf[..info.buffer_size()].chunks_exact(ch) {
            let a = if ch == 4 { px[3] as u32 } else { 255 };
            let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            raw.extend_from_slice(&[pm(px[2]), pm(px[1]), pm(px[0]), a as u8]);
        }
        let stem = p.file_stem().unwrap().to_str().unwrap();
        let dst = Path::new(&out).join(format!("{stem}.bgra"));
        fs::write(&dst, raw).unwrap();
        let title = stem.split_once('-').map(|x| x.1).unwrap_or(stem);
        list += &format!("    (\"{}\", {}, {}, include_bytes!(\"{}\")),\n", title, info.width, info.height, dst.display());
    }
    list += "];\n";
    fs::write(Path::new(&out).join("photos.rs"), list).unwrap();
    println!("cargo:rerun-if-changed=assets/photos");
}
