# Architecture

## Role

`culvert-async` is the async companion to `culvert`: typed access to the HDMI 2.1 SCDC
register map over an `hdmi_hal_async::scdc::ScdcTransport`. Its `Scdc<T>` has culvert's
methods as `async fn`s.

The register map itself is not duplicated. Every address, bit position and protocol check
lives in [`culvert::codec`], the I/O-free part of culvert; culvert-async's methods only
perform the reads and writes, `.await`ing the transport, and hand the bytes to `codec`.
The sync and async clients therefore share one register map: a fix in culvert reaches
both.

The crate also implements `plumbob_async::ScdcClient` for `Scdc<T>`, gated behind a
`plumbob-async` cargo feature: the async counterpart to culvert's `plumbob` feature, and
the hook that connects culvert-async to `plumbob-async`'s training.

All register types and error types are re-exported from `culvert`, so callers do not need
both crates.

---

## Scope

culvert-async covers:

- `Scdc<T>`: the client, wrapping an async `ScdcTransport`, with culvert's methods as
  `async fn`s:
  - version negotiation: `read_sink_version`, `write_source_version`,
  - scrambling control: `write_tmds_config`, `read_tmds_config`, `update_tmds_config`,
    `read_scrambler_status`,
  - update flags: `read_update_flags`, `clear_update_flags`,
  - FRL configuration and training: `write_config_0`, `write_frl_config`,
    `read_source_test_config`, `read_status_flags`, `read_ltp_requests`,
  - error counters: `read_ced` (the CED block in one read, checksum checked),
    `read_rs_correction`,
- re-exports of culvert's public types (`ScdcError`, `ProtocolError`,
  `ReadModifyWriteError`, `TmdsConfig`, `TmdsConfigReading`, `ScramblerStatus`, `Config0`,
  `FrlConfig`, `FfeLevels`, `FrlRate`, `SourceTestConfig`, `StatusFlags`, `LtpReq`,
  `LtpRequests`, `UpdateFlags`, `ClearableUpdateFlags`, `CedCount`, `CedCounters`,
  `HdmiLanes` (display-types', through culvert), `CedReading`, `CedWarning`,
  `RsCorrectionCount`),
  and of hdmi-hal-async's
  `ScdcTransport`, the bound on `Scdc<T>`, with its error classification (`DdcError`,
  `DdcErrorKind`, `NoAcknowledgeSource`),
- `SendScdc<T>`, the client for code bounded by a `Send` client trait (see "`Send`
  futures"),
- the `plumbob_async::ScdcClient` implementation for `Scdc<T>` and the `SendScdcClient`
  one for `SendScdc<T>`, behind the `plumbob-async` cargo feature.

The following are out of scope:

- **Protocol logic** — register addresses, bit encoding and decoding, and protocol checks
  are `culvert::codec`'s. culvert-async adds no protocol logic.
- **Sync API** — callers on sync transports use `culvert` directly.
- **Link training state machine** — `plumbob`'s, which `plumbob-async` drives.
- **I²C / DDC transport** — platform backends implement `hdmi_hal_async::scdc::ScdcTransport`.
  culvert-async never touches I²C directly.
- **New register coverage** — registers on culvert's roadmap are added to culvert first;
  culvert-async gains the async method in its next release.

---

## Dependencies

```
display-types  ─┐
hdmi-hal       ─┼─►  culvert          ─┐
                │                      │
hdmi-hal       ─┴─►  hdmi-hal-async  ─┴─►  culvert-async  ──►  plumbob-async
```

- `culvert` — the register map (`culvert::codec`) and all shared types, re-exported here.
- `hdmi-hal-async` — the async `ScdcTransport` trait.
- `plumbob-async` (optional) — the `ScdcClient` trait that `Scdc<T>` implements. The
  feature also enables culvert's `plumbob` feature, for its type conversions.

---

## The `Scdc<T>` Client

`Scdc<T>` is culvert's `Scdc<T>` with an async transport: a thin, stateless client that
owns the transport.

```rust
impl<T: hdmi_hal_async::scdc::ScdcTransport> Scdc<T> {
    pub fn new(transport: T) -> Self;
    pub fn into_transport(self) -> T;

    pub async fn read_sink_version(&mut self) -> Result<u8, ScdcError<T::Error>>;
    pub async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), ScdcError<T::Error>>;
    pub async fn read_ltp_requests(&mut self) -> Result<LtpRequests, ScdcError<T::Error>>;
    pub async fn read_ced(&mut self, lanes: HdmiLanes) -> Result<CedReading, ScdcError<T::Error>>;
    // … one async method per culvert method
}
```

Each method reads or writes the registers `culvert::codec` names and converts with the
matching `codec` function:

```rust
pub async fn read_ced(&mut self, lanes: HdmiLanes) -> Result<CedReading, ScdcError<T::Error>> {
    let mut block = [0; codec::CED_BLOCK_LEN];
    self.transport
        .read_block(codec::CED_BLOCK_START, &mut block)
        .await
        .map_err(ScdcError::Transport)?;
    Ok(codec::decode_ced_block(&block, lanes))
}
```

The three multi-register reads — `read_ltp_requests` (0x41–0x42), `read_ced` (0x50–0x58)
and `read_rs_correction` (0x59–0x5A) — are each one `read_block`: one transaction, so the
transport does not split their registers; whether the sink holds them still is up to the
sink, and a bytewise transport or a bus driver that reads byte by byte splits them anyway.
The CED checksum, the one protection that holds on every transport and adapter, is checked
by `decode_ced_block`, which returns the counters with a
`CedWarning` when it fails rather than an error; culvert's `doc/architecture.md`
("Character Error Detection", "Error Handling") records the coverage, its sources, how
the counters behave and why a mismatch is a warning.

The semantics of every method are culvert's; the only difference is that register
accesses yield to the executor rather than blocking.

---

## The `plumbob-async` Feature

culvert-async implements `plumbob_async::ScdcClient` for `Scdc<T>`, gated behind a
`plumbob-async` cargo feature.

```sh
# a crate using both
cargo add culvert-async --features plumbob-async
cargo add plumbob-async
```

Each of the eight `ScdcClient` methods awaits one culvert-async method, exactly as
culvert's `plumbob` feature calls one culvert method. The conversions between culvert's
register types and plumbob's are culvert's own `From` impls — the feature enables
`culvert/plumbob` to get them — so the sync and async adapters convert identically.

**Waits and stopping early** are plumbob's. `Scdc` holds no state and does not wait
between calls: plumbob-async's trainer awaits the `Delay` it is given between the reads of
a wait, limits each wait on its `Clock`, and stops on its `Cancel` flag. Nothing needs to
wrap `Scdc<T>` for that. Its `ScdcError` implements `DdcError`, as plumbob requires.

---

## Module Structure

```
src/
  lib.rs               — #![no_std], re-exports, module declarations, crate-level docs
  send.rs              — SendScdc<T>, with its SendScdcClient impls (cfg feature = "plumbob-async")
  client/
    mod.rs             — Scdc<T>, new, into_transport
    version.rs         — read_sink_version, write_source_version
    scrambling.rs      — write_tmds_config, read_tmds_config, update_tmds_config,
                         read_scrambler_status
    update.rs          — read_update_flags, clear_update_flags
    frl.rs             — write_config_0, write_frl_config, read_source_test_config,
                         read_status_flags, read_ltp_requests
    ced.rs             — read_ced, read_rs_correction
    plumbob_client.rs  — plumbob_async::ScdcClient impl (cfg feature = "plumbob-async")
    test_transport.rs  — async TestTransport (cfg test)
tests/
  plumbob_async.rs     — end-to-end training through Scdc<T> (cfg feature = "plumbob-async")
```

The layout matches culvert's module for module, and the client modules, their tests and
the example are culvert's with `async`/`.await`, so the two crates stay easy to compare.

---

## `no_std` Compatibility

culvert-async is `#![no_std]`. The async transport trait and all return types require no
allocator. `Scdc<T>` holds only the transport; `ScdcError<E>` is stack-allocated. The full
API is available in bare `no_std` environments, consistent with culvert and the rest of
the stack. CI builds the crate, with and without the `plumbob-async` feature, for
`thumbv7em-none-eabi`, a target without `std`.

`#![allow(async_fn_in_trait)]` is not needed in culvert-async: the crate implements async
traits but does not define them. The lint applies to trait definitions, not to implementors.

---

## `Send` futures

`Scdc<T>`'s futures are `Send` when the transport's are and the transport is `Send` and
`Sync`: a future holds `&mut Scdc<T>`, and `ScdcTransport::read` takes `&self`, so a future
that reads holds `&T` as well. A transport with a
`Cell` or `RefCell` inside is therefore fine on a single-threaded executor and cannot be
spawned on a multi-threaded one.

Code generic over the plain `ScdcTransport` cannot prove the futures `Send` at all: an
`async fn` in a trait promises nothing about its future. Generic code bounds the
transport by hdmi-hal-async's `Send` twin, `SendScdcTransport` (`Send + Sync`, with `Send`
futures and errors), and the PHY by `SendFrlPhy`. Then training through the plain
`Scdc<T>` is `Send`, with a `SendDelay` and a `Sync` clock and cancel flag: `Scdc<T>`'s `ScdcClient` implementation is concrete, so the compiler
sees through it to the transport's futures. Code that names `Scdc<T>` needs no second
client type, and a test (`tests/plumbob_async.rs`) checks this at compile time. Bound by the twins alone: an added
`+ ScdcTransport` or `+ FrlPhy` makes the compiler use that bound instead of the blanket
implementation, and the futures are no longer known to be `Send`.

```rust
use culvert_async::{Scdc, SendScdcTransport};
use plumbob_async::{Clock, FrlTrainer, HdmiForumFrl, SendDelay, SendFrlPhy, TrainingConfig};

const RATES: &[HdmiForumFrl] = &[
    HdmiForumFrl::Rate12Gbps4Lanes,
    HdmiForumFrl::Rate6Gbps4Lanes,
];

fn spawn_training<T, P, K, D>(mut trainer: FrlTrainer<Scdc<T>, P, K, D>)
where
    T: SendScdcTransport + 'static,
    P: SendFrlPhy + 'static,
    K: Clock + Send + Sync + 'static,
    D: SendDelay + 'static,
{
    tokio::spawn(async move {
        let _ = trainer.train(RATES, &TrainingConfig::default()).await;
    });
}
```

Both twins are re-exported where the code needs them: `SendScdcTransport` from
culvert-async, `SendFrlPhy` from plumbob-async. `train_with_events` is `Send` too when its
callback is.

**`SendScdc<T>`.** Code generic over the client trait itself, bounded by plumbob-async's
`SendScdcClient`, takes no `Scdc<T>`: every `SendScdcClient` is an `ScdcClient` through a
blanket implementation, and `Scdc<T>` implements `ScdcClient` itself, so it cannot
implement both. `SendScdc<T>` wraps the client and implements `SendScdcClient` over a
`SendScdcTransport`, each method being `Scdc<T>`'s, and so does `&mut SendScdc<T>`, so one
client can be lent to each procedure in turn. The type is there without the `plumbob-async`
feature, so that other consumers' `Send` traits can be implemented for it. The register
methods are reached through `scdc_mut()`; the wrapper repeats none of them.

**Cancellation.** The first rule is hdmi-hal-async's: stop between calls (check a
deadline before each one) rather than dropping a future mid-flight, so no transaction is
cut short whatever the transport does. When a future is dropped anyway, `Scdc<T>` stays
usable — every method but `update_tmds_config` (a read, then a write) performs at most
one transport call, and none keeps state between calls — and the transport says what a
cancelled transfer leaves behind (hdmi-hal-async's `ScdcTransport`, "Cancellation";
plumbob-async's `exit_to_tmds` then returns a dropped training attempt to TMDS). What the
dropped call did is unknown; `Scdc<T>`'s documentation says, method by method, what to do
about it:

- whole-register writes (`Source_Version`, `TMDS_Config`, `Config_0`, `Config_1`) write
  the same contents when repeated, but a `Config_1` write is what starts training on the
  sink, so repeating it mid-training may restart it: to abandon an attempt, return to TMDS
  (`exit_to_tmds`) instead;
- `update_tmds_config` may have written nothing or the new byte; repeating it reads
  `TMDS_Config` again and writes the same two bits, so it is safe to repeat, and
  `read_tmds_config` tells which;
- `clear_update_flags` is write-1-to-clear: repeating it can clear a flag the sink set
  again meanwhile, harmless for `CED_Update` / `RSED_Update` (hints kept until cleared:
  any counts stay in the counters), not for `FLT_Update` or `FRL_Start`, so read `Update_0` again
  and clear only what is set;
- reads are repeated, except the CED and RS counters, which a sink may clear on read, so
  a dropped read of them can lose counts.

This is the async-only part of the documentation: a sync call cannot be dropped
mid-flight, so culvert has none of it.

**Code bounded by `SendScdcClient`.** plumbob-async's `SendScdcClient` is the client's
twin. `Scdc<T>` implements the plain `ScdcClient` for every transport and cannot also
implement `SendScdcClient` for `Send` ones: plumbob-async's blanket implementation would
give it `ScdcClient` twice (E0119). Code bounded by `C: SendScdcClient` (an integration
layer generic over the client, for example) therefore cannot take `Scdc<T>` directly. A
local wrapper that forwards each method can:

```rust
struct SendScdc<T>(Scdc<T>);

impl<T: SendScdcTransport> SendScdcClient for SendScdc<T> {
    type Error = ScdcError<T::Error>;

    async fn read_flt_ready(&mut self) -> Result<bool, Self::Error> {
        ScdcClient::read_flt_ready(&mut self.0).await
    }
    // … the other six methods alike
}
```

culvert-async does not ship that wrapper yet; it will when a consumer generic over
`SendScdcClient` needs it, or when return-type notation is decided against (see
`doc/roadmap.md`).

---

## Design Principles

The principles are culvert's:

- **One register map.** Addresses, bit positions and protocol checks are `culvert::codec`'s;
  culvert-async adds only the async I/O, so it cannot drift from culvert.
- **Type reuse over duplication.** All register types and error types live in `culvert`
  and are re-exported here.
- **Stateless client, stateful caller.** `Scdc<T>` holds no protocol state. The async
  nature of the transport does not change this.
- **Deterministic and testable.** The async `TestTransport` supports the same pre-loaded
  register array and `failing_after` pattern as culvert's sync version. No hardware required.
- **Interface owned by the consumer.** `plumbob_async::ScdcClient` is defined in
  `plumbob-async`; culvert-async implements it. The cargo feature gates the impl so
  culvert-async remains independently usable without the training layer as a dependency.
- **No unsafe code.** `#![forbid(unsafe_code)]`.
- **Parity with culvert.** When culvert adds a method or register group, culvert-async
  adds its async counterpart in its next release.
- **Attested releases.** From 0.2.0, every release is published through a GitHub Actions
  workflow, with crates.io trusted publishing, that signs the `.crate` package with
  [SLSA Build Level 2](https://slsa.dev) provenance. Verify with
  `gh attestation verify <file> --repo ashlar-display/culvert-async` (0.2.0, from before
  the move to the `ashlar-display` organization: see "Verifying releases" in the README).
  0.1.0 was uploaded by hand, without provenance.

[`culvert::codec`]: https://docs.rs/culvert/latest/culvert/codec/index.html
