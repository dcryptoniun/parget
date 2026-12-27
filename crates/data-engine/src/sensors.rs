//! Cross-platform hardware sensor telemetry powered by `sysinfo`.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use sysinfo::{Components, Disks, Networks, System};

/// Snapshot of system hardware metrics exposed to Widgets, Island, and Plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SensorSnapshot {
    /// Total CPU usage percentage (0–100).
    pub cpu_total_percent: f32,
    /// Per-core CPU usage percentages (0–100).
    pub cpu_per_core: Vec<f32>,
    /// Used RAM in bytes.
    pub memory_used_bytes: u64,
    /// Total RAM in bytes.
    pub memory_total_bytes: u64,
    /// Memory utilization percentage (0–100).
    pub memory_percent: f32,
    /// Maximum reported component temperature in Celsius, if available.
    pub max_temp_celsius: Option<f32>,
    /// Network download rate in bytes/sec (aggregate across interfaces).
    pub net_rx_bytes_per_sec: u64,
    /// Network upload rate in bytes/sec.
    pub net_tx_bytes_per_sec: u64,
    /// Total disk space bytes across mounted volumes.
    pub disk_total_bytes: u64,
    /// Available disk space bytes across mounted volumes.
    pub disk_available_bytes: u64,
    /// System uptime in seconds.
    pub uptime_secs: u64,
    /// Estimated GPU load percentage (0–100) if exposed by OS.
    pub gpu_load_percent: Option<f32>,
    /// Battery percentage (0–100) if running on battery hardware.
    pub battery_percent: Option<u8>,
    /// True if currently discharging on battery.
    pub on_battery: bool,
    /// Hostname.
    pub hostname: String,
    /// OS name and version string.
    pub os_name: String,
}

/// Stateful collector maintaining rolling histories for histogram meters.
pub struct SensorCollector {
    sys: Option<System>,
    networks: Option<Networks>,
    disks: Option<Disks>,
    components: Option<Components>,
    cpu_history: VecDeque<f32>,
    mem_history: VecDeque<f32>,
    history_cap: usize,
    last_snapshot: SensorSnapshot,
}

impl std::fmt::Debug for SensorCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SensorCollector")
            .field("history_len", &self.cpu_history.len())
            .field("last_cpu", &self.last_snapshot.cpu_total_percent)
            .finish()
    }
}

impl Default for SensorCollector {
    fn default() -> Self {
        Self::new(60)
    }
}

impl SensorCollector {
    /// Creates a new sensor collector retaining `history_cap` samples for histograms.
    #[must_use]
    pub fn new(history_cap: usize) -> Self {
        let mut sys = System::new_all().ok();
        if let Some(ref mut s) = sys {
            s.refresh_all();
        }
        let networks = Networks::new_with_refreshed_list().ok();
        let disks = Disks::new_with_refreshed_list().ok();
        let components = Components::new_with_refreshed_list().ok();
        let cap = history_cap.max(8);
        let mut collector = Self {
            sys,
            networks,
            disks,
            components,
            cpu_history: VecDeque::with_capacity(cap),
            mem_history: VecDeque::with_capacity(cap),
            history_cap: cap,
            last_snapshot: SensorSnapshot::default(),
        };
        let _ = collector.refresh();
        collector
    }

    /// Refreshes live system metrics and appends to rolling history buffers.
    pub fn refresh(&mut self) -> &SensorSnapshot {
        let (cpu_per_core, cpu_total_percent, mem_total, mem_used) =
            if let Some(ref mut sys) = self.sys {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                let cores: Vec<f32> = sys.cpus().iter().map(sysinfo::Cpu::usage).collect();
                let total = sys.global_cpu_usage().clamp(0.0, 100.0);
                (cores, total, sys.total_memory(), sys.used_memory())
            } else {
                (Vec::new(), 0.0, 0, 0)
            };

        let memory_percent = if mem_total > 0 {
            ((mem_used as f64 / mem_total as f64) * 100.0) as f32
        } else {
            0.0
        };

        let max_temp_celsius = if let Some(ref mut comps) = self.components {
            comps.refresh(true);
            comps
                .iter()
                .filter_map(sysinfo::Component::temperature)
                .reduce(f32::max)
        } else {
            None
        };

        let (mut net_rx, mut net_tx) = (0u64, 0u64);
        if let Some(ref mut nets) = self.networks {
            nets.refresh(true);
            for (_, data) in &*nets {
                net_rx = net_rx.saturating_add(data.received());
                net_tx = net_tx.saturating_add(data.transmitted());
            }
        }

        let (mut disk_total, mut disk_avail) = (0u64, 0u64);
        if let Some(ref mut disks) = self.disks {
            disks.refresh(true);
            for disk in &*disks {
                disk_total = disk_total.saturating_add(disk.total_space());
                disk_avail = disk_avail.saturating_add(disk.available_space());
            }
        }

        let power = win_bridge::query_power_status().ok();
        let snapshot = SensorSnapshot {
            cpu_total_percent,
            cpu_per_core,
            memory_used_bytes: mem_used,
            memory_total_bytes: mem_total,
            memory_percent,
            max_temp_celsius,
            net_rx_bytes_per_sec: net_rx,
            net_tx_bytes_per_sec: net_tx,
            disk_total_bytes: disk_total,
            disk_available_bytes: disk_avail,
            uptime_secs: System::uptime().unwrap_or(0),
            gpu_load_percent: None,
            battery_percent: power.as_ref().and_then(|p| p.battery_percent),
            on_battery: power.as_ref().is_some_and(|p| p.on_battery),
            hostname: System::host_name().unwrap_or_else(|_| "windows-host".to_string()),
            os_name: System::long_os_version().unwrap_or_else(|_| "Windows".to_string()),
        };

        push_capped(
            &mut self.cpu_history,
            snapshot.cpu_total_percent,
            self.history_cap,
        );
        push_capped(
            &mut self.mem_history,
            snapshot.memory_percent,
            self.history_cap,
        );
        self.last_snapshot = snapshot;
        &self.last_snapshot
    }

    /// Latest cached snapshot without polling the OS.
    #[must_use]
    pub fn latest(&self) -> &SensorSnapshot {
        &self.last_snapshot
    }

    /// Rolling CPU history percentages (oldest → newest).
    #[must_use]
    pub fn cpu_history(&self) -> Vec<f32> {
        self.cpu_history.iter().copied().collect()
    }

    /// Rolling memory history percentages (oldest → newest).
    #[must_use]
    pub fn mem_history(&self) -> Vec<f32> {
        self.mem_history.iter().copied().collect()
    }

    /// Returns the top running processes ordered by memory usage (descending).
    #[must_use]
    pub fn top_processes(&mut self, limit: usize) -> Vec<ProcessSnapshot> {
        let cap = limit.clamp(1, 100);
        let Some(ref mut sys) = self.sys else {
            return Vec::new();
        };
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mut procs: Vec<ProcessSnapshot> = sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcessSnapshot {
                pid: pid.as_u32(),
                name: p.name().to_string_lossy().to_string(),
                cpu_percent: p.cpu_usage().clamp(0.0, 100.0),
                memory_bytes: p.memory(),
            })
            .collect();
        procs.sort_by_key(|a| std::cmp::Reverse(a.memory_bytes));
        procs.truncate(cap);
        procs
    }
}

/// Lightweight snapshot of a single running process for Parget's Activity Monitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessSnapshot {
    /// OS process identifier.
    pub pid: u32,
    /// Process executable name.
    pub name: String,
    /// Instantaneous CPU utilization percentage (`0.0..=100.0`).
    pub cpu_percent: f32,
    /// Resident memory usage in bytes.
    pub memory_bytes: u64,
}

fn push_capped(buf: &mut VecDeque<f32>, value: f32, cap: usize) {
    if buf.len() >= cap {
        buf.pop_front();
    }
    buf.push_back(value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collector_populates_valid_snapshot() {
        let mut c = SensorCollector::new(16);
        let snap = c.refresh();
        assert!(snap.memory_total_bytes > 0);
        assert!(snap.cpu_total_percent >= 0.0 && snap.cpu_total_percent <= 100.0);
        assert!(!c.cpu_history().is_empty());
    }
}
