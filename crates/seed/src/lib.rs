//! Isolated native BIP39 generation. Never part of a watch-only application.
//! No persistence, import, key derivation, network, display or signing API.
#![no_std]
#[cfg(not(any(target_os = "linux", target_os = "android")))]
compile_error!("Seed generation is restricted to native Linux and Android targets");

use bip39::Mnemonic;
use zeroize::Zeroizing;

/// English BIP39. Other recovery formats require their own explicit policy.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Length {
    #[default]
    Words24,
    Words12,
}

impl Length {
    const fn bytes(self) -> usize {
        match self {
            Self::Words24 => 32,
            Self::Words12 => 16,
        }
    }
}

/// Deliberately opaque. Errors never include entropy or a partial mnemonic.
#[derive(Debug, PartialEq, Eq)]
pub struct Unavailable;

/// No Debug, Display, Clone, serde or raw-byte accessor. The wrapped mnemonic
/// zeroizes its stored word indices on drop. Keep any future display offline.
#[must_use]
pub struct Backup(Mnemonic);

impl Backup {
    pub fn generate(length: Length) -> Result<Self, Unavailable> {
        generate_with(length, getrandom::fill)
    }

    pub fn word_count(&self) -> usize {
        self.0.word_count()
    }

    /// Read a single word for a future trusted display. No joined phrase buffer.
    pub fn word(&self, index: usize) -> Option<&'static str> {
        if index >= self.word_count() {
            return None;
        }
        self.0.words().nth(index)
    }
}

// Private so no caller can substitute a deterministic generator.
fn generate_with<E>(
    length: Length,
    fill: impl FnOnce(&mut [u8]) -> Result<(), E>,
) -> Result<Backup, Unavailable> {
    let mut scratch = Zeroizing::new([0u8; 32]);
    let entropy = &mut scratch[..length.bytes()];
    fill(entropy).map_err(|_| Unavailable)?;
    // Reject a stuck source. This is not a statistical test or an entropy estimate.
    if entropy.iter().all(|byte| *byte == entropy[0]) {
        return Err(Unavailable);
    }
    encode(entropy)
}

fn encode(entropy: &[u8]) -> Result<Backup, Unavailable> {
    Mnemonic::from_entropy(entropy)
        .map(Backup)
        .map_err(|_| Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_bip39_vectors_only() {
        // Published Trezor English all-zero test vectors. Never used for generation.
        for (bytes, count, last) in [(16, 12, "about"), (32, 24, "art")] {
            let result = encode(&[0; 32][..bytes]).unwrap();
            assert_eq!(result.word_count(), count);
            for i in 0..count - 1 {
                assert_eq!(result.word(i), Some("abandon"));
            }
            assert_eq!(result.word(count - 1), Some(last));
            assert_eq!(result.word(count), None);
            assert_eq!(result.word(usize::MAX), None);
        }
    }

    #[test]
    fn nonuniform_public_vectors_preserve_byte_and_word_order() {
        fn check(length: Length, input: &[u8], expected: &str) {
            let backup = generate_with(length, |out| {
                out.copy_from_slice(input);
                Ok::<_, ()>(())
            })
            .unwrap();
            assert_eq!(
                backup.word_count(),
                expected.split_ascii_whitespace().count()
            );
            for (i, word) in expected.split_ascii_whitespace().enumerate() {
                assert!(backup.word(i) == Some(word));
            }
        }
        check(
            Length::Words12,
            &[
                0x9e, 0x88, 0x5d, 0x95, 0x2a, 0xd3, 0x62, 0xca, 0xeb, 0x4e, 0xfe, 0x34, 0xa8, 0xe9,
                0x1b, 0xd2,
            ],
            "ozone drill grab fiber curtain grace pudding thank cruise elder eight picnic",
        );
        check(
            Length::Words24,
            &[
                0x68, 0xa7, 0x9e, 0xac, 0xa2, 0x32, 0x48, 0x73, 0xea, 0xcc, 0x50, 0xcb, 0x9c, 0x6e,
                0xca, 0x8c, 0xc6, 0x8e, 0xa5, 0xd9, 0x36, 0xf9, 0x87, 0x87, 0xc6, 0x0c, 0x7e, 0xbc,
                0x74, 0xe6, 0xce, 0x7c,
            ],
            "hamster diagram private dutch cause delay private meat slide toddler razor book happy fancy gospel tennis maple dilemma loan word shrug inflict delay length",
        );
    }

    #[test]
    fn requested_length_and_failure_are_binding() {
        assert!(Length::default() == Length::Words24);
        for (length, bytes) in [(Length::Words12, 16), (Length::Words24, 32)] {
            let result = generate_with(length, |out| {
                assert_eq!(out.len(), bytes);
                out[0] = 42;
                Err(())
            });
            assert!(result.is_err());
            for value in [0, 255, 42] {
                assert!(
                    generate_with(length, |out| {
                        out.fill(value);
                        Ok::<_, ()>(())
                    })
                    .is_err()
                );
            }
        }
    }

    #[test]
    fn native_source_smoke_never_exports_words() {
        for (length, count) in [(Length::Words12, 12), (Length::Words24, 24)] {
            let backup = Backup::generate(length).unwrap();
            assert_eq!(backup.word_count(), count);
        }
    }
}
