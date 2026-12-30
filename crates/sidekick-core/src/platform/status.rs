//! Processor, memory and graphics use from Windows performance counters.

use std::{collections::HashMap, time::Duration};

use serde::Serialize;
use windows::{
    Win32::{
        Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
        System::{
            Performance::{
                PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
                PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
            },
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        },
    },
    core::HSTRING,
};

use super::windows::process_name;
use crate::{CoreError, Result};

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone, Serialize)]
pub struct AppUse {
    pub app: String,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemStatus {
    pub cpu_percent: f64,
    pub memory_used_gb: f64,
    pub memory_total_gb: f64,
    /// Busiest engine across all graphics cards, as Task Manager reports it.
    pub gpu_percent: Option<f64>,
    pub gpu_memory_used_gb: Option<f64>,
    pub graphics_cards: Vec<GraphicsCard>,
    pub busiest_by_cpu: Vec<AppUse>,
    pub busiest_by_gpu: Vec<AppUse>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphicsCard {
    pub name: String,
    pub dedicated_memory_gb: f64,
}

struct Query(PDH_HQUERY);

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the handle came from PdhOpenQueryW and is closed once.
        unsafe { PdhCloseQuery(self.0) };
    }
}

impl Query {
    fn add(&self, path: &str) -> Option<PDH_HCOUNTER> {
        let mut counter = PDH_HCOUNTER::default();
        // SAFETY: valid query handle and output pointer.
        (unsafe { PdhAddEnglishCounterW(self.0, &HSTRING::from(path), 0, &mut counter) } == 0).then_some(counter)
    }
}

/// Reads every instance of a wildcard counter.
fn values(counter: Option<PDH_HCOUNTER>) -> Vec<(String, f64)> {
    let Some(counter) = counter else { return vec![] };
    let (mut size, mut count) = (0u32, 0u32);
    // SAFETY: the first call reports the size; the buffer is then allocated with that size and
    // alignment, and names point into it while it is alive.
    unsafe {
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA {
            return vec![];
        }
        let slots = (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
        let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); slots];
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buffer.as_mut_ptr())) != 0 {
            return vec![];
        }
        buffer[..(count as usize).min(slots)]
            .iter()
            .filter(|i| i.FmtValue.CStatus <= 1)
            .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
            .collect()
    }
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn top(totals: HashMap<String, f64>) -> Vec<AppUse> {
    let mut all: Vec<_> =
        totals.into_iter().filter(|(_, p)| *p >= 0.5).map(|(app, p)| AppUse { app, percent: round(p) }).collect();
    all.sort_by(|a, b| b.percent.total_cmp(&a.percent));
    all.truncate(5);
    all
}

/// Takes two samples 600 ms apart. Call from a worker thread.
pub fn read() -> Result<SystemStatus> {
    let failed = || CoreError::system("Windows didn't return performance data.");
    let mut handle = PDH_HQUERY::default();
    // SAFETY: valid output pointer.
    if unsafe { PdhOpenQueryW(None, 0, &mut handle) } != 0 {
        return Err(failed());
    }
    let query = Query(handle);
    let cpu = query.add(r"\Processor(_Total)\% Processor Time");
    let processes = query.add(r"\Process(*)\% Processor Time");
    let engines = query.add(r"\GPU Engine(*)\Utilization Percentage");
    let gpu_memory = query.add(r"\GPU Adapter Memory(*)\Dedicated Usage");
    // SAFETY: valid query handle.
    unsafe {
        PdhCollectQueryData(query.0);
        std::thread::sleep(Duration::from_millis(600));
        if PdhCollectQueryData(query.0) != 0 {
            return Err(failed());
        }
    }

    let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
    let mut by_cpu: HashMap<String, f64> = HashMap::new();
    for (name, value) in values(processes) {
        let app = name.split('#').next().unwrap_or(&name);
        if !matches!(app, "_Total" | "Idle") {
            *by_cpu.entry(app.to_owned()).or_default() += value / cores;
        }
    }

    // Instances look like "pid_1234_luid_0x0_0xABCD_phys_0_eng_3_engtype_3D".
    let mut by_engine: HashMap<String, f64> = HashMap::new();
    let mut by_gpu: HashMap<String, f64> = HashMap::new();
    let has_gpu = engines.is_some();
    for (name, value) in values(engines) {
        let Some((pid, engine)) = name.strip_prefix("pid_").and_then(|r| r.split_once('_')) else { continue };
        *by_engine.entry(engine.to_owned()).or_default() += value;
        if value > 0.05
            && let Some(app) = pid.parse().ok().and_then(process_name)
        {
            *by_gpu.entry(app).or_default() += value;
        }
    }

    let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: dwLength is set as the API requires.
    unsafe { GlobalMemoryStatusEx(&mut memory) }?;

    Ok(SystemStatus {
        cpu_percent: round(values(cpu).first().map_or(0.0, |v| v.1)),
        memory_used_gb: round((memory.ullTotalPhys - memory.ullAvailPhys) as f64 / GB),
        memory_total_gb: round(memory.ullTotalPhys as f64 / GB),
        gpu_percent: has_gpu.then(|| round(by_engine.values().copied().fold(0.0, f64::max).min(100.0))),
        gpu_memory_used_gb: gpu_memory.map(|c| round(values(Some(c)).iter().map(|v| v.1).sum::<f64>() / GB)),
        graphics_cards: graphics_cards().unwrap_or_default(),
        busiest_by_cpu: top(by_cpu),
        busiest_by_gpu: top(by_gpu),
    })
}

fn graphics_cards() -> windows::core::Result<Vec<GraphicsCard>> {
    let mut out = vec![];
    // SAFETY: standard DXGI enumeration, which ends with an error after the last adapter.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let d = adapter.GetDesc1()?;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
            out.push(GraphicsCard {
                name: String::from_utf16_lossy(&d.Description[..end]),
                dedicated_memory_gb: round(d.DedicatedVideoMemory as f64 / GB),
            });
        }
    }
    Ok(out)
}
