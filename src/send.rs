//! The [`SendScdc`] client, for code bounded by a `Send` twin of a client trait.

use crate::Scdc;

/// [`Scdc<T>`] as a client for code bounded by a `Send` trait, such as plumbob-async's
/// `SendScdcClient`.
///
/// Code generic over `C: SendScdcClient` takes no `Scdc<T>`: every `SendScdcClient` is an
/// `ScdcClient` through a blanket implementation, and `Scdc<T>` implements `ScdcClient`
/// itself, so it cannot implement both. `SendScdc<T>` implements the `Send` trait instead,
/// over a `SendScdcTransport`, as does `&mut SendScdc<T>`, so one client can be lent to
/// each procedure in turn.
///
/// Code that names `Scdc<T>`, not a generic client, does not need this type: `Scdc<T>`'s
/// futures are already `Send` over a `SendScdcTransport`.
///
/// The register methods are [`Scdc`]'s, reached through [`scdc_mut`](Self::scdc_mut).
pub struct SendScdc<T> {
    scdc: Scdc<T>,
}

impl<T> SendScdc<T> {
    /// Wraps `scdc`.
    pub fn new(scdc: Scdc<T>) -> Self {
        Self { scdc }
    }

    /// The wrapped client.
    pub fn scdc(&self) -> &Scdc<T> {
        &self.scdc
    }

    /// The wrapped client, mutably: for its register methods.
    pub fn scdc_mut(&mut self) -> &mut Scdc<T> {
        &mut self.scdc
    }

    /// Consumes the wrapper and returns the client.
    pub fn into_scdc(self) -> Scdc<T> {
        self.scdc
    }
}

/// `SendScdcClient` for [`SendScdc`] and for a borrow of it. Each method is `Scdc<T>`'s
/// `ScdcClient` one, so the two cannot differ.
#[cfg(feature = "plumbob-async")]
mod plumbob_client {
    use hdmi_hal_async::scdc::SendScdcTransport;
    use plumbob_async::{
        ClearableUpdateFlags, FrlConfig, LtpRequests, ScdcClient, SendScdcClient, SourceTestConfig,
        UpdateFlags,
    };

    use super::SendScdc;
    use crate::ScdcError;

    #[cfg_attr(docsrs, doc(cfg(feature = "plumbob-async")))]
    impl<T: SendScdcTransport> SendScdcClient for SendScdc<T> {
        type Error = ScdcError<T::Error>;

        async fn read_flt_ready(&mut self) -> Result<bool, Self::Error> {
            ScdcClient::read_flt_ready(&mut self.scdc).await
        }

        async fn read_update_flags(&mut self) -> Result<UpdateFlags, Self::Error> {
            ScdcClient::read_update_flags(&mut self.scdc).await
        }

        async fn clear_update_flags(
            &mut self,
            flags: ClearableUpdateFlags,
        ) -> Result<(), Self::Error> {
            ScdcClient::clear_update_flags(&mut self.scdc, flags).await
        }

        async fn read_ltp_requests(&mut self) -> Result<LtpRequests, Self::Error> {
            ScdcClient::read_ltp_requests(&mut self.scdc).await
        }

        async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, Self::Error> {
            ScdcClient::read_source_test_config(&mut self.scdc).await
        }

        async fn write_config_0_defaults(&mut self) -> Result<(), Self::Error> {
            ScdcClient::write_config_0_defaults(&mut self.scdc).await
        }

        async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), Self::Error> {
            ScdcClient::write_frl_config(&mut self.scdc, config).await
        }
    }

    #[cfg_attr(docsrs, doc(cfg(feature = "plumbob-async")))]
    impl<T: SendScdcTransport> SendScdcClient for &mut SendScdc<T> {
        type Error = ScdcError<T::Error>;

        async fn read_flt_ready(&mut self) -> Result<bool, Self::Error> {
            SendScdcClient::read_flt_ready(&mut **self).await
        }

        async fn read_update_flags(&mut self) -> Result<UpdateFlags, Self::Error> {
            SendScdcClient::read_update_flags(&mut **self).await
        }

        async fn clear_update_flags(
            &mut self,
            flags: ClearableUpdateFlags,
        ) -> Result<(), Self::Error> {
            SendScdcClient::clear_update_flags(&mut **self, flags).await
        }

        async fn read_ltp_requests(&mut self) -> Result<LtpRequests, Self::Error> {
            SendScdcClient::read_ltp_requests(&mut **self).await
        }

        async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, Self::Error> {
            SendScdcClient::read_source_test_config(&mut **self).await
        }

        async fn write_config_0_defaults(&mut self) -> Result<(), Self::Error> {
            SendScdcClient::write_config_0_defaults(&mut **self).await
        }

        async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), Self::Error> {
            SendScdcClient::write_frl_config(&mut **self, config).await
        }
    }
}
