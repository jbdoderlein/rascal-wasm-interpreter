//! Pinned source shipped with the runtime. Source availability does not establish execution support.
include!(concat!(env!("OUT_DIR"), "/standard_library.rs"));

// The functions that `RASCAL_LIBRARY` selects: `LINKED` and `contains`.
include!(concat!(env!("OUT_DIR"), "/linked.rs"));

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut i = 0;
    while i < a.len() && i < b.len() && a[i] == b[i] {
        i += 1;
    }
    i == a.len() && i == b.len()
}

/// The executable contains one of these functions of the module. An empty list means each
/// function. Use this in a `const` block: the Rust compiler then removes the other code.
pub(crate) const fn linked(module: &str, names: &[&str]) -> bool {
    let Some(functions) = LINKED else {
        return true;
    };
    let mut i = 0;
    while i < functions.len() {
        if same(functions[i].0, module) {
            let mut j = 0;
            while j < names.len() {
                if same(functions[i].1, names[j]) {
                    return true;
                }
                j += 1;
            }
            if names.is_empty() {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Return an error if the executable does not contain a library function. The code after this
/// macro is not in the executable if the module has no linked function. With a literal name or
/// a list of names, only these functions keep the code.
macro_rules! require {
    ($evaluator:expr, $module:literal, $name:literal, $span:expr) => {
        if const { !crate::standard_library::linked($module, &[$name]) } {
            return Err($evaluator.not_linked($module, $name, $span));
        }
    };
    ($evaluator:expr, $module:literal, $name:ident, $span:expr) => {
        require!($evaluator, $module, $name in &[], $span)
    };
    ($evaluator:expr, $module:literal, $name:ident in $names:expr, $span:expr) => {
        if const { !crate::standard_library::linked($module, $names) }
            || !crate::standard_library::contains($module, $name)
        {
            return Err($evaluator.not_linked($module, $name, $span));
        }
    };
}
pub(crate) use require;
