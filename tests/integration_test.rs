use sigmaos_sfdisk::{human_sectors, read_table, TableKind};
use std::fs;
use std::path::PathBuf;

fn gpt_image() -> PathBuf {
    // Build a minimal GPT image: protective MBR + header + 4 entries.
    let p = std::env::temp_dir().join(format!(
        "sfdisk-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let total = 2048usize * 512;
    let mut img = vec![0u8; total];
    // protective MBR: entry0 type 0xEE covering whole disk
    img[0x1BE] = 0x00;
    img[0x1BE + 4] = 0xEE;
    img[0x1BE + 8..0x1BE + 12].copy_from_slice(&1u32.to_le_bytes());
    img[0x1BE + 12..0x1BE + 16].copy_from_slice(&2047u32.to_le_bytes());
    img[510] = 0x55;
    img[511] = 0xAA;
    // GPT header at LBA1
    let h = 512;
    img[h..h + 8].copy_from_slice(b"EFI PART");
    img[h + 72..h + 80].copy_from_slice(&2u64.to_le_bytes()); // entries LBA
    img[h + 80..h + 84].copy_from_slice(&128u32.to_le_bytes());
    img[h + 84..h + 88].copy_from_slice(&128u32.to_le_bytes()); // entry size
                                                                // disk guid at h+56
    img[h + 56..h + 72].copy_from_slice(&[0x11u8; 16]);
    // entries at LBA2
    let e = 1024;
    // entry1: linux fs, start 2048 size 100352
    let linux_guid: [u8; 16] = {
        // 0fc63daf-8483-4772-8e79-3d69d8477de4 in GPT LE field order
        [
            0xaf, 0x3d, 0xc6, 0x0f, 0x83, 0x84, 0x72, 0x47, 0x8e, 0x79, 0x3d, 0x69, 0xd8, 0x47,
            0x7d, 0xe4,
        ]
    };
    img[e..e + 16].copy_from_slice(&linux_guid);
    img[e + 32..e + 40].copy_from_slice(&2048u64.to_le_bytes());
    img[e + 40..e + 48].copy_from_slice(&102399u64.to_le_bytes());
    // name "primary" UTF-16LE at e+56
    for (i, c) in "primary".encode_utf16().enumerate() {
        img[e + 56 + i * 2..e + 58 + i * 2].copy_from_slice(&c.to_le_bytes());
    }
    fs::write(&p, &img).unwrap();
    p
}

fn mbr_image() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "sfdisk-mbr-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut img = vec![0u8; 512 * 100];
    // entry0: bootable linux at lba 2048 size 10000
    img[0x1BE] = 0x80;
    img[0x1BE + 4] = 0x83;
    img[0x1BE + 8..0x1BE + 12].copy_from_slice(&2048u32.to_le_bytes());
    img[0x1BE + 12..0x1BE + 16].copy_from_slice(&10000u32.to_le_bytes());
    // entry1: extended 0x0f at 12048 size 5000
    img[0x1BE + 16] = 0x00;
    img[0x1BE + 16 + 4] = 0x0F;
    img[0x1BE + 16 + 8..0x1BE + 16 + 12].copy_from_slice(&12048u32.to_le_bytes());
    img[0x1BE + 16 + 12..0x1BE + 16 + 16].copy_from_slice(&5000u32.to_le_bytes());
    img[510] = 0x55;
    img[511] = 0xAA;
    fs::write(&p, &img).unwrap();
    p
}

#[test]
fn reads_gpt_table() {
    let p = gpt_image();
    let t = read_table(&p).unwrap();
    assert_eq!(t.kind, TableKind::Gpt);
    assert_eq!(t.partitions.len(), 1);
    let part = &t.partitions[0];
    assert_eq!(part.start, 2048);
    assert_eq!(part.end, 102399);
    assert_eq!(part.sectors, 100352);
    assert_eq!(part.type_name, "Linux filesystem");
    assert_eq!(part.name, "primary");
    assert!(part.uuid.starts_with("454003f2") == false); // uuid field zero in fixture
    fs::remove_file(&p).unwrap();
}

#[test]
fn reads_mbr_table() {
    let p = mbr_image();
    let t = read_table(&p).unwrap();
    assert_eq!(t.kind, TableKind::Mbr);
    assert_eq!(t.partitions.len(), 2);
    assert!(t.partitions[0].bootable);
    assert_eq!(t.partitions[0].type_name, "Linux");
    assert_eq!(t.partitions[0].sectors, 10000);
    assert_eq!(t.partitions[1].type_name, "Extended LBA");
    fs::remove_file(&p).unwrap();
}

#[test]
fn human_sizes() {
    assert_eq!(human_sectors(100352, 512), "49M");
    assert_eq!(human_sectors(102367, 512), "50M");
    assert_eq!(human_sectors(2048, 512), "1M");
}
