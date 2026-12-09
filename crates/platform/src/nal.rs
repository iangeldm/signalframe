//! Unidades NAL de H.264/HEVC: de Annex B (lo que entrega Media Foundation) a
//! AVCC con longitudes de 4 bytes (lo que entregaba VideoToolbox) y los átomos
//! de configuración `avcC`/`hvcC`. Rust puro.

/// Las NAL de `data` (Annex B, con códigos de inicio de 3 o 4 bytes).
pub fn split_annexb(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            starts.push((i, i + 3));
            i += 3;
        } else {
            i += 1;
        }
    }
    if starts.is_empty() {
        return if data.is_empty() { Vec::new() } else { vec![data] };
    }
    let mut out = Vec::with_capacity(starts.len());
    for (n, &(_, begin)) in starts.iter().enumerate() {
        let mut end = starts.get(n + 1).map_or(data.len(), |&(code, _)| code);
        // Un código de 4 bytes deja un cero de más al final de la NAL anterior.
        while end > begin && data[end - 1] == 0 && starts.get(n + 1).is_some() {
            end -= 1;
        }
        if end > begin {
            out.push(&data[begin..end]);
        }
    }
    out
}

fn nal_type(nal: &[u8], hevc: bool) -> u8 {
    match nal.first() {
        Some(&b) if hevc => (b >> 1) & 0x3f,
        Some(&b) => b & 0x1f,
        None => 0,
    }
}

/// Convierte a AVCC. Devuelve los datos, los conjuntos de parámetros que
/// traía (SPS/PPS, y VPS en HEVC, que se quitan del flujo) y si hay un IDR.
pub fn annexb_to_avcc(data: &[u8], hevc: bool) -> (Vec<u8>, Vec<Vec<u8>>, bool) {
    let mut out = Vec::with_capacity(data.len() + 16);
    let mut sets = Vec::new();
    let mut idr = false;
    for nal in split_annexb(data) {
        let kind = nal_type(nal, hevc);
        let is_set = if hevc { matches!(kind, 32..=34) } else { matches!(kind, 7 | 8) };
        if is_set {
            sets.push(nal.to_vec());
            continue;
        }
        // AUD: VideoToolbox no los emitía.
        if (hevc && kind == 35) || (!hevc && kind == 9) {
            continue;
        }
        idr |= if hevc { matches!(kind, 16..=21) } else { kind == 5 };
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
    (out, sets, idr)
}

/// Átomo `avcC` con el primer SPS y PPS.
pub fn avcc(sets: &[Vec<u8>]) -> Option<Vec<u8>> {
    let sps = sets.iter().find(|n| nal_type(n, false) == 7)?;
    let pps = sets.iter().find(|n| nal_type(n, false) == 8)?;
    if sps.len() < 4 {
        return None;
    }
    let mut out = vec![1, sps[1], sps[2], sps[3], 0xFF, 0xE1];
    out.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    out.extend_from_slice(sps);
    out.push(1);
    out.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    out.extend_from_slice(pps);
    Some(out)
}

/// Bytes de la NAL sin los de prevención de emulación (00 00 03).
fn unescape(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

/// Átomo `hvcC` con VPS, SPS y PPS.
pub fn hvcc(sets: &[Vec<u8>]) -> Option<Vec<u8>> {
    let find = |kind: u8| sets.iter().find(|n| nal_type(n, true) == kind);
    let (vps, sps, pps) = (find(32)?, find(33)?, find(34)?);
    let raw = unescape(sps);
    // Cabecera NAL (2 bytes), 1 byte con vps_id/max_sub_layers y después
    // profile_tier_level: 1 + 4 + 6 + 1 bytes.
    let ptl = raw.get(3..15)?;
    let mut out = Vec::with_capacity(64 + vps.len() + sps.len() + pps.len());
    out.push(1); // configurationVersion
    out.push(ptl[0]); // profile_space, tier_flag, profile_idc
    out.extend_from_slice(&ptl[1..5]); // profile_compatibility_flags
    out.extend_from_slice(&ptl[5..11]); // constraint_indicator_flags
    out.push(ptl[11]); // level_idc
    out.extend_from_slice(&[0xF0, 0x00]); // min_spatial_segmentation_idc
    out.push(0xFC); // parallelismType
    out.push(0xFD); // chroma_format_idc = 1 (4:2:0)
    out.push(0xF8); // bit_depth_luma_minus8 = 0
    out.push(0xF8); // bit_depth_chroma_minus8 = 0
    out.extend_from_slice(&[0, 0]); // avgFrameRate
    // constantFrameRate 0, numTemporalLayers 1, temporalIdNested 1, lengthSizeMinusOne 3.
    out.push(0x0F);
    out.push(3);
    for nal in [vps, sps, pps] {
        out.push(0x80 | nal_type(nal, true));
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
        out.extend_from_slice(nal);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_annexb_to_avcc_and_extracts_parameter_sets() {
        let sps = [0x67, 0x64, 0x00, 0x1f, 0xac];
        let pps = [0x68, 0xee, 0x3c, 0x80];
        let idr = [0x65, 0x88, 0x84, 0x00, 0x21];
        let mut data = vec![0, 0, 0, 1];
        data.extend_from_slice(&sps);
        data.extend_from_slice(&[0, 0, 0, 1]);
        data.extend_from_slice(&pps);
        data.extend_from_slice(&[0, 0, 1]);
        data.extend_from_slice(&idr);
        let (avcc_data, sets, key) = annexb_to_avcc(&data, false);
        assert!(key);
        assert_eq!(sets, vec![sps.to_vec(), pps.to_vec()]);
        let mut expected = (idr.len() as u32).to_be_bytes().to_vec();
        expected.extend_from_slice(&idr);
        assert_eq!(avcc_data, expected);
        let record = avcc(&sets).unwrap();
        assert_eq!(&record[..6], &[1, 0x64, 0x00, 0x1f, 0xFF, 0xE1]);
        assert_eq!(record.len(), 6 + 2 + sps.len() + 1 + 2 + pps.len());
    }

    #[test]
    fn removes_emulation_prevention_bytes() {
        assert_eq!(unescape(&[0, 0, 3, 1, 0, 0, 3, 0]), vec![0, 0, 1, 0, 0, 0]);
    }
}
