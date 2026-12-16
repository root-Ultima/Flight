//! Windows process lifetime containment. This does not restrict file or network access.
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Child,
    ptr,
};
use windows_sys::Win32::System::JobObjects::*;

pub fn attach(child: &Child) -> io::Result<OwnedHandle> {
    // SAFETY: unnamed, non-inheritable job with default security attributes.
    let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateJobObjectW returned a unique handle. OwnedHandle closes it once.
    let job = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: both handles are live and limits is the requested Win32 structure.
    unsafe {
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            ptr::from_ref(&limits).cast(),
            size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(job)
}

#[cfg(test)]
mod tests {
    use std::{
        process::Command,
        thread,
        time::{Duration, Instant},
    };
    #[test]
    #[ignore = "only launched by the job lifetime test"]
    fn sleeper() {
        if std::env::var_os("FLIGHT_JOB_TEST").is_some() {
            thread::sleep(Duration::from_secs(15));
            std::process::exit(42);
        }
    }
    #[test]
    fn closing_job_reaps_owned_process() {
        use std::os::windows::process::CommandExt;
        let mut child = Command::new(std::env::current_exe().unwrap())
            .creation_flags(0x08000000)
            .args(["--ignored", "--exact", "job::tests::sleeper"])
            .env("FLIGHT_JOB_TEST", "1")
            .spawn()
            .unwrap();
        let job = super::attach(&child).expect("attach isolated test process");
        thread::sleep(Duration::from_millis(250));
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    status.code() != Some(42),
                    "sleeper exited normally before termination"
                );
                break;
            }
            if start.elapsed() > Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("closing the job left the process running")
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
