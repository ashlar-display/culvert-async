//! Async typed access to the HDMI 2.1 SCDC (Status and Control Data Channel) register map.
//!
//! `culvert-async` is the async companion to [`culvert`]: [`culvert::Scdc`]'s methods as
//! `async fn`s over an [`hdmi_hal_async::scdc::ScdcTransport`]. The register map is
//! culvert's [`culvert::codec`]; this crate only performs the reads and writes, so the sync
//! and async clients always agree.
//!
//! All register types and error types are re-exported from `culvert` so that callers do not
//! need to depend on both crates, and the transport trait and its `Send` twin from
//! `hdmi-hal-async`. culvert's I/O-free encoders and decoders, [`culvert::codec`], are not
//! re-exported: code that needs them depends on culvert.
//!
//! # Features
//!
//! - **`plumbob-async`** — implements `plumbob_async::ScdcClient` for [`Scdc<T>`], connecting
//!   culvert-async to the async FRL link training state machine, and
//!   `plumbob_async::SendScdcClient` for [`SendScdc<T>`], for code generic over the `Send`
//!   trait.

#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod client;
mod send;

pub use client::Scdc;
pub use culvert::{
    CedCount, CedCounters, CedReading, CedWarning, ClearableUpdateFlags, Config0, FfeLevels,
    FrlConfig, FrlRate, HdmiLanes, LtpReq, LtpRequests, ProtocolError, ReadModifyWriteError,
    RsCorrectionCount, ScdcError, ScramblerStatus, SourceTestConfig, StatusFlags, TmdsConfig,
    TmdsConfigReading, UpdateFlags,
};
/// The error classification every transport error carries, re-exported from
/// `hdmi-hal-async`: the bound on `ScdcTransport::Error`, which [`ScdcError`] implements
/// too.
pub use hdmi_hal_async::ddc::{DdcError, DdcErrorKind, NoAcknowledgeSource};
/// The async transport `Scdc<T>` is generic over, re-exported from `hdmi-hal-async`.
pub use hdmi_hal_async::scdc::ScdcTransport;
/// The transport's `Send` twin, re-exported from `hdmi-hal-async`: bound generic code by it
/// to spawn work through `Scdc<T>` on a multi-threaded executor.
pub use hdmi_hal_async::scdc::SendScdcTransport;
pub use send::SendScdc;

// Compiles and runs the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
