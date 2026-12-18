pub mod cpu_temp;
pub mod elevation;
pub mod isa_mutex;
pub mod nct6798;
pub mod pawnio;
pub mod superio;

/// UTF-16, NUL-terminated.
pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
