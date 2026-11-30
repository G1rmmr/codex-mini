use super::{Activation, Launch, Wake};
use std::{
    fs, io,
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        net::UnixDatagram,
    },
    path::PathBuf,
    thread,
    time::Duration,
};

pub struct Guard {
    _lock: fs::File,
    socket: PathBuf,
    worker: Option<thread::JoinHandle<()>>,
    sender: UnixDatagram,
}

pub fn acquire(activation: Activation, wake: Wake) -> Result<Launch, String> {
    start(activation, wake).map_err(|e| e.to_string())
}

fn start(activation: Activation, wake: Wake) -> io::Result<Launch> {
    let uid = unsafe { libc::geteuid() };
    let dir = PathBuf::from(format!("/tmp/io.github.codexmini.{uid}"));
    match fs::DirBuilder::new().mode(0o700).create(&dir) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        result => result?,
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("Invalid activation directory permissions"));
    }
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("lock"))?;
    let socket = dir.join("activate");
    let sender = UnixDatagram::unbound()?;
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(fs::TryLockError::WouldBlock) => {
                if sender.send_to(b"show", &socket).is_ok() {
                    return Ok(Launch::Activated);
                }
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::other("Window activation timed out"));
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    match fs::remove_file(&socket) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        result => result?,
    }
    let receiver = UnixDatagram::bind(&socket)?;
    sender.connect(&socket)?;
    let worker = thread::Builder::new()
        .name("window-activation".into())
        .spawn(move || {
            let mut msg = [0; 8];
            while let Ok(len) = receiver.recv(&mut msg) {
                match &msg[..len] {
                    b"show" => activation.show(&wake),
                    b"quit" => break,
                    _ => (),
                }
            }
        })?;
    Ok(Launch::Primary(Guard {
        _lock: lock,
        socket,
        worker: Some(worker),
        sender,
    }))
}
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.sender.send(b"quit");
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.socket);
    }
}
