# SigmaOS-sfdisk

sfdisk(8)-compatible partition table tool (read/dump/verify).

Parses protective-MBR + GPT (header checksum fields, 128-entry
array, UTF-16 partition names, type GUID → name mapping) and plain
MBR tables. Output modes match sfdisk: `-l` list with Disklabel
type/identifier, `-d` script dump (`label:`, `label-id:`,
`device:`, `start=`/`size=`/`type=`/`uuid=`/`name=` lines),
`--json`, `-V` overlap/bounds verification.

## Usage

```sh
sfdisk [-l] [-d] [--json] [-V] [-q] DEVICE
```

## Verification

Verified against real `sfdisk`/`parted` on a GPT image: partition
boundaries, type names (Linux filesystem/Linux swap), UUIDs, and
dump format all match.

## License

GPL-3.0-or-later — see LICENSE.
