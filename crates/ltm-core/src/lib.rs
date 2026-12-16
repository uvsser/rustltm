//! Presentation-independent resource data. Missing readings are never zero.
#![forbid(unsafe_code)]

mod linux;
pub use linux::Collector;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub start: u64,
    pub name: String,
    pub state: char,
    pub threads: u64,
    pub rss: Option<u64>,
    pub cpu: Option<f32>,
    pub uid: Option<u32>,
    pub disk_bytes_per_second: Option<u64>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Graphics {
    pub driver: String,
    pub device: String,
    pub mhz: Option<u64>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Traffic {
    pub name: String,
    pub incoming: u64,
    pub outgoing: u64,
}

/// Rates are bytes per second. Memory fields are bytes.
#[derive(Debug, Default, PartialEq)]
pub struct SystemSnapshot {
    pub cpu_name: String,
    pub logical: Vec<Option<f32>>,
    pub logical_ids: Vec<u32>,
    pub memory_total: Option<u64>,
    pub swap_used: Option<u64>,
    pub swap_total: Option<u64>,
    pub uptime_seconds: Option<u64>,
    pub processes: Option<Vec<Process>>,
    pub graphics: Option<Graphics>,
    pub network: Vec<Traffic>,
    pub disks: Vec<Traffic>,

    /// Busy time across all logical CPUs, normalized to 0–100 percent.
    pub cpu_percent: Option<f32>,
    /// Physical memory in use (total minus available).
    pub memory_used_bytes: Option<u64>,
    /// Device utilization, when supported.
    pub gpu_percent: Option<f32>,
    /// Combined read and write throughput.
    pub disk_bytes_per_second: Option<u64>,
    /// Combined receive and transmit throughput.
    pub network_bytes_per_second: Option<u64>,
}

#[test]
fn unavailable_is_distinct_from_idle() {
    let empty = SystemSnapshot::default();
    assert_eq!(empty.cpu_percent, None);
    assert_eq!(empty.memory_used_bytes, None);
    assert_eq!(empty.gpu_percent, None);
    assert_eq!(empty.disk_bytes_per_second, None);
    assert_eq!(empty.network_bytes_per_second, None);
    assert_ne!(
        empty,
        SystemSnapshot {
            cpu_percent: Some(0.0),
            ..Default::default()
        }
    );
}

/// Single-slot mailbox. Rendering never waits on the collector.
pub struct Monitor {
    latest: Arc<Mutex<Option<SystemSnapshot>>>,
    stop: mpsc::Sender<()>,
    handle: Option<std::thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn start(wake: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let (stop, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let slot = latest.clone();
        let handle = std::thread::Builder::new()
            .name("linux-sampler".into())
            .spawn(move || {
                let mut collector = Collector::default();
                loop {
                    let start = std::time::Instant::now();
                    let sample = collector.sample();
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(sample);
                    }
                    wake();
                    if !matches!(
                        rx.recv_timeout(Duration::from_secs(1).saturating_sub(start.elapsed())),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })?;
        Ok(Self {
            latest,
            stop,
            handle: Some(handle),
        })
    }
    pub fn take(&self) -> Option<SystemSnapshot> {
        self.latest.try_lock().ok()?.take()
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn worker_delivers_and_stops() {
    let (send, recv) = mpsc::channel();
    let worker = Monitor::start(move || {
        let _ = send.send(());
    })
    .unwrap();
    recv.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(worker.take().is_some());
    drop(worker);
    assert!(matches!(
        recv.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
}
