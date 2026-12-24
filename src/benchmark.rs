//! Benchmark clocks follow util/Benchmark.rsc and the pinned JVM Timing class.
use crate::command::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Benchmark {
    RealTime,
    NanoTime,
    CpuTime,
    UserTime,
    SystemTime,
    FreeMemory,
    TotalMemory,
    MaxMemory,
    HeapDump,
    Gc,
}

type ClockResult = Result<i128, (&'static str, String)>;

impl Benchmark {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "realTime" | "getMilliTime" => Self::RealTime,
            "getNanoTime" => Self::NanoTime,
            "cpuTime" => Self::CpuTime,
            "userTime" => Self::UserTime,
            "systemTime" => Self::SystemTime,
            "getFreeMemory" => Self::FreeMemory,
            "getTotalMemory" => Self::TotalMemory,
            "getMaxMemory" => Self::MaxMemory,
            "heapDump" => Self::HeapDump,
            "gc" => Self::Gc,
            _ => return None,
        })
    }

    pub(crate) fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        match self {
            Self::HeapDump => result.unlabel() == &Type::Void && parameters == [Type::Loc],
            Self::Gc => result.unlabel() == &Type::Void && parameters.is_empty(),
            _ => result.unlabel() == &Type::Int && parameters.is_empty(),
        }
    }

    pub(crate) fn execute(self) -> ClockResult {
        match self {
            Self::HeapDump => unsupported("JVM heap dumps are not available in this runtime."),
            Self::FreeMemory | Self::TotalMemory | Self::MaxMemory => {
                unsupported("JVM heap statistics are not available in this runtime.")
            }
            Self::Gc => {
                unsupported("Forced garbage collection is not available through Benchmark.")
            }
            Self::RealTime => real_time(),
            Self::NanoTime => nano_time(),
            Self::CpuTime | Self::UserTime | Self::SystemTime => thread_time(self),
        }
    }
}

fn unsupported(message: &str) -> ClockResult {
    Err(("UnsupportedOperation", message.into()))
}

#[cfg(not(target_arch = "wasm32"))]
fn real_time() -> ClockResult {
    use std::time::{SystemTime, UNIX_EPOCH};
    Ok(match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as i128,
        Err(error) => -(error.duration().as_millis() as i128),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn nano_time() -> ClockResult {
    use std::sync::OnceLock;
    use std::time::Instant;
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    Ok(ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as i128)
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "host")]
extern "C" {
    fn wall_time_ms() -> f64;
    fn monotonic_time_ms() -> f64;
}

#[cfg(target_arch = "wasm32")]
fn clock_integer(value: f64) -> ClockResult {
    if !value.is_finite() || value < i128::MIN as f64 || value >= i128::MAX as f64 {
        return Err((
            "ClockError",
            "The host clock returned an invalid value.".into(),
        ));
    }
    Ok(value as i128)
}

#[cfg(target_arch = "wasm32")]
fn real_time() -> ClockResult {
    clock_integer(unsafe { wall_time_ms() })
}

#[cfg(target_arch = "wasm32")]
fn nano_time() -> ClockResult {
    clock_integer(unsafe { monotonic_time_ms() } * 1_000_000.0)
}

#[cfg(target_os = "linux")]
fn thread_time(clock: Benchmark) -> ClockResult {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // getrusage initializes the result on success. RUSAGE_THREAD excludes other threads.
    if unsafe { libc::getrusage(libc::RUSAGE_THREAD, usage.as_mut_ptr()) } != 0 {
        return Err(("ClockError", std::io::Error::last_os_error().to_string()));
    }
    let usage = unsafe { usage.assume_init() };
    let nanos = |time: libc::timeval| {
        i128::from(time.tv_sec) * 1_000_000_000 + i128::from(time.tv_usec) * 1_000
    };
    let user = nanos(usage.ru_utime);
    let system = nanos(usage.ru_stime);
    Ok(match clock {
        Benchmark::UserTime => user,
        Benchmark::SystemTime => system,
        Benchmark::CpuTime => user + system,
        _ => unreachable!(),
    })
}

#[cfg(not(target_os = "linux"))]
fn thread_time(_: Benchmark) -> ClockResult {
    unsupported("Per-thread CPU clocks are not available on this target.")
}
