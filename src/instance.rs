//! A second Linux launch activates the primary window through the session bus.
use crate::runtime::Wake;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct Activation(Arc<AtomicBool>);
impl Activation {
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
    fn show(&self, wake: &Wake) {
        self.0.store(true, Ordering::Release);
        wake.request_repaint();
    }
}

pub enum Launch {
    Primary(Guard),
    Activated,
}

pub struct Guard {
    #[cfg(target_os = "linux")]
    _connection: zbus::blocking::Connection,
}

#[cfg(target_os = "linux")]
const NAME: &str = "io.github.moru.Application";
#[cfg(target_os = "linux")]
const PATH: &str = "/io/github/moru/Application";

#[cfg(target_os = "linux")]
struct Service {
    activation: Activation,
    wake: Wake,
}
#[cfg(target_os = "linux")]
#[zbus::interface(name = "io.github.moru.Application")]
impl Service {
    fn activate(&self) {
        self.activation.show(&self.wake);
    }
}

#[cfg(target_os = "linux")]
pub fn acquire(activation: Activation, wake: Wake) -> Result<Launch, String> {
    use std::time::Duration;
    use zbus::{
        blocking::{Proxy, connection::Builder},
        fdo::{RequestNameFlags, RequestNameReply},
    };
    let connection = Builder::session()
        .map_err(|e| e.to_string())?
        .method_timeout(Duration::from_secs(3))
        .serve_at(PATH, Service { activation, wake })
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    match connection.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => {
            Ok(Launch::Primary(Guard {
                _connection: connection,
            }))
        }
        Ok(RequestNameReply::Exists) | Err(zbus::Error::NameTaken) => {
            let proxy = Proxy::new(&connection, NAME, PATH, NAME).map_err(|e| e.to_string())?;
            proxy
                .call::<_, _, ()>("Activate", &())
                .map_err(|e| format!("기존 Moru 창을 열지 못했습니다: {e}"))?;
            Ok(Launch::Activated)
        }
        Ok(RequestNameReply::InQueue) => Err("Moru 실행 상태를 확인하지 못했습니다.".into()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(target_os = "linux")]
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self._connection.release_name(NAME);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn acquire(_: Activation, _: Wake) -> Result<Launch, String> {
    Ok(Launch::Primary(Guard {}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activations_coalesce_without_polling() {
        let activation = Activation::default();
        let wake = Wake::default();
        assert!(!activation.take());
        for _ in 0..100 {
            activation.show(&wake);
        }
        assert!(activation.take());
        assert!(!activation.take());
    }
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "run inside dbus-run-session to avoid the user's desktop bus"]
    fn second_launch_activates_the_primary_and_exit_releases_ownership() {
        let activation = Activation::default();
        let Launch::Primary(guard) = acquire(activation.clone(), Wake::default()).unwrap() else {
            panic!("isolated session required");
        };
        assert!(matches!(
            acquire(Activation::default(), Wake::default()).unwrap(),
            Launch::Activated
        ));
        assert!(activation.take());
        drop(guard);
        assert!(matches!(
            acquire(Activation::default(), Wake::default()).unwrap(),
            Launch::Primary(_)
        ));
    }
}
