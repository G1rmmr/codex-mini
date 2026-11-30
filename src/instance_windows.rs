use super::{Activation, Launch, Wake};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
};

pub struct Guard {
    event: Arc<OwnedHandle>,
    stopping: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

pub fn acquire(activation: Activation, wake: Wake) -> Result<Launch, String> {
    acquire_named(
        windows_sys::core::w!("Local\\CodexMini.Activate.1"),
        activation,
        wake,
    )
}

fn acquire_named(name: *const u16, activation: Activation, wake: Wake) -> Result<Launch, String> {
    let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name) };
    let status = unsafe { GetLastError() };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(status as i32).to_string());
    }
    let event = Arc::new(unsafe { OwnedHandle::from_raw_handle(handle) });
    if status == ERROR_ALREADY_EXISTS {
        if unsafe { SetEvent(handle) } == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        return Ok(Launch::Activated);
    }
    let stopping = Arc::new(AtomicBool::new(false));
    let signal = event.clone();
    let stop = stopping.clone();
    let worker = thread::Builder::new()
        .name("window-activation".into())
        .spawn(move || {
            while unsafe { WaitForSingleObject(signal.as_raw_handle(), INFINITE) } == WAIT_OBJECT_0
            {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                activation.show(&wake);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Launch::Primary(Guard {
        event,
        stopping,
        worker: Some(worker),
    }))
}
impl Drop for Guard {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        unsafe {
            SetEvent(self.event.as_raw_handle());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relaunch_signals_owner_and_exit_releases_name() {
        let name: Vec<_> = format!("Local\\CodexMini.Test.{}\0", std::process::id())
            .encode_utf16()
            .collect();
        let activation = Activation::default();
        let acquire = || acquire_named(name.as_ptr(), activation.clone(), Wake::default()).unwrap();
        let Launch::Primary(guard) = acquire() else {
            panic!("expected owner")
        };
        assert!(matches!(acquire(), Launch::Activated));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !activation.take() {
            assert!(std::time::Instant::now() < deadline);
            thread::yield_now();
        }
        drop(guard);
        assert!(matches!(acquire(), Launch::Primary(_)));
    }
}
