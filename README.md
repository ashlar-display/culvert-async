# culvert-async

[![CI](https://github.com/ashlar-display/culvert-async/actions/workflows/ci.yml/badge.svg)](https://github.com/ashlar-display/culvert-async/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/culvert-async.svg)](https://crates.io/crates/culvert-async)
[![docs.rs](https://docs.rs/culvert-async/badge.svg)](https://docs.rs/culvert-async)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rustc-1.85+-orange.svg)](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0.html)
[![SLSA Level 2](https://slsa.dev/images/gh-badge-level2.svg)](https://slsa.dev)
[![trusted publishing only](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fcrates.io%2Fapi%2Fv1%2Fcrates%2Fculvert-async&query=%24.crate.trustpub_only&label=trusted%20publishing%20only)](#verifying-releases)

> **Part of [Ashlar](https://ashlar-display.org)** — a display connection stack in Rust,
> HDMI 2.1 first: from EDID parsing through mode negotiation to FRL link training.
> See [all crates](https://ashlar-display.org/crates.html).

Async typed access to the HDMI 2.1 SCDC register map.

`culvert-async` is the async companion to [`culvert`]: culvert's `Scdc` client with
`async fn` methods over an [`hdmi_hal_async::scdc::ScdcTransport`]. The register map is
culvert's — every address, bit and protocol check comes from `culvert::codec`, and
culvert-async only performs the reads and writes — so the sync and async clients always
agree. All register types and error types are re-exported from `culvert` so callers do not
need both crates.

## Usage

```sh
cargo add culvert-async
```

Wrap your async transport in `Scdc` and await typed methods:

```rust
# use core::convert::Infallible;
# // A sink ready for FRL training, with FLT_update pending and 5 errors on lane 0.
# struct Registers([u8; 256]);
# impl culvert_async::ScdcTransport for Registers {
#     type Error = Infallible;
#     async fn read(&self, reg: u8) -> Result<u8, Infallible> { Ok(self.0[reg as usize]) }
#     async fn write(&mut self, reg: u8, value: u8) -> Result<(), Infallible> {
#         if reg == 0x10 {
#             self.0[0x10] &= !value; // Update_0: write 1 to clear
#         } else {
#             self.0[reg as usize] = value;
#         }
#         Ok(())
#     }
#     async fn read_block(&self, reg: u8, buf: &mut [u8]) -> Result<(), Infallible> {
#         hdmi_hal_async::scdc::read_block_bytewise(self, reg, buf).await
#     }
# }
# fn main() -> Result<(), culvert_async::ScdcError<Infallible>> {
# pollster::block_on(async {
# let mut regs = [0u8; 256];
# regs[0x40] = 0x40; // Status_Flags_0: FLT_ready
# regs[0x10] = 0x20; // Update_0: FLT_update
# regs[0x50] = 0x05; // lane 0 errors, low byte
# regs[0x51] = 0x80; // lane 0 errors, high byte: valid
# regs[0x56] = 0x7B; // CED checksum: 0x50..=0x56 sum to zero
# let transport = Registers(regs);
use culvert_async::{ClearableUpdateFlags, FfeLevels, FrlConfig, FrlRate, Scdc, TmdsConfig};

let mut scdc = Scdc::new(transport);

// Version negotiation
let sink_ver = scdc.read_sink_version().await?;
scdc.write_source_version(1).await?;

// Enable TMDS scrambling
scdc.write_tmds_config(TmdsConfig {
    scrambling_enable: true,
    high_tmds_clock_ratio: true,
}).await?;

// Wait for the sink to be ready, then request an FRL rate
let flags = scdc.read_status_flags().await?;
if flags.flt_ready {
    scdc.write_frl_config(FrlConfig::new(
        FrlRate::Rate12Gbps4Lanes,
        FfeLevels::new(3).unwrap(),
    )).await?;
}

// On FLT_Update, read the pattern each lane requests, then acknowledge the flag
let updates = scdc.read_update_flags().await?;
if updates.flt_update {
    let requests = scdc.read_ltp_requests().await?;
    scdc.clear_update_flags(ClearableUpdateFlags::new(false, false, false, false, true, false)).await?;
    if requests.all_trained() {
        // training passed; wait for FRL_Start in the update flags
    }
}

// Read per-lane character error counts, the CED block in one read, checksum checked
let reading = scdc.read_ced(FrlRate::Rate12Gbps4Lanes.lanes()).await?;
for warning in reading.iter_warnings() {
    // e.g. a checksum mismatch: the counts may be torn; read again or distrust them
}
if let Some(count) = reading.counters.lane0 {
    // lane 0 has a valid error count
}
# assert_eq!(reading.counters.lane0.map(|c| c.value()), Some(5));
# assert_eq!(reading.iter_warnings().count(), 0);
# let regs = scdc.into_transport().0;
# assert_eq!(regs[0x02], 1); // Source_Version written
# assert_eq!(regs[0x20], 0x03); // TMDS_Config: scrambling, 1/40 clock ratio
# assert_eq!(regs[0x31], 0x36); // Config_1: 12 Gbps × 4 lanes, FFE levels 3
# assert_eq!(regs[0x10] & 0x20, 0); // FLT_update acknowledged
# Ok(())
# })
# }
```

To stop early, check a deadline before each call rather than dropping a future in flight;
`Scdc`'s documentation says what a dropped call may have done, method by method.

To use `culvert-async` as the SCDC backend for `plumbob-async`'s link training state
machine, enable the `plumbob-async` feature:

```sh
cargo add culvert-async --features plumbob-async
cargo add plumbob-async
```

`Scdc<T>` then implements `plumbob_async::ScdcClient` automatically, and so does
`&mut Scdc<T>`, so a trainer can borrow the client.

Training through `Scdc<T>` can run on a multi-threaded executor when the transport is
`Send` and `Sync` and its futures are `Send`. Code generic over the transport and the PHY
proves that with the `Send` twins: bound the transport by `SendScdcTransport`
(re-exported here) and the PHY by `SendFrlPhy` (re-exported by plumbob-async), and by the
twins alone. The trainer's delay is then a `SendDelay`, and its clock and cancel flag
`Sync`. Code generic over the SCDC client, bounded by plumbob-async's `SendScdcClient`,
takes `SendScdc<T>` in place of `Scdc<T>`; see
[`doc/architecture.md`](doc/architecture.md) ("`Send` futures").

## Register coverage

| Register group            | Addresses   | Methods |
|---------------------------|-------------|---------|
| Version                   | 0x01–0x02   | `read_sink_version`, `write_source_version` |
| Update flags              | 0x10        | `read_update_flags`, `clear_update_flags` |
| TMDS / scrambling         | 0x20–0x21   | `write_tmds_config`, `read_tmds_config`, `update_tmds_config`, `read_scrambler_status` |
| FRL config                | 0x30–0x31   | `write_config_0`, `write_frl_config` |
| Source test configuration | 0x35        | `read_source_test_config` |
| Status flags              | 0x40        | `read_status_flags` |
| LTP requests              | 0x41–0x42   | `read_ltp_requests` |
| Character Error Detection | 0x50–0x58 (checksum at 0x56) | `read_ced` |
| RS correction count       | 0x59–0x5A   | `read_rs_correction` |

The register map is culvert's (`culvert::codec`); its sources are described in culvert's
architecture document, and registers not yet covered in culvert's roadmap.

## Features

| Feature         | Default | Description |
|-----------------|---------|-------------|
| `plumbob-async` | no      | Implements `plumbob_async::ScdcClient` for `Scdc<T>` and `&mut Scdc<T>`, and `SendScdcClient` for `SendScdc<T>` and `&mut SendScdc<T>` |

## `no_std`

`culvert-async` is `#![no_std]` throughout. All output types are stack-allocated; no
allocator is required in any configuration.

## Stack position

```mermaid
flowchart LR
    dt["display-types"]
    hal["hdmi-hal / hdmi-hal-async"]
    culvert["culvert"]
    culvert_async["culvert-async"]
    plumbob_async["plumbob-async"]
    spiritlevel_async["spiritlevel-async"]
    integration["link orchestrator, async (planned)"]

    dt --> culvert
    hal --> culvert
    hal --> culvert_async
    culvert --> culvert_async
    culvert_async -->|"implements ScdcClient"| plumbob_async
    spiritlevel_async -->|"adapts Scdc, behind a feature"| culvert_async
    integration -.->|"will drive through its own trait"| plumbob_async
```

`plumbob-async` does not depend on `culvert-async`; culvert-async depends on plumbob-async
only with the optional `plumbob-async` feature, which makes `Scdc<T>` implement
`plumbob_async::ScdcClient`. Any crate that implements `ScdcClient` is substitutable.

## Out of scope

- **Sync API** — callers on sync transports use [`culvert`] directly.
- **Link training state machine** — the sequencing of FRL training belongs in
  `plumbob-async`. `culvert-async` provides the register operations; the state machine
  decides when to call them.
- **PHY configuration** — PHY operations (`FrlPhy`, `TmdsPhy`) are the concern of the link
  training and TMDS bring-up layers.
- **I²C / DDC transport** — platform backends implement
  `hdmi_hal_async::scdc::ScdcTransport`. `culvert-async` never touches I²C directly.

## Documentation

- [`doc/setup.md`](doc/setup.md) — build, test, coverage, and example commands
- [`doc/architecture.md`](doc/architecture.md) — role, scope, the client, the `plumbob-async`
  feature, and design principles
- [`doc/testing.md`](doc/testing.md) — testing strategy, transport harness, and CI expectations
- [`doc/roadmap.md`](doc/roadmap.md) — deferred register groups and planned API surfaces
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — how to contribute

## Verifying releases

Releases are built on GitHub Actions and attested with
[SLSA Build Level 2](https://slsa.dev) provenance (from 0.2.0). To verify a release
`.crate` against its signed provenance, install the
[GitHub CLI](https://cli.github.com/) and run:

```sh
gh attestation verify culvert-async-X.Y.Z.crate --repo ashlar-display/culvert-async
```

The release from before the repository moved to the `ashlar-display` organization (0.2.0)
was attested under its previous owner, and verifies against it:

```sh
gh attestation verify culvert-async-0.2.0.crate --owner DracoWhitefire \
  --signer-repo DracoWhitefire/culvert-async
```

The attested `.crate` is attached to each
[GitHub release](https://github.com/ashlar-display/culvert-async/releases).

Releases from 0.2.0 are uploaded through crates.io
[trusted publishing](https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html): the publish
workflow obtains a short-lived token via OpenID Connect instead of using a stored
API token. crates.io can also reject uploads made with an API token for this crate;
the badge above shows whether that setting is on. Each version's publishing details,
including the workflow run and commit, are available from the crates.io API:

```sh
curl -A "your-tool (contact)" https://crates.io/api/v1/crates/culvert-async/X.Y.Z
# see .version.trustpub_data
```

0.1.0 was uploaded by hand with an API token; it carries no provenance and has no GitHub
release.

## License

Licensed under the [Mozilla Public License 2.0](LICENSE).

[`culvert`]: https://crates.io/crates/culvert
[`hdmi_hal_async::scdc::ScdcTransport`]: https://docs.rs/hdmi-hal-async/latest/hdmi_hal_async/scdc/trait.ScdcTransport.html
