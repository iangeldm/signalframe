//! Esperar a varios sockets a la vez (el `poll` de la versión de macOS).

use std::os::windows::io::RawSocket;
use std::time::Duration;
use windows::Win32::Networking::WinSock::{POLLRDNORM, SOCKET, WSAPOLLFD, WSAPoll};

/// Espera hasta `timeout` a que alguno de `sockets` tenga datos (o se cierre).
/// Devuelve, para cada uno, si se puede leer.
pub fn poll_readable(sockets: &[RawSocket], timeout: Duration) -> Vec<bool> {
    let mut fds: Vec<WSAPOLLFD> =
        sockets.iter().map(|&s| WSAPOLLFD { fd: SOCKET(s as usize), events: POLLRDNORM, revents: Default::default() }).collect();
    let millis = timeout.as_millis().min(i32::MAX as u128) as i32;
    // SAFETY: `fds` es un array local de estructuras válidas con su longitud.
    let ready = unsafe { WSAPoll(fds.as_mut_ptr(), fds.len() as u32, millis) };
    if ready <= 0 {
        return vec![false; sockets.len()];
    }
    fds.iter().map(|f| f.revents.0 != 0).collect()
}
