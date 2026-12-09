//! Uso de la GPU con los contadores de rendimiento de Windows («GPU Engine»).

use parking_lot::Mutex;
use std::sync::OnceLock;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::PCWSTR;

struct Query {
    query: isize,
    counter: isize,
}

// SAFETY: los handles de PDH se usan siempre con el Mutex tomado.
unsafe impl Send for Query {}

fn query() -> Option<&'static Mutex<Query>> {
    static Q: OnceLock<Option<Mutex<Query>>> = OnceLock::new();
    Q.get_or_init(|| {
        let path = crate::wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
        // SAFETY: salidas locales; la ruta del contador vive durante la llamada.
        unsafe {
            let mut query = windows::Win32::System::Performance::PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter = windows::Win32::System::Performance::PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) != 0 {
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(Mutex::new(Query { query: query.0 as isize, counter: counter.0 as isize }))
        }
    })
    .as_ref()
}

/// Porcentaje de uso del motor 3D de la GPU. Con varias GPU se queda con la
/// de `luid` (el LUID del adaptador); si no la encuentra, la más usada.
pub fn accelerator_utilization(luid: Option<u64>) -> Option<f32> {
    let q = query()?.lock();
    let query = windows::Win32::System::Performance::PDH_HQUERY(q.query as *mut _);
    let counter = windows::Win32::System::Performance::PDH_HCOUNTER(q.counter as *mut _);
    // SAFETY: handles válidos (bajo el Mutex); se pide el tamaño y luego se
    // rellena un búfer alineado de ese tamaño.
    unsafe {
        if PdhCollectQueryData(query) != 0 {
            return None;
        }
        let (mut size, mut count) = (0u32, 0u32);
        let status = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if status != PDH_MORE_DATA {
            return None;
        }
        let items = (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) + 1;
        let mut buf = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); items];
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buf.as_mut_ptr())) != 0 {
            return None;
        }
        // Instancias «pid_1234_luid_0x00000000_0x0000C2F5_phys_0_eng_0_engtype_3D»: se suman por adaptador.
        let mut per_adapter: Vec<(u64, f64)> = Vec::new();
        for item in &buf[..count as usize] {
            let name = item.szName.to_string().unwrap_or_default();
            let value = item.FmtValue.Anonymous.doubleValue;
            let Some(adapter) = parse_luid(&name) else { continue };
            match per_adapter.iter_mut().find(|(l, _)| *l == adapter) {
                Some((_, sum)) => *sum += value,
                None => per_adapter.push((adapter, value)),
            }
        }
        let matched = luid.and_then(|l| per_adapter.iter().find(|(a, _)| *a == l)).map(|(_, v)| *v);
        let value = matched.or_else(|| per_adapter.iter().map(|(_, v)| *v).reduce(f64::max))?;
        Some(value.clamp(0.0, 100.0) as f32)
    }
}

fn parse_luid(name: &str) -> Option<u64> {
    let rest = &name[name.find("luid_0x")? + 7..];
    let (high, rest) = rest.split_once("_0x")?;
    let low = rest.get(..8)?;
    Some((u64::from_str_radix(high, 16).ok()? << 32) | u64::from_str_radix(low, 16).ok()?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_adapter_luid() {
        let name = "pid_1234_luid_0x00000000_0x0000C2F5_phys_0_eng_0_engtype_3D";
        assert_eq!(super::parse_luid(name), Some(0xC2F5));
    }
}
