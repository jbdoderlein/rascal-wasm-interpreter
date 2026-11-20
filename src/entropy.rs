//! UUID entropy comes from the operating system or the browser worker.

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
