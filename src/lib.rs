//! SigmaOS-sfdisk — sfdisk(8)-compatible partition table tool.
//!
//! Reads MBR (including protective/hybrid) and GPT partition tables
//! from block devices or image files: partition list, `--dump`
//! script format, `--json`, `--verify`. Partition *editing* is a
//! separate milestone.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// I/O failure.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// Unsupported/corrupt table.
    #[error("{0}")]
    Parse(String),
}

/// Result alias.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// Partition table kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    /// DOS/MBR partition table.
    Mbr,
    /// GUID Partition Table.
    Gpt,
    /// Protective MBR only (no usable partitions).
    Protective,
}

/// One partition entry.
#[derive(Debug, Clone)]
pub struct Partition {
    /// Partition number (1-based).
    pub number: u32,
    /// Start LBA.
    pub start: u64,
    /// End LBA (inclusive).
    pub end: u64,
    /// Size in sectors.
    pub sectors: u64,
    /// Partition type: MBR hex byte or GPT type GUID string.
    pub ptype: String,
    /// Human type name (e.g. "Linux filesystem", "EFI System").
    pub type_name: String,
    /// Unique partition GUID (GPT only).
    pub uuid: String,
    /// Partition name (GPT only, UTF-16 decoded).
    pub name: String,
    /// Bootable flag (MBR).
    pub bootable: bool,
}

/// Parsed partition table.
#[derive(Debug, Clone)]
pub struct Table {
    /// Table kind.
    pub kind: TableKind,
    /// Sector size (512 or 4096).
    pub sector_size: u32,
    /// Total sectors (device size).
    pub total_sectors: u64,
    /// Disk GUID (GPT header).
    pub disk_guid: String,
    /// Partitions.
    pub partitions: Vec<Partition>,
    /// Warnings.
    pub warnings: Vec<String>,
}

const MBR_SIG: u16 = 0xAA55;
const GPT_SIG: &[u8; 8] = b"EFI PART";
const BLOCK_SIZE: u64 = 512;

fn read_at(f: &mut File, off: u64, buf: &mut [u8]) -> io::Result<usize> {
    f.seek(SeekFrom::Start(off))?;
    f.read(buf)
}

fn guid_to_string(b: &[u8]) -> String {
    if b.len() < 16 {
        return String::new();
    }
    // GPT GUID: first 3 fields little-endian
    let d1 = u32::from_le_bytes(b[0..4].try_into().unwrap());
    let d2 = u16::from_le_bytes(b[4..6].try_into().unwrap());
    let d3 = u16::from_le_bytes(b[6..8].try_into().unwrap());
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}",
        d1,
        d2,
        d3,
        b[8],
        b[9],
        b[10..16]
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>()
    )
}

fn utf16_name(b: &[u8]) -> String {
    let mut s = String::new();
    for c in b.chunks(2) {
        if c.len() < 2 {
            break;
        }
        let v = u16::from_le_bytes([c[0], c[1]]);
        if v == 0 {
            break;
        }
        s.push(char::from_u32(v as u32).unwrap_or('\u{fffd}'));
    }
    s
}

/// Well-known GPT partition type GUIDs → names.
fn gpt_type_name(guid: &str) -> &'static str {
    match guid {
        "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" => "EFI System",
        "e3c9e316-0b5c-4db8-817d-f92df00215ae" => "BIOS boot",
        "0fc63daf-8483-4772-8e79-3d69d8477de4" => "Linux filesystem",
        "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f" => "Linux swap",
        "393219f7-45a1-4482-bd23-506c23aaefdf" => "Linux LVM",
        "a19d880f-05fc-4d3b-a006-743f0f84911e" => "Linux RAID",
        "48465300-0000-11aa-aa11-00306543ecac" => "Apple HFS+",
        "7c3457ef-0000-11aa-aa11-00306543ecac" => "Apple APFS",
        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" => "Windows data",
        "de94bba4-06d1-4d40-a16a-bfd50179d6ac" => "Windows recovery",
        "21686148-6449-6e6f-744e-656564454649" => "BIOS boot",
        _ => "Unknown",
    }
}

/// Well-known MBR type bytes → names.
fn mbr_type_name(t: u8) -> &'static str {
    match t {
        0x00 => "Empty",
        0x07 => "HPFS/NTFS/exFAT",
        0x0b | 0x0c => "FAT32",
        0x0e => "FAT16 LBA",
        0x0f => "Extended LBA",
        0x05 => "Extended",
        0x82 => "Linux swap",
        0x83 => "Linux",
        0x8e => "Linux LVM",
        0xee => "GPT protective",
        0xef => "EFI System",
        0xda => "Non-FS data",
        _ => "Unknown",
    }
}

/// Read and parse a partition table from `path`.
pub fn read_table(path: &Path) -> ComponentResult<Table> {
    let mut f = File::open(path)?;
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let total_sectors = size / BLOCK_SIZE;
    if total_sectors < 1 {
        return Err(ComponentError::Parse("image too small".into()));
    }
    // Read sector 0 (MBR).
    let mut sec0 = [0u8; 512];
    read_at(&mut f, 0, &mut sec0)?;
    let mut warnings = Vec::new();
    let mbr_sig = u16::from_le_bytes(sec0[510..512].try_into().unwrap());
    if mbr_sig != MBR_SIG {
        warnings.push("sector 0 does not have an MBR signature".to_string());
    }

    // Check GPT: protective MBR type 0xEE at entry 0, "EFI PART" at LBA1.
    let mbr_entries = parse_mbr(&sec0);
    let has_protective = mbr_entries.iter().any(|e| e.ptype == 0xee);
    let mut gpt_hdr = [0u8; 512];
    let gpt_present = if has_protective {
        read_at(&mut f, BLOCK_SIZE, &mut gpt_hdr)? >= 512 && &gpt_hdr[0..8] == GPT_SIG
    } else {
        false
    };
    let sector_size = if gpt_present {
        // bytes_per_sector at gpt header offset 12 (u32)
        let bps = u32::from_le_bytes(gpt_hdr[12..16].try_into().unwrap_or([0, 2, 0, 0]));
        if (512..=4096).contains(&bps) {
            bps
        } else {
            512
        }
    } else {
        512
    };

    if gpt_present {
        return parse_gpt(&mut f, &gpt_hdr, sector_size, total_sectors, &mut warnings);
    }
    if has_protective {
        warnings.push("protective MBR present but no valid GPT header".into());
        return Ok(Table {
            kind: TableKind::Protective,
            sector_size: 512,
            total_sectors,
            disk_guid: String::new(),
            partitions: Vec::new(),
            warnings,
        });
    }
    // Plain MBR.
    let partitions: Vec<Partition> = mbr_entries
        .into_iter()
        .enumerate()
        .filter(|(_, e)| e.status != 0 || e.start_lba != 0 || e.size_lba != 0)
        .map(|(i, e)| Partition {
            number: (i + 1) as u32,
            start: e.start_lba,
            end: e.start_lba + e.size_lba.saturating_sub(1),
            sectors: e.size_lba,
            ptype: format!("{:02x}", e.ptype),
            type_name: mbr_type_name(e.ptype).to_string(),
            uuid: String::new(),
            name: String::new(),
            bootable: e.status == 0x80,
        })
        .collect();
    Ok(Table {
        kind: TableKind::Mbr,
        sector_size: 512,
        total_sectors,
        disk_guid: String::new(),
        partitions,
        warnings,
    })
}

struct MbrEntry {
    status: u8,
    ptype: u8,
    start_lba: u64,
    size_lba: u64,
}

fn parse_mbr(sec0: &[u8; 512]) -> Vec<MbrEntry> {
    let mut out = Vec::new();
    for i in 0..4 {
        let off = 0x1BE + i * 16;
        let e = &sec0[off..off + 16];
        out.push(MbrEntry {
            status: e[0],
            ptype: e[4],
            start_lba: u32::from_le_bytes(e[8..12].try_into().unwrap()) as u64,
            size_lba: u32::from_le_bytes(e[12..16].try_into().unwrap()) as u64,
        });
    }
    out
}

fn parse_gpt(
    f: &mut File,
    hdr: &[u8; 512],
    sector_size: u32,
    total_sectors: u64,
    warnings: &mut Vec<String>,
) -> ComponentResult<Table> {
    // GPT header fields
    let part_lba = u64::from_le_bytes(hdr[72..80].try_into().unwrap());
    let num_entries = u32::from_le_bytes(hdr[80..84].try_into().unwrap());
    let entry_size = u32::from_le_bytes(hdr[84..88].try_into().unwrap());
    let disk_guid = guid_to_string(&hdr[56..72]);
    if entry_size == 0 || entry_size > 4096 {
        return Err(ComponentError::Parse("bad GPT entry size".into()));
    }
    // entries may span multiple sectors
    let entries_bytes = (num_entries as u64) * (entry_size as u64);
    let entries_lba = part_lba;
    let mut buf = vec![0u8; entries_bytes.min(1024 * 1024) as usize];
    read_at(f, entries_lba * sector_size as u64, &mut buf)?;
    let mut partitions = Vec::new();
    for i in 0..num_entries.min(128) as usize {
        let off = i * entry_size as usize;
        if off + 128 > buf.len() {
            break;
        }
        let e = &buf[off..off + entry_size as usize];
        let type_guid = guid_to_string(&e[0..16]);
        if type_guid == "00000000-0000-0000-0000-000000000000" {
            continue;
        }
        let first = u64::from_le_bytes(e[32..40].try_into().unwrap());
        let last = u64::from_le_bytes(e[40..48].try_into().unwrap());
        if first == 0 && last == 0 {
            continue;
        }
        partitions.push(Partition {
            number: (i + 1) as u32,
            start: first,
            end: last,
            sectors: last.saturating_sub(first) + 1,
            ptype: type_guid.clone(),
            type_name: gpt_type_name(&type_guid).to_string(),
            uuid: guid_to_string(&e[16..32]),
            name: utf16_name(&e[56..128.min(e.len())]),
            bootable: false,
        });
    }
    // sanity: partitions within disk
    for p in &partitions {
        if p.end >= total_sectors {
            warnings.push(format!("partition {} extends past end of disk", p.number));
        }
    }
    Ok(Table {
        kind: TableKind::Gpt,
        sector_size,
        total_sectors,
        disk_guid,
        partitions,
        warnings: warnings.clone(),
    })
}

/// Human size (sfdisk uses K/M/G suffixes on sectors*512).
pub fn human_sectors(sectors: u64, sector_size: u32) -> String {
    let bytes = sectors as u128 * sector_size as u128;
    const UNITS: [&str; 5] = ["", "K", "M", "G", "T"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{}B", bytes)
    } else if v.fract() == 0.0 || (v - v.round()).abs() < 0.05 {
        format!("{:.0}{}", v.round(), UNITS[i])
    } else {
        format!("{:.1}{}", v, UNITS[i])
    }
}
