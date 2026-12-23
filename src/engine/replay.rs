//! Repetición instantánea: guarda en memoria los últimos segundos ya
//! codificados y los escribe en un MP4 cuando se piden.
//!
//! No codifica nada: comparte los paquetes del directo o de la grabación, así
//! que sólo cuesta la memoria que ocupan (30 s a 6 Mbps, unos 22 MB).

use super::flv::{MediaPacket, PacketKind, StreamInfo};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};

/// Tope de memoria: con mucho bitrate y muchos minutos se guarda menos tiempo.
pub const MAX_BYTES: usize = 768 * 1024 * 1024;

#[derive(Default)]
struct Queue {
    packets: VecDeque<MediaPacket>,
    bytes: usize,
}

pub struct ReplayBuffer {
    pub info: StreamInfo,
    span_ms: AtomicU32,
    max_bytes: usize,
    queue: Mutex<Queue>,
}

fn is_keyframe(pkt: &MediaPacket) -> bool {
    pkt.kind == PacketKind::Video && pkt.keyframe && !pkt.header
}

impl ReplayBuffer {
    pub fn new(info: StreamInfo, seconds: u32) -> Self {
        let span_ms = AtomicU32::new(seconds.saturating_mul(1000));
        Self { info, span_ms, max_bytes: MAX_BYTES, queue: Mutex::default() }
    }

    /// Cambia la duración sin perder lo guardado: lo que sobre se suelta en el
    /// siguiente keyframe.
    pub fn set_seconds(&self, seconds: u32) {
        self.span_ms.store(seconds.saturating_mul(1000), Ordering::Relaxed);
    }

    pub fn push(&self, pkt: &MediaPacket) {
        if pkt.track != 0 || pkt.kind == PacketKind::Script {
            return;
        }
        let mut queue = self.queue.lock();
        queue.bytes += pkt.data.len();
        queue.packets.push_back(pkt.clone());
        // Sólo se recorta por keyframes: lo guardado siempre se puede abrir.
        if is_keyframe(pkt) {
            queue.trim(pkt.ts_ms, self.span_ms.load(Ordering::Relaxed), self.max_bytes);
        }
    }

    /// Lo guardado ahora mismo (los paquetes se comparten, no se copian).
    pub fn snapshot(&self) -> Vec<MediaPacket> {
        self.queue.lock().packets.iter().cloned().collect()
    }

    /// Segundos guardados.
    pub fn seconds(&self) -> u32 {
        let queue = self.queue.lock();
        let first = queue.packets.iter().find(|p| is_keyframe(p)).map(|p| p.ts_ms);
        let last = queue.packets.iter().rev().find(|p| !p.header).map(|p| p.ts_ms);
        first.zip(last).map_or(0, |(first, last)| last.wrapping_sub(first) / 1000)
    }
}

impl Queue {
    fn trim(&mut self, now: u32, span_ms: u32, max_bytes: usize) {
        loop {
            // El segundo keyframe: hasta él se puede soltar si ya cubre lo pedido.
            let next = self.packets.iter().enumerate().skip(1).find(|(_, p)| is_keyframe(p)).map(|(ix, p)| (ix, p.ts_ms));
            let Some((ix, ts)) = next else { return };
            let last = ix + 1 >= self.packets.len();
            if last || (now.wrapping_sub(ts) < span_ms && self.bytes <= max_bytes) {
                return;
            }
            for old in self.packets.drain(..ix) {
                self.bytes -= old.data.len();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> StreamInfo {
        StreamInfo { width: 320, height: 180, fps: 30, video_kbps: 1000, audio_kbps: 160, hevc: false }
    }

    fn video(ts_ms: u32, keyframe: bool) -> MediaPacket {
        MediaPacket { kind: PacketKind::Video, ts_ms, data: vec![0u8; 100].into(), keyframe, header: false, track: 0 }
    }

    /// 60 s a 30 fps con un keyframe cada 2 s.
    fn filled(buffer: &ReplayBuffer) {
        for i in 0..1_800u32 {
            buffer.push(&video(i * 100 / 3, i.is_multiple_of(60)));
        }
    }

    #[test]
    fn keeps_at_least_what_was_asked_and_starts_with_a_keyframe() {
        let buffer = ReplayBuffer::new(info(), 15);
        filled(&buffer);
        let packets = buffer.snapshot();
        assert!(is_keyframe(&packets[0]));
        assert!((15..=18).contains(&buffer.seconds()), "{} s", buffer.seconds());
        assert_eq!(buffer.queue.lock().bytes, packets.len() * 100, "la cuenta de memoria cuadra");
    }

    #[test]
    fn changing_the_length_keeps_what_was_stored() {
        let buffer = ReplayBuffer::new(info(), 30);
        filled(&buffer);
        let before = buffer.seconds();
        buffer.set_seconds(60);
        assert_eq!(buffer.seconds(), before);
        buffer.set_seconds(10);
        buffer.push(&video(60_000, true));
        assert!((10..=13).contains(&buffer.seconds()), "{} s", buffer.seconds());
    }

    #[test]
    fn memory_is_bounded() {
        let mut buffer = ReplayBuffer::new(info(), 600);
        buffer.max_bytes = 50_000;
        filled(&buffer);
        // Un grupo de imágenes de margen: se recorta al llegar cada keyframe.
        assert!(buffer.queue.lock().bytes <= 50_000 + 60 * 100);
        assert!(buffer.seconds() > 10);
    }
}
