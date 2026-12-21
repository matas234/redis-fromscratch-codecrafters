use std::time::{Duration, Instant, SystemTime};

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("System clock is before 1970")
        .as_millis() as u64
}

pub fn instant_from_unix_ms(unix_ms: u64) -> Instant {
    let remaining_time = unix_ms.saturating_sub(now_unix_ms());
    Instant::now() + Duration::from_millis(remaining_time)
}

pub fn now_unix_sec() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("System clock is before 1970")
        .as_millis() as u64
}

pub fn instant_from_unix_sec(unix_sec: u64) -> Instant {
    let remaining_time = unix_sec.saturating_sub(now_unix_sec());
    Instant::now() + Duration::from_secs(remaining_time)
}
