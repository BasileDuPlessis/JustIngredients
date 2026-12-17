//! `Random`: bytes from the system's secure generator (PKCE verifier and `state`, in the core).

use app::RandomOperation;

/// More is never asked (the core asks 48); a bigger request is cut.
pub const MAX_BYTES: u32 = 1024;

/// The bytes asked, or none if the generator failed (the core then refuses to sign in).
#[must_use]
pub fn random(operation: RandomOperation) -> Vec<u8> {
    let Ok(len) = usize::try_from(operation.bytes.min(MAX_BYTES)) else {
        return Vec::new();
    };
    let mut bytes = vec![0; len];
    match getrandom::fill(&mut bytes) {
        Ok(()) => bytes,
        Err(error) => {
            tracing::error!(%error, "the system's generator failed");
            Vec::new()
        }
    }
}

/// A number in `[0, 1)`, for the waits between retries; 0.5 if the generator failed.
pub(crate) fn fraction() -> f64 {
    getrandom::u32().map_or(0.5, |n| f64::from(n) / (f64::from(u32::MAX) + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_bytes_asked_and_never_twice_the_same() {
        let a = random(RandomOperation { bytes: 48 });
        let b = random(RandomOperation { bytes: 48 });
        assert_eq!(a.len(), 48);
        assert_ne!(a, b);
    }

    #[test]
    fn a_huge_request_is_cut() {
        assert_eq!(random(RandomOperation { bytes: u32::MAX }).len(), 1024);
    }

    #[test]
    fn the_fraction_is_below_one() {
        for _ in 0..100 {
            let f = fraction();
            assert!((0.0..1.0).contains(&f));
        }
    }
}
