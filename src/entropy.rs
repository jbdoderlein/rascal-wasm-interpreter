//! Random entropy comes from the operating system or the browser worker.

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "host")]
extern "C" {
    fn random_bytes() -> u64;
}

pub(crate) fn uuid_bytes() -> Result<[u8; 16], String> {
    let mut bytes = [0; 16];
    #[cfg(target_arch = "wasm32")]
    for chunk in bytes.chunks_exact_mut(8) {
        chunk.copy_from_slice(&unsafe { random_bytes() }.to_le_bytes());
    }
    #[cfg(not(target_arch = "wasm32"))]
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(bytes)
}

/// Return 64 uniform random bits.
pub(crate) fn random_u64() -> Result<u64, String> {
    #[cfg(target_arch = "wasm32")]
    return Ok(unsafe { random_bytes() });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
        Ok(u64::from_le_bytes(bytes))
    }
}

/// Select a uniform index without modulo bias. The collection must be nonempty.
pub(crate) fn random_index(length: usize) -> Result<usize, String> {
    random_below(length as u64).map(|value| value as usize)
}

/// Select uniformly below a positive bound, including on Wasm targets.
pub(crate) fn random_below(bound: u64) -> Result<u64, String> {
    let threshold = bound.wrapping_neg() % bound;
    loop {
        let sample = random_u64()?;
        if sample >= threshold {
            return Ok(sample % bound);
        }
    }
}
