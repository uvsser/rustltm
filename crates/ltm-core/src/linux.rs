use super::{Graphics, Process, SystemSnapshot, Traffic};
use std::{collections::BTreeMap, fs, path::Path, time::Instant};

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.lines()
        .find_map(|l| l.strip_prefix(key))?
        .split_whitespace()
        .next()
}
fn bytes(s: &str, key: &str) -> Option<u64> {
    field(s, key)?.parse::<u64>().ok()?.checked_mul(1024)
}

#[derive(Clone, Copy)]
struct Cpu {
    total: u64,
    idle: u64,
}
fn cpu(line: &str) -> Option<Cpu> {
    let mut fields = line.split_whitespace().skip(1);
    let mut total = 0u64;
    let mut idle = 0u64;
    for i in 0..8 {
        let value = fields.next()?.parse::<u64>().ok()?;
        total = total.checked_add(value)?;
        if i == 3 || i == 4 {
            idle = idle.checked_add(value)?;
        }
    }
    Some(Cpu { total, idle })
}
fn utilization(now: Cpu, old: Cpu) -> Option<f32> {
    let delta = now.total.checked_sub(old.total)?;
    let busy = delta.checked_sub(now.idle.checked_sub(old.idle)?)?;
    (delta > 0).then(|| 100. * busy as f32 / delta as f32)
}

type Counters = BTreeMap<String, (u64, u64)>;
fn rates(now: &Counters, old: &Counters, elapsed: f64) -> Vec<Traffic> {
    if elapsed <= 0. {
        return Vec::new();
    }
    now.iter()
        .filter_map(|(name, (a, b))| {
            let (x, y) = old.get(name)?;
            Some(Traffic {
                name: name.clone(),
                incoming: (a.checked_sub(*x)? as f64 / elapsed) as u64,
                outgoing: (b.checked_sub(*y)? as f64 / elapsed) as u64,
            })
        })
        .collect()
}
fn sum(rows: &[Traffic]) -> Option<u64> {
    if rows.is_empty() {
        return None;
    }
    rows.iter().try_fold(0u64, |acc, r| {
        acc.checked_add(r.incoming)?.checked_add(r.outgoing)
    })
}
fn network() -> Counters {
    read("/proc/net/dev")
        .lines()
        .filter_map(|l| {
            let (name, fields) = l.split_once(':')?;
            let name = name.trim();
            if name == "lo" {
                return None;
            }
            let mut values = fields.split_whitespace();
            Some((
                name.to_owned(),
                (values.next()?.parse().ok()?, values.nth(7)?.parse().ok()?),
            ))
        })
        .collect()
}
fn disks() -> Counters {
    read("/proc/diskstats")
        .lines()
        .filter_map(|l| {
            let mut v = l.split_whitespace();
            let name = v.nth(2)?;
            if !Path::new("/sys/block").join(name).join("device").exists() {
                return None;
            }
            let a = v.nth(2)?.parse::<u64>().ok()?.checked_mul(512)?;
            let b = v.nth(3)?.parse::<u64>().ok()?.checked_mul(512)?;
            Some((name.to_owned(), (a, b)))
        })
        .collect()
}
fn graphics() -> Option<(Graphics, Option<f32>)> {
    let mut cards: Vec<_> = fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let n = entry
                .file_name()
                .to_str()?
                .strip_prefix("card")?
                .parse::<u32>()
                .ok()?;
            Some((n, entry.path()))
        })
        .collect();
    cards.sort_by_key(|c| c.0);
    let path = cards.first()?.1.as_path();
    let device = path.join("device");
    let driver = fs::read_link(device.join("driver"))
        .ok()?
        .file_name()?
        .to_string_lossy()
        .into_owned();
    let id = read(device.join("uevent"))
        .lines()
        .find_map(|l| l.strip_prefix("PCI_ID="))
        .unwrap_or("Unknown")
        .to_owned();
    let mhz = read(path.join("gt_act_freq_mhz")).trim().parse().ok();
    let busy = read(device.join("gpu_busy_percent"))
        .trim()
        .parse()
        .ok()
        .filter(|v| (0.0..=100.0).contains(v));
    Some((
        Graphics {
            driver,
            device: id,
            mhz,
        },
        busy,
    ))
}
fn process(pid: u32, stat: &str, status: &str) -> Option<(Process, u64)> {
    let (name, rest) = stat.split_once('(')?.1.rsplit_once(") ")?;
    let mut fields = rest.split_whitespace();
    let state = fields.next()?.chars().next()?;
    let ticks = fields
        .nth(10)?
        .parse::<u64>()
        .ok()?
        .checked_add(fields.next()?.parse().ok()?)?;
    let threads = fields.nth(4)?.parse().ok()?;
    let start = fields.nth(1)?.parse().ok()?;
    let name = name.chars().filter(|c| !c.is_control()).collect();
    Some((
        Process {
            pid,
            start,
            state,
            threads,
            name,
            cpu: None,
            disk_bytes_per_second: None,
            rss: bytes(status, "VmRSS:"),
            uid: field(status, "Uid:")?.parse().ok(),
        },
        ticks,
    ))
}

struct ProcessCounters {
    ticks: u64,
    io: Option<u64>,
    time: Instant,
}
fn io_bytes(data: &str) -> Option<u64> {
    field(data, "read_bytes:")?
        .parse::<u64>()
        .ok()?
        .checked_add(field(data, "write_bytes:")?.parse().ok()?)
}
#[derive(Default)]
pub struct Collector {
    name: String,
    cpus: BTreeMap<String, Cpu>,
    previous: BTreeMap<(u32, u64), ProcessCounters>,
    net: Counters,
    disk: Counters,
    last: Option<Instant>,
}
impl Collector {
    fn processes(&mut self, total: Option<u64>) -> Option<Vec<Process>> {
        let mut next = BTreeMap::new();
        let mut rows = Vec::new();
        for entry in fs::read_dir("/proc").ok()?.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let path = entry.path();
            let Ok(raw) = fs::read(path.join("stat")) else {
                continue;
            };
            let Ok(status) = fs::read(path.join("status")) else {
                continue;
            };
            let Some((mut p, ticks)) = process(
                pid,
                &String::from_utf8_lossy(&raw),
                &String::from_utf8_lossy(&status),
            ) else {
                continue;
            };
            let key = (pid, p.start);
            let io = io_bytes(&read(path.join("io")));
            let time = Instant::now();
            let previous = self.previous.get(&key);
            p.disk_bytes_per_second = previous.and_then(|prev| {
                let elapsed = time.duration_since(prev.time).as_secs_f64();
                let delta = io?.checked_sub(prev.io?)?;
                (elapsed > 0.).then(|| (delta as f64 / elapsed) as u64)
            });
            p.cpu = total
                .filter(|t| *t > 0)
                .and_then(|d| Some(100. * ticks.checked_sub(previous?.ticks)? as f32 / d as f32));
            next.insert(key, ProcessCounters { ticks, io, time });
            rows.push(p);
        }
        self.previous = next;
        rows.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.rss.cmp(&a.rss))
                .then(a.pid.cmp(&b.pid))
        });
        Some(rows)
    }
    pub fn sample(&mut self) -> SystemSnapshot {
        if self.name.is_empty() {
            self.name = read("/proc/cpuinfo")
                .lines()
                .find_map(|l| {
                    l.strip_prefix("model name")?
                        .split_once(':')
                        .map(|(_, s)| s.trim().to_owned())
                })
                .unwrap_or_default();
        }
        let now = Instant::now();
        let elapsed = self
            .last
            .replace(now)
            .map_or(0., |t| now.duration_since(t).as_secs_f64());
        let mut s = SystemSnapshot {
            cpu_name: self.name.clone(),
            ..Default::default()
        };
        let mut cpus = BTreeMap::new();
        let mut total = None;
        for l in read("/proc/stat")
            .lines()
            .take_while(|l| l.starts_with("cpu"))
        {
            let Some(c) = cpu(l) else { continue };
            let Some(id) = l.split_whitespace().next() else {
                continue;
            };
            let old = self.cpus.get(id);
            let value = old.and_then(|o| utilization(c, *o));
            if id == "cpu" {
                s.cpu_percent = value;
                total = old.and_then(|o| c.total.checked_sub(o.total));
            } else {
                if let Ok(index) = id[3..].parse() {
                    s.logical_ids.push(index);
                    s.logical.push(value);
                }
            }
            cpus.insert(id.to_owned(), c);
        }
        self.cpus = cpus;
        let mem = read("/proc/meminfo");
        s.memory_total = bytes(&mem, "MemTotal:");
        s.memory_used_bytes = s
            .memory_total
            .and_then(|v| v.checked_sub(bytes(&mem, "MemAvailable:")?));
        s.swap_total = bytes(&mem, "SwapTotal:");
        s.swap_used = s
            .swap_total
            .and_then(|v| v.checked_sub(bytes(&mem, "SwapFree:")?));
        s.uptime_seconds = read("/proc/uptime")
            .split('.')
            .next()
            .and_then(|v| v.parse().ok());
        let net = network();
        let disk = disks();
        s.network = rates(&net, &self.net, elapsed);
        s.disks = rates(&disk, &self.disk, elapsed);
        s.network_bytes_per_second = sum(&s.network);
        s.disk_bytes_per_second = sum(&s.disks);
        self.net = net;
        self.disk = disk;
        if let Some((gpu, busy)) = graphics() {
            s.graphics = Some(gpu);
            s.gpu_percent = busy;
        }
        s.processes = self.processes(total);
        s
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_deltas() {
        let a = cpu("cpu 10 0 0 10 0 0 0 0 100").unwrap();
        let b = cpu("cpu 11 0 0 13 0 0 0 0 101").unwrap();
        assert_eq!(utilization(b, a), Some(25.));
        assert_eq!(utilization(a, b), None);
        assert_eq!(utilization(a, a), None);
        assert!(cpu("cpu 1").is_none());
    }
    #[test]
    fn io_delta() {
        let a = Counters::from([("a".into(), (1, 2))]);
        let b = Counters::from([("a".into(), (5, 4))]);
        assert_eq!(sum(&rates(&b, &a, 2.)), Some(3));
        assert_eq!(sum(&rates(&a, &b, 1.)), None);
    }
    #[test]
    fn optional_io() {
        assert_eq!(io_bytes("read_bytes: 1\nwrite_bytes: 8"), Some(9));
        assert_eq!(io_bytes(""), None);
    }
    #[test]
    fn stat_offsets() {
        let (p, t) = process(
            1,
            "1 (name ) test) S 0 0 0 0 0 0 0 0 0 0 12 7 0 0 0 0 3 0 1234 0",
            "Uid: 99\nVmRSS: 42 kB",
        )
        .unwrap();
        assert_eq!((p.start, p.threads, t, p.rss), (1234, 3, 19, Some(43008)));
        assert_eq!(p.name, "name ) test");
    }
}
