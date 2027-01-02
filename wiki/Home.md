# SigmaOS-sfdisk

sfdisk(8)-compatible partition table tool

**Status:** Implemented · stability `stable` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sfdisk`, `sigmaos-sfdisk`
- **Depends on:** none declared
- **Test evidence:** `cargo test: GPT+MBR fixtures; verified vs real sfdisk on parted-created image`
- **Next milestone:** Hardware and runtime integration

## Overview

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

## What's next

- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-sfdisk)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
