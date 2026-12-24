// Gives the Windows program its icon (shown in the file browser, the task bar and the title bar).
// The icon file and the resource object are made here, with no outside tools, so that it also works
// when the program is built for Windows from another system.

include!("src/widgets/logo_raster.rs");

use std::io::Write;

fn png_bytes(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&render(size)).unwrap();
    }
    out
}

fn le16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn le32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// A COFF object with one `.rsrc` section holding the icon group and its pictures.
fn resource_object(arch: &str, sizes: &[u32]) -> Vec<u8> {
    let (machine, reloc_type): (u16, u16) = match arch {
        "aarch64" => (0xAA64, 2),
        "x86" => (0x014c, 7),
        _ => (0x8664, 3),
    };
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| png_bytes(s)).collect();
    // group icon directory (GRPICONDIR)
    let mut group = Vec::new();
    le16(&mut group, 0);
    le16(&mut group, 1);
    le16(&mut group, sizes.len() as u16);
    for (i, &s) in sizes.iter().enumerate() {
        group.push(if s >= 256 { 0 } else { s as u8 });
        group.push(if s >= 256 { 0 } else { s as u8 });
        group.push(0);
        group.push(0);
        le16(&mut group, 1);
        le16(&mut group, 32);
        le32(&mut group, pngs[i].len() as u32);
        le16(&mut group, i as u16 + 1);
    }
    // resource tree: type -> name -> language -> data entry
    // (type 3 = icon pictures, ids 1..n; type 14 = icon group, id 1)
    let n = sizes.len();
    let mut data_items: Vec<(&Vec<u8>, u16, u16)> = vec![]; // (bytes, type, id)
    for (i, p) in pngs.iter().enumerate() {
        data_items.push((p, 3, i as u16 + 1));
    }
    data_items.push((&group, 14, 1));
    // layout: root dir | type entries | per type: name dir + entries | per name: lang dir + entry | data entries | data
    let dir_size = |entries: usize| 16 + 8 * entries;
    let root = dir_size(2);
    let icon_name_dir = root;
    let group_name_dir = icon_name_dir + dir_size(n);
    let lang_dirs = group_name_dir + dir_size(1);
    let lang_dir = |k: usize| lang_dirs + k * dir_size(1);
    let data_entries = lang_dir(n + 1);
    let data_entry = |k: usize| data_entries + k * 16;
    let blobs = data_entry(n + 1);
    let mut blob_off = vec![];
    let mut pos = blobs;
    for (b, _, _) in &data_items {
        blob_off.push(pos);
        pos += (b.len() + 3) & !3;
    }
    let section_len = pos;
    let mut sec = Vec::with_capacity(section_len);
    let dir_header = |v: &mut Vec<u8>, entries: usize| {
        le32(v, 0);
        le32(v, 0);
        le16(v, 0);
        le16(v, 0);
        le16(v, 0); // named entries
        le16(v, entries as u16); // id entries
    };
    dir_header(&mut sec, 2);
    le32(&mut sec, 3);
    le32(&mut sec, 0x8000_0000 | icon_name_dir as u32);
    le32(&mut sec, 14);
    le32(&mut sec, 0x8000_0000 | group_name_dir as u32);
    dir_header(&mut sec, n);
    for i in 0..n {
        le32(&mut sec, i as u32 + 1);
        le32(&mut sec, 0x8000_0000 | lang_dir(i) as u32);
    }
    dir_header(&mut sec, 1);
    le32(&mut sec, 1);
    le32(&mut sec, 0x8000_0000 | lang_dir(n) as u32);
    for k in 0..=n {
        dir_header(&mut sec, 1);
        le32(&mut sec, 0x0409);
        le32(&mut sec, data_entry(k) as u32);
    }
    let mut reloc_at = vec![];
    for (k, (b, _, _)) in data_items.iter().enumerate() {
        reloc_at.push(sec.len());
        le32(&mut sec, blob_off[k] as u32); // RVA: made absolute by the relocation
        le32(&mut sec, b.len() as u32);
        le32(&mut sec, 0);
        le32(&mut sec, 0);
    }
    for (b, _, _) in &data_items {
        sec.extend_from_slice(b);
        while sec.len() % 4 != 0 {
            sec.push(0);
        }
    }
    assert_eq!(sec.len(), section_len);
    // COFF file: header, section header, raw data, relocations, symbol table, string table
    let raw_ptr = 20 + 40;
    let reloc_ptr = raw_ptr + sec.len();
    let sym_ptr = reloc_ptr + reloc_at.len() * 10;
    let mut obj = Vec::new();
    le16(&mut obj, machine);
    le16(&mut obj, 1);
    le32(&mut obj, 0);
    le32(&mut obj, sym_ptr as u32);
    le32(&mut obj, 1);
    le16(&mut obj, 0);
    le16(&mut obj, 0);
    obj.extend_from_slice(b".rsrc\0\0\0");
    le32(&mut obj, 0);
    le32(&mut obj, 0);
    le32(&mut obj, sec.len() as u32);
    le32(&mut obj, raw_ptr as u32);
    le32(&mut obj, reloc_ptr as u32);
    le32(&mut obj, 0);
    le16(&mut obj, reloc_at.len() as u16);
    le16(&mut obj, 0);
    le32(&mut obj, 0x4000_0040); // initialized data, readable
    obj.extend_from_slice(&sec);
    for at in &reloc_at {
        le32(&mut obj, *at as u32);
        le32(&mut obj, 0); // symbol 0 = the section
        le16(&mut obj, reloc_type);
    }
    obj.extend_from_slice(b".rsrc\0\0\0");
    le32(&mut obj, 0);
    le16(&mut obj, 1);
    le16(&mut obj, 0);
    obj.push(3); // static
    obj.push(0);
    le32(&mut obj, 4); // empty string table
    obj
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/widgets/logo_raster.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let obj = resource_object(&arch, &[16, 24, 32, 48, 64, 128, 256]);
    let path = out.join("icon_resource.o");
    std::fs::File::create(&path)
        .unwrap()
        .write_all(&obj)
        .unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
