//! Cliente WebSocket mínimo (RFC 6455) sobre el TLS de la app: texto, ping y
//! cierre, que es lo que usa el chat de Kick.

use crate::i18n::tr;
use crate::twitch::http::tls_connect;
use crate::youtube::pkce::{base64url, random_bytes};
use anyhow::{Result, anyhow, bail};
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Un mensaje del chat ocupa unos pocos KB.
const MAX_MESSAGE: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

const TEXT: u8 = 1;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

type Stream = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

pub struct WebSocket {
    stream: Stream,
    /// Bytes recibidos sin procesar.
    pending: Vec<u8>,
    /// Trozos de un mensaje partido.
    partial: Vec<u8>,
    pub last_data: Instant,
}

/// Una trama completa: (final, tipo, contenido, bytes que ocupa).
fn parse_frame(data: &[u8]) -> Result<Option<(bool, u8, &[u8], usize)>> {
    let [first, second, rest @ ..] = data else { return Ok(None) };
    if second & 0x80 != 0 {
        bail!("trama de servidor con máscara");
    }
    let (len, header) = match second & 0x7F {
        126 => match rest {
            [a, b, ..] => (usize::from(u16::from_be_bytes([*a, *b])), 4),
            _ => return Ok(None),
        },
        127 => match rest.first_chunk::<8>() {
            Some(bytes) => (usize::try_from(u64::from_be_bytes(*bytes)).unwrap_or(usize::MAX), 10),
            None => return Ok(None),
        },
        n => (usize::from(n), 2),
    };
    if len > MAX_MESSAGE {
        bail!("{}", tr("Mensaje demasiado grande", "Message too large"));
    }
    let Some(payload) = data.get(header..header + len) else { return Ok(None) };
    Ok(Some((first & 0x80 != 0, first & 0x0F, payload, header + len)))
}

/// Trama de cliente: siempre completa y con máscara.
fn frame(kind: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0x80 | kind];
    match payload.len() {
        n @ 0..=125 => out.push(0x80 | n as u8),
        n @ 126..=0xFFFF => {
            out.push(0x80 | 126);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(0x80 | 127);
            out.extend((n as u64).to_be_bytes());
        }
    }
    out.extend(mask);
    out.extend(payload.iter().zip(mask.iter().cycle()).map(|(b, m)| b ^ m));
    out
}

impl WebSocket {
    /// `poll`: lo que espera como mucho cada lectura.
    pub fn connect(host: &str, path: &str, poll: Duration) -> Result<Self> {
        let mut stream = tls_connect(host, 443, TIMEOUT)?;
        // La clave es base64 normal; 16 bytes siempre acaban en «==».
        let key = base64url(&random_bytes::<16>()).replace('-', "+").replace('_', "/");
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: SignalFrame/{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}==\r\nSec-WebSocket-Version: 13\r\n\r\n",
            env!("CARGO_PKG_VERSION")
        )?;
        stream.flush()?;
        let mut pending = Vec::new();
        let mut chunk = [0u8; 4096];
        let body = loop {
            if let Some(end) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
                break end + 4;
            }
            if pending.len() > 32 * 1024 {
                bail!("{}", tr("Cabeceras HTTP demasiado grandes", "HTTP headers too large"));
            }
            match stream.read(&mut chunk)? {
                0 => bail!("{}", tr("El servidor de chat cerró la conexión", "The chat server closed the connection")),
                n => pending.extend_from_slice(&chunk[..n]),
            }
        };
        let status = String::from_utf8_lossy(&pending[..body]).lines().next().unwrap_or_default().to_owned();
        if status.split_whitespace().nth(1) != Some("101") {
            bail!("{}", trf!("El servidor de chat no aceptó la conexión: {status}", "The chat server refused the connection: {status}"));
        }
        pending.drain(..body);
        stream.sock.set_read_timeout(Some(poll))?;
        Ok(Self { stream, pending, partial: Vec::new(), last_data: Instant::now() })
    }

    pub fn send(&mut self, text: &str) -> Result<()> {
        self.write(TEXT, text.as_bytes())
    }

    fn write(&mut self, kind: u8, payload: &[u8]) -> Result<()> {
        self.stream.write_all(&frame(kind, payload, random_bytes()))?;
        self.stream.flush()?;
        Ok(())
    }

    /// Siguiente mensaje de texto, o `None` si no llega nada en `poll`.
    pub fn read(&mut self) -> Result<Option<String>> {
        loop {
            while let Some((last, kind, payload, used)) = parse_frame(&self.pending)? {
                let payload = payload.to_vec();
                self.pending.drain(..used);
                match kind {
                    CLOSE => bail!("{}", tr("El servidor de chat cerró la conexión", "The chat server closed the connection")),
                    PING => self.write(PONG, &payload)?,
                    PONG => {}
                    _ => {
                        if self.partial.len() + payload.len() > MAX_MESSAGE {
                            bail!("{}", tr("Mensaje demasiado grande", "Message too large"));
                        }
                        self.partial.extend(payload);
                        if last {
                            return Ok(Some(String::from_utf8_lossy(&std::mem::take(&mut self.partial)).into_owned()));
                        }
                    }
                }
            }
            let mut chunk = [0u8; 16 * 1024];
            match self.stream.read(&mut chunk) {
                Ok(0) => bail!("{}", tr("El servidor de chat cerró la conexión", "The chat server closed the connection")),
                Ok(n) => {
                    self.last_data = Instant::now();
                    self.pending.extend_from_slice(&chunk[..n]);
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => return Ok(None),
                Err(e) => return Err(anyhow!(e).context(tr("Conexión del chat perdida", "Chat connection lost"))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_read_whole_whatever_their_size() {
        for len in [0usize, 5, 125, 126, 70_000] {
            let payload = vec![7u8; len];
            // Como la del servidor: sin máscara.
            let mut sent = frame(TEXT, &payload, [0; 4]);
            let mask_at = sent.len() - len - 4;
            sent.drain(mask_at..mask_at + 4);
            sent[1] &= 0x7F;
            for cut in [1, sent.len() / 2, sent.len() - 1] {
                if cut < sent.len() {
                    assert!(parse_frame(&sent[..cut]).unwrap().is_none(), "{len} a medias");
                }
            }
            sent.push(0xAA);
            let (last, kind, read, used) = parse_frame(&sent).unwrap().unwrap();
            assert_eq!((last, kind, read.len(), used), (true, TEXT, len, sent.len() - 1));
        }
    }

    #[test]
    fn client_frames_are_masked_and_huge_ones_rejected() {
        assert_eq!(frame(TEXT, b"ab", [1, 2, 3, 4]), [0x81, 0x82, 1, 2, 3, 4, b'a' ^ 1, b'b' ^ 2]);
        let mut huge = vec![0x81, 127];
        huge.extend(u64::MAX.to_be_bytes());
        assert!(parse_frame(&huge).is_err());
        assert!(parse_frame(&[0x81, 0x85, 0, 0, 0, 0]).is_err(), "un servidor nunca enmascara");
    }
}
