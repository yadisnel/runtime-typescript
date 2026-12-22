//! New RSA keys.

use rt_crypto::rsa::{GenerateError, KeySize, generate};

use super::PrivateKey;
use crate::der;

impl PrivateKey {
    /// Generates an RSA key with the bytes that `random` writes in its argument, and the public exponent 65537.
    ///
    /// # Errors
    ///
    /// The error of `random`, or [`GenerateError::NoPrime`] when its bytes are not random.
    pub fn generate_rsa<E>(
        size: KeySize,
        random: impl FnMut(&mut [u8]) -> Result<(), E>,
    ) -> Result<PrivateKey, GenerateError<E>> {
        let parts = generate(size, random)?;
        let values =
            [&parts.n, &parts.e, &parts.d, &parts.p, &parts.q, &parts.dp, &parts.dq, &parts.qinv];
        let fields: Vec<super::Secret> =
            values.iter().map(|value| super::Secret(der::unsigned_integer(value))).collect();
        let version = der::small_integer(0);
        let fields: Vec<&[u8]> = std::iter::once(&version)
            .chain(fields.iter().map(|field| &field.0))
            .map(Vec::as_slice)
            .collect();
        let key = super::Secret(der::sequence(&fields));
        PrivateKey::from_pkcs1(&key.0).map_err(|_| GenerateError::NoPrime)
    }
}
