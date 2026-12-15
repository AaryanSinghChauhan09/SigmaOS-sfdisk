//! sfdisk — partition table tool.

use sigmaos_sfdisk::{human_sectors, read_table, TableKind};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "sfdisk [OPTIONS] DEVICE
Partition table manipulator (read/dump/verify).

Options:
  -d, --dump        dump partition table as sfdisk script
  --json            JSON output
  -l, --list        list partitions
  -V, --verify      verify partition table
  -J, --json        JSON
  -n, --no-act      (alias for dump dry behavior)
  -s, --script      (same as --dump)
  -q, --quiet       suppress warnings
  -v, --verbose     verbose
  -h, --help        this help
  -V2, --version    version (use --version)
";

fn main() -> ExitCode {
    let mut dump = false;
    let mut json = false;
    let mut list = false;
    let mut verify = false;
    let mut quiet = false;
    let mut device: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("sfdisk 0.1.0 (SigmaOS)");
                return ExitCode::SUCCESS;
            }
            "-d" | "--dump" | "-s" | "--script" => dump = true,
            "--json" | "-J" => json = true,
            "-l" | "--list" => list = true,
            "-V" | "--verify" => verify = true,
            "-q" | "--quiet" => quiet = true,
            "-v" | "--verbose" => {}
            "-n" | "--no-act" => {}
            _ if a.starts_with('-') => {
                eprintln!("sfdisk: invalid option: {a}");
                return ExitCode::from(1);
            }
            _ => device = Some(a),
        }
    }
    let dev = match device {
        Some(d) => PathBuf::from(d),
        None => {
            eprintln!("sfdisk: no device specified");
            return ExitCode::from(1);
        }
    };
    let table = match read_table(&dev) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("sfdisk: {e}");
            return ExitCode::from(1);
        }
    };
    if !quiet {
        for w in &table.warnings {
            eprintln!("Warning: {w}");
        }
    }
    let kind_str = match table.kind {
        TableKind::Gpt => "gpt",
        TableKind::Mbr => "dos",
        TableKind::Protective => "protective",
    };
    if json {
        let mut out = String::from("{\"partitiontable\":{\"label\":\"");
        out.push_str(kind_str);
        out.push_str("\",\"device\":\"");
        out.push_str(&dev.to_string_lossy());
        out.push_str("\",\"unit\":\"sectors\",\"sectorsize\":");
        out.push_str(&table.sector_size.to_string());
        out.push_str(",\"partitions\":[");
        for (i, p) in table.partitions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"node\":\"/dev/{}{}\",\"start\":{},\"size\":{},\"type\":\"{}\",\"uuid\":\"{}\"}}",
                dev.file_name().unwrap().to_string_lossy(), p.number,
                p.start, p.sectors, p.type_name, p.uuid
            ));
        }
        out.push_str("]}}");
        println!("{out}");
        return ExitCode::SUCCESS;
    }
    if dump {
        println!("label: {kind_str}");
        println!("label-id: {}", table.disk_guid.to_uppercase());
        println!("device: {}", dev.display());
        println!("unit: sectors");
        if let Some(last) = table.partitions.iter().map(|p| p.end).max() {
            println!("first-lba: 34");
            println!("last-lba: {}", last);
        }
        println!("sector-size: {}", table.sector_size);
        let base = dev.file_name().unwrap().to_string_lossy().to_string();
        for p in &table.partitions {
            print!(
                "{}{} : start={:>12}, size={:>12}, type=",
                base, p.number, p.start, p.sectors
            );
            print!("{}", p.ptype.to_uppercase());
            if !p.uuid.is_empty() {
                print!(", uuid={}", p.uuid.to_uppercase());
            }
            if !p.name.is_empty() {
                print!(", name=\"{}\"", p.name);
            }
            println!();
        }
        return ExitCode::SUCCESS;
    }
    if verify {
        // verify: check for overlaps and bounds
        let mut problems = 0;
        let mut sorted: Vec<_> = table.partitions.iter().collect();
        sorted.sort_by_key(|p| p.start);
        for w in pairwise(&sorted) {
            let (a, b) = w;
            if b.start <= a.end {
                eprintln!(
                    "{}: partition {} overlaps partition {}",
                    dev.display(),
                    b.number,
                    a.number
                );
                problems += 1;
            }
        }
        for p in &table.partitions {
            if p.end >= table.total_sectors {
                eprintln!(
                    "{}: partition {} extends past end of device",
                    dev.display(),
                    p.number
                );
                problems += 1;
            }
        }
        if problems == 0 {
            println!("{}: partition table OK", dev.display());
        }
        return if problems == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }
    // default: list (sfdisk -l style)
    println!("Disklabel type: {kind_str}");
    if !table.disk_guid.is_empty() {
        println!("Disk identifier: {}", table.disk_guid.to_uppercase());
    }
    println!();
    println!("Device          Start       End   Sectors   Size Type");
    for p in &table.partitions {
        let node = format!("{}{}", dev.display(), p.number);
        println!(
            "{:<18} {:>8} {:>9} {:>8} {:>5} {}",
            node,
            p.start,
            p.end,
            p.sectors,
            human_sectors(p.sectors, table.sector_size),
            p.type_name
        );
    }
    ExitCode::SUCCESS
}

fn pairwise<T>(v: &[T]) -> Vec<(&T, &T)> {
    v.windows(2).map(|w| (&w[0], &w[1])).collect()
}
