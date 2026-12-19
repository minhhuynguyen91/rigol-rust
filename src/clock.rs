#[cfg(windows)]
pub fn current_local_clock() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;

    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        let centis = st.wMilliseconds / 10;
        format!(
            "{:02}:{:02}:{:02}.{:02}",
            st.wHour, st.wMinute, st.wSecond, centis
        )
    }
}

#[cfg(not(windows))]
pub fn current_local_clock() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: isize,
        tm_zone: *const i8,
    }

    unsafe extern "C" {
        fn localtime_r(timep: *const isize, result: *mut Tm) -> *mut Tm;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as isize;
    let centis = now.subsec_millis() / 10;

    unsafe {
        let mut tm: Tm = std::mem::zeroed();
        localtime_r(&secs, &mut tm);
        format!(
            "{:02}:{:02}:{:02}.{:02}",
            tm.tm_hour, tm.tm_min, tm.tm_sec, centis
        )
    }
}
