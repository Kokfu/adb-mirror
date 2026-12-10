//! Embeds the MirrorPilot icon into every Windows executable.
//!
//! No build dependencies and no resource compiler: the icon is rasterized from the same
//! code the GUI uses (`mark_raster.rs`), packed as RT_ICON + RT_GROUP_ICON resources and
//! written as a tiny COFF object with a `.rsrc` section, which both the MSVC linker and
//! GNU ld accept. Adds roughly 45 KB per executable.

#[path = "src/bin/mirrorpilot-gui/mark_raster.rs"]
mod mark_raster;

use std::env;
use std::fs;
use std::path::PathBuf;

const SIZES: [u32; 7] = [16, 20, 24, 32, 40, 48, 64];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/bin/mirrorpilot-gui/mark_raster.rs");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os != "windows" || arch != "x86_64" {
        return;
    }
    let images: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&s| dib(s, &mark_raster::rasterize(s)))
        .collect();
    let obj = coff_resource_object(&images);
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("mirrorpilot_icon.obj");
    fs::write(&out, obj).expect("write icon object");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// One icon image in ICO "DIB" form: BITMAPINFOHEADER, bottom-up BGRA, AND mask.
fn dib(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mask_row = size.div_ceil(32) * 4;
    let mut v = Vec::new();
    let push32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    push32(&mut v, 40);
    push32(&mut v, size);
    push32(&mut v, size * 2);
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&32u16.to_le_bytes());
    push32(&mut v, 0);
    push32(&mut v, size * size * 4 + mask_row * size);
    for _ in 0..4 {
        push32(&mut v, 0);
    }
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            v.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    for y in (0..size).rev() {
        let mut row = vec![0u8; mask_row as usize];
        for x in 0..size {
            if rgba[((y * size + x) * 4 + 3) as usize] == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        v.extend_from_slice(&row);
    }
    v
}

fn coff_resource_object(images: &[Vec<u8>]) -> Vec<u8> {
    const RT_ICON: u32 = 3;
    const RT_GROUP_ICON: u32 = 14;
    const LANG: u32 = 0x0409;
    const SUBDIR: u32 = 0x8000_0000;
    let n = images.len() as u32;

    // Group icon directory (the RT_GROUP_ICON payload).
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]);
    group.extend_from_slice(&(n as u16).to_le_bytes());
    for (i, (img, &s)) in images.iter().zip(SIZES.iter()).enumerate() {
        group.extend_from_slice(&[s as u8, s as u8, 0, 0]);
        group.extend_from_slice(&1u16.to_le_bytes());
        group.extend_from_slice(&32u16.to_le_bytes());
        group.extend_from_slice(&(img.len() as u32).to_le_bytes());
        group.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    // Layout: [root][type3 names][type14 names][lang dirs × (n+1)][data entries × (n+1)][blobs]
    let dir = |entries: u32| 16 + 8 * entries;
    let root_off = 0;
    let t3_off = root_off + dir(2);
    let t14_off = t3_off + dir(n);
    let lang_off = t14_off + dir(1);
    let entries_off = lang_off + dir(1) * (n + 1);
    let mut blob_off = entries_off + 16 * (n + 1);
    let blobs: Vec<&[u8]> = images
        .iter()
        .map(|v| v.as_slice())
        .chain(std::iter::once(group.as_slice()))
        .collect();

    let mut sec = Vec::new();
    let w32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    let header = |v: &mut Vec<u8>, ids: u16| {
        v.extend_from_slice(&[0u8; 12]);
        v.extend_from_slice(&0u16.to_le_bytes());
        v.extend_from_slice(&ids.to_le_bytes());
    };
    // Root: types ascending.
    header(&mut sec, 2);
    w32(&mut sec, RT_ICON);
    w32(&mut sec, SUBDIR | t3_off);
    w32(&mut sec, RT_GROUP_ICON);
    w32(&mut sec, SUBDIR | t14_off);
    // RT_ICON names 1..=n.
    header(&mut sec, n as u16);
    for i in 0..n {
        w32(&mut sec, i + 1);
        w32(&mut sec, SUBDIR | (lang_off + dir(1) * i));
    }
    // RT_GROUP_ICON name 1.
    header(&mut sec, 1);
    w32(&mut sec, 1);
    w32(&mut sec, SUBDIR | (lang_off + dir(1) * n));
    // Language dirs.
    for i in 0..=n {
        header(&mut sec, 1);
        w32(&mut sec, LANG);
        w32(&mut sec, entries_off + 16 * i);
    }
    // Data entries (OffsetToData is an RVA: relocated against the section symbol).
    let mut relocs = Vec::new();
    let mut blob_offsets = Vec::new();
    for b in &blobs {
        blob_offsets.push(blob_off);
        relocs.push(sec.len() as u32);
        w32(&mut sec, blob_off);
        w32(&mut sec, b.len() as u32);
        w32(&mut sec, 0);
        w32(&mut sec, 0);
        blob_off = (blob_off + b.len() as u32).next_multiple_of(8);
    }
    for (b, off) in blobs.iter().zip(blob_offsets) {
        sec.resize(off as usize, 0);
        sec.extend_from_slice(b);
    }
    sec.resize(sec.len().next_multiple_of(8), 0);

    // COFF object: header, one section header, raw data, relocations, symbols, strings.
    let raw_ptr = 20 + 40;
    let reloc_ptr = raw_ptr + sec.len() as u32;
    let sym_ptr = reloc_ptr + 10 * relocs.len() as u32;
    let mut o = Vec::new();
    o.extend_from_slice(&0x8664u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    w32(&mut o, 0);
    w32(&mut o, sym_ptr);
    w32(&mut o, 2); // section symbol + its aux record
    o.extend_from_slice(&0u16.to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    // Section header.
    o.extend_from_slice(b".rsrc\0\0\0");
    w32(&mut o, 0);
    w32(&mut o, 0);
    w32(&mut o, sec.len() as u32);
    w32(&mut o, raw_ptr);
    w32(&mut o, reloc_ptr);
    w32(&mut o, 0);
    o.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    w32(&mut o, 0x4030_0040); // INITIALIZED_DATA | ALIGN_4BYTES | MEM_READ
    o.extend_from_slice(&sec);
    for r in &relocs {
        w32(&mut o, *r);
        w32(&mut o, 0); // symbol index 0 = the section symbol
        o.extend_from_slice(&3u16.to_le_bytes()); // IMAGE_REL_AMD64_ADDR32NB
    }
    // Symbol: ".rsrc", section 1, static, 1 aux.
    o.extend_from_slice(b".rsrc\0\0\0");
    w32(&mut o, 0);
    o.extend_from_slice(&1i16.to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    o.push(3);
    o.push(1);
    // Aux section-definition record.
    w32(&mut o, sec.len() as u32);
    o.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    w32(&mut o, 0);
    o.extend_from_slice(&0u16.to_le_bytes());
    o.extend_from_slice(&[0, 0, 0, 0]);
    // Empty string table.
    w32(&mut o, 4);
    o
}
