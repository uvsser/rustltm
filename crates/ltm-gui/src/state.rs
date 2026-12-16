use ltm_core::SystemSnapshot;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Overview,
    Processes,
    Performance,
    Cpu,
    Memory,
    Gpu,
    Storage,
    Network,
    Services,
    System,
    Settings,
    Security,
}
impl Page {
    pub const ALL: [Self; 11] = [
        Self::Overview,
        Self::Processes,
        Self::Performance,
        Self::Cpu,
        Self::Memory,
        Self::Gpu,
        Self::Storage,
        Self::Network,
        Self::Services,
        Self::System,
        Self::Settings,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Processes => "Processes",
            Self::Performance => "Performance",
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Gpu => "GPU",
            Self::Storage => "Storage",
            Self::Network => "Network",
            Self::Services => "Services",
            Self::System => "System Information",
            Self::Settings => "Settings",
            Self::Security => "System Security",
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource {
    #[default]
    Cpu,
    Memory,
    Gpu,
    Disk,
    Network,
}

impl Resource {
    pub const ALL: [Self; 5] = [
        Self::Cpu,
        Self::Memory,
        Self::Gpu,
        Self::Disk,
        Self::Network,
    ];

    pub fn page(self) -> Page {
        [
            Page::Cpu,
            Page::Memory,
            Page::Gpu,
            Page::Storage,
            Page::Network,
        ][self as usize]
    }
    pub fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Cpu => ("CPU", "Total utilization"),
            Self::Memory => ("Memory", "Physical memory in use"),
            Self::Gpu => ("GPU", "Device utilization"),
            Self::Disk => ("Storage", "Read + write"),
            Self::Network => ("Network", "Receive + transmit"),
        }
    }

    pub fn reading(self, s: &SystemSnapshot) -> Option<String> {
        match self {
            Self::Cpu => s.cpu_percent.map(|v| format!("{v:.1}%")),
            Self::Gpu => s
                .gpu_percent
                .map(|v| format!("{v:.1}%"))
                .or_else(|| Some(format!("{} MHz", s.graphics.as_ref()?.mhz?))),
            Self::Memory => s
                .memory_used_bytes
                .map(|v| format!("{:.1} GiB", v as f64 / 1073741824.0)),
            Self::Disk => s.disk_bytes_per_second.map(rate),
            Self::Network => s.network_bytes_per_second.map(rate),
        }
    }
}

#[derive(Default)]
pub struct App {
    pub page: Page,
    pub resource: Resource,
    pub reduced_motion: bool,
    pub last_view: Option<(Page, Resource)>,
    pub changed_at: f64,
    pub focus_search: bool,
    pub quick: Option<String>,
    pub monitor: Option<ltm_core::Monitor>,
    pub history: std::collections::VecDeque<[Option<f32>; 6]>,
    pub cores: Vec<std::collections::VecDeque<Option<f32>>>,
    pub grouped: bool,
    pub frozen: bool,
    pub status_filter: crate::processes::Filter,
    pub pins: std::collections::HashSet<(u32, u64)>,
    pub expanded: std::collections::HashSet<String>,
    pub groups: Vec<crate::processes::GroupRow>,
    pub prompt: Option<crate::processes::Prompt>,
    pub preview: Option<(String, f64)>,
    pub process_menu: Option<crate::processes::Menu>,
    pub icons: crate::icons::Apps,
    pub sample_at: Option<f64>,
    pub search_index: usize,
    pub latest_sample: bool,
    pub top_memory: bool,
    pub service_preview: bool,
    pub initial_error: bool,
    pub span: usize,
    pub prior: Option<[Option<f32>; 6]>,
    pub selection: Option<(u32, u64)>,
    pub sort: usize,
    pub reverse: bool,
    pub filtered: Vec<usize>,

    pub collapsed: bool,
    pub light: bool,
    pub query: String,
    pub snapshot: SystemSnapshot,
}

impl App {
    pub fn open_resource(&mut self, r: Resource) {
        self.resource = r;

        self.page = r.page();
    }
}

pub fn rate(v: u64) -> String {
    if v >= 1048576 {
        format!("{:.1} MiB/s", v as f64 / 1048576.)
    } else if v >= 1024 {
        format!("{:.1} KiB/s", v as f64 / 1024.)
    } else {
        format!("{v} B/s")
    }
}
impl Resource {
    pub fn color(self, light: bool) -> eframe::egui::Color32 {
        let (r, g, b) = match self {
            Self::Cpu => (68, 155, 255),
            Self::Memory => (165, 130, 251),
            Self::Gpu => (45, 199, 169),
            Self::Disk => (250, 165, 64),
            Self::Network => (84, 179, 228),
        };
        let c = eframe::egui::Color32::from_rgb(r, g, b);
        if light {
            eframe::egui::Color32::from_rgb(
                r.saturating_sub(25),
                g.saturating_sub(32),
                b.saturating_sub(7),
            )
        } else {
            c
        }
    }
}
impl App {
    pub fn receive(&mut self) {
        // The monitor's one-slot mailbox keeps only the latest sample while frozen.
        if self.frozen {
            return;
        }
        let Some(s) = self.monitor.as_ref().and_then(|m| m.take()) else {
            return;
        };
        self.apply_sample(s);
    }
    fn apply_sample(&mut self, s: SystemSnapshot) {
        self.latest_sample = true;
        self.prior = self
            .history
            .front()
            .copied()
            .filter(|_| self.history.len() == 60);
        if self.history.len() == 60 {
            self.history.pop_front();
        }
        self.history.push_back([
            s.cpu_percent,
            s.memory_used_bytes
                .zip(s.memory_total)
                .and_then(|(a, b)| (b > 0).then(|| 100. * a as f32 / b as f32)),
            s.gpu_percent,
            s.disk_bytes_per_second.map(|x| x as f32),
            s.network_bytes_per_second.map(|x| x as f32),
            s.graphics.as_ref().and_then(|g| g.mhz).map(|v| v as f32),
        ]);
        if self.snapshot.logical_ids != s.logical_ids {
            self.cores = vec![Default::default(); s.logical.len()];
        }
        for (history, value) in self.cores.iter_mut().zip(&s.logical) {
            if history.len() == 60 {
                history.pop_front();
            }
            history.push_back(*value);
        }
        if !self.expanded.is_empty() {
            if let Some(rows) = &s.processes {
                self.expanded
                    .retain(|name| rows.iter().any(|row| row.name == *name));
            } else {
                self.expanded.clear();
            }
        }
        if let Some(rows) = &s.processes {
            self.pins
                .retain(|key| rows.iter().any(|r| *key == (r.pid, r.start)));
        }
        self.snapshot = s;
        self.filter();
    }
    pub fn filter(&mut self) {
        self.filtered.clear();
        self.groups.clear();
        let Some(rows) = self.snapshot.processes.as_ref() else {
            return;
        };
        let q = self.query.trim().to_lowercase();
        self.filtered.extend((0..rows.len()).filter(|&i| {
            self.status_filter
                .matches(&rows[i], self.pins.contains(&(rows[i].pid, rows[i].start)))
                && (q.is_empty()
                    || rows[i].name.to_lowercase().contains(&q)
                    || rows[i].pid.to_string().contains(&q))
        }));
        if let Some(menu) = &self.process_menu {
            // Keep the menu target still across samples without freezing its readings.
            self.filtered.sort_by_cached_key(|&i| menu.rank(&rows[i]));
        } else {
            if self.sort != 0 {
                self.filtered.sort_unstable_by(|&a, &b| {
                    let (a, b) = (&rows[a], &rows[b]);
                    match self.sort {
                        1 => a.name.cmp(&b.name),
                        2 => a.pid.cmp(&b.pid),
                        3 => b.rss.cmp(&a.rss),
                        4 => b.threads.cmp(&a.threads),
                        5 => a.uid.cmp(&b.uid),
                        7 => b.disk_bytes_per_second.cmp(&a.disk_bytes_per_second),
                        _ => a.state.cmp(&b.state),
                    }
                    .then(a.pid.cmp(&b.pid))
                });
            }
            if self.reverse {
                self.filtered.reverse();
            }
            if !self.pins.is_empty() {
                self.filtered
                    .sort_by_key(|&idx| !self.pins.contains(&(rows[idx].pid, rows[idx].start)));
            }
        }
        if self.grouped {
            self.groups = crate::processes::groups(rows, &self.filtered, &self.expanded);
        }
        if self.selection.is_some_and(|key| {
            !self
                .filtered
                .iter()
                .any(|&i| (rows[i].pid, rows[i].start) == key)
        }) {
            self.selection = None;
            self.preview = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_have_unique_destinations() {
        for (i, page) in Page::ALL.iter().enumerate() {
            assert!(!Page::ALL[..i].iter().any(|p| p.title() == page.title()));
        }
    }
    #[test]
    fn cards_open_matching_history() {
        let mut app = App::default();
        assert_eq!(app.page, Page::Overview);
        assert!(!app.collapsed && !app.light);
        for r in Resource::ALL {
            assert_eq!(r.reading(&app.snapshot), None);
            app.open_resource(r);
            assert_eq!(app.page, r.page());
            assert_eq!(app.resource, r);
        }
        app.snapshot.cpu_percent = Some(0.0);
        assert_eq!(
            Resource::Cpu.reading(&app.snapshot).as_deref(),
            Some("0.0%")
        );
    }
    #[test]
    fn history_expires_oldest_sample() {
        let mut app = App::default();
        for i in 0..75 {
            app.apply_sample(SystemSnapshot {
                cpu_percent: Some(i as f32),
                logical: vec![Some(i as f32)],
                logical_ids: vec![2],
                ..Default::default()
            });
        }
        assert_eq!(app.history.len(), 60);
        assert_eq!(app.history[0][0], Some(15.));
        assert_eq!(app.cores[0].len(), 60);
    }

    #[test]
    fn pins_follow_process_identity_and_combine_with_filters() {
        use crate::processes::Filter;
        let mut app = App::default();
        let sample = |start| SystemSnapshot {
            processes: Some(
                [(1, 'R'), (2, 'T')]
                    .map(|(pid, state)| ltm_core::Process {
                        pid,
                        state,
                        start,
                        name: format!("Task-{pid}"),
                        threads: 1,
                        rss: None,
                        uid: None,
                        cpu: None,
                        disk_bytes_per_second: None,
                    })
                    .into(),
            ),
            ..Default::default()
        };
        app.apply_sample(sample(17));
        app.pins.insert((2, 17));
        app.filter();
        assert_eq!(app.filtered, [1, 0]);
        app.status_filter = Filter::Running;
        app.filter();
        assert_eq!(app.filtered, [0]);
        app.status_filter = Filter::Pinned;
        app.filter();
        assert_eq!(app.filtered, [1]);
        app.query = "Task-1".into();
        app.filter();
        assert!(app.filtered.is_empty());
        app.query.clear();
        app.apply_sample(sample(18));
        assert!(app.pins.is_empty());
        assert!(app.filtered.is_empty());
    }

    #[test]
    fn process_sort_search_and_reuse() {
        let mut app = App::default();
        let rows = (1..=2000)
            .map(|pid| ltm_core::Process {
                pid,
                start: 17,
                name: format!("Task-{pid}"),
                state: 'S',
                threads: 1,
                rss: Some(u64::from(pid)),
                uid: None,
                cpu: None,
                disk_bytes_per_second: None,
            })
            .collect();
        app.apply_sample(SystemSnapshot {
            processes: Some(rows),
            ..Default::default()
        });
        app.selection = Some((2000, 17));
        app.sort = 3;
        app.filter();
        assert_eq!(app.filtered[0], 1999);
        app.query = "TASK-2000".into();
        app.filter();
        assert_eq!(app.filtered, [1999]);
        assert_eq!(app.selection, Some((2000, 17)));
        app.snapshot.processes.as_mut().unwrap()[1999].start = 18;
        app.filter();
        assert_eq!(app.selection, None);
    }
}
