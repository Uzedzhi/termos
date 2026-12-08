use std::collections::VecDeque;
use std::fs;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    pub state: char,
    pub mem_mb: f64,
    pub threads: u32,
}

#[derive(Debug, Clone)]
pub struct PortEntry {
    pub proto: String,
    pub port: u16,
    pub bind_addr: String,
    pub process: String,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetKind {
    Wifi,
    Ethernet,
    Offline,
}

#[derive(Debug, Clone)]
pub struct SysTelemetry {
    pub hostname: String,
    pub kernel: String,
    pub uptime_secs: u64,
    pub load_avg: (f64, f64, f64),
    pub cpu_total_pct: u16,
    pub cpu_cores_pct: Vec<u16>,
    pub cpu_history: VecDeque<u64>,
    pub mem_history: VecDeque<u64>,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub mem_cached_mb: u64,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub net_kind: NetKind,
    pub processes: Vec<ProcEntry>,
    pub ports: Vec<PortEntry>,
    prev_cpu: Vec<(u64, u64)>,
    refresh_counter: u64,
}

impl SysTelemetry {
    pub fn new() -> Self {
        let mut s = Self {
            hostname: read_hostname(),
            kernel: read_kernel(),
            uptime_secs: 0,
            load_avg: (0.0, 0.0, 0.0),
            cpu_total_pct: 12,
            cpu_cores_pct: vec![12, 8],
            cpu_history: VecDeque::from(vec![8, 11, 9, 14, 12, 10, 15, 13, 11, 12, 16, 14]),
            mem_history: VecDeque::from(vec![12, 12, 13, 13, 13, 14, 13, 13, 13, 14, 13, 13]),
            mem_used_mb: 0,
            mem_total_mb: 0,
            mem_cached_mb: 0,
            swap_used_mb: 0,
            swap_total_mb: 0,
            disk_used_gb: 0.0,
            disk_total_gb: 0.0,
            battery_pct: None,
            battery_charging: false,
            net_kind: NetKind::Offline,
            processes: Vec::new(),
            ports: Vec::new(),
            prev_cpu: Vec::new(),
            refresh_counter: 0,
        };
        s.refresh(false);
        s
    }

    pub fn refresh(&mut self, include_monitor: bool) {
        self.uptime_secs = read_uptime();
        self.load_avg = read_loadavg();
        self.sample_cpu();
        self.sample_mem();
        if include_monitor {
            self.processes = read_top_processes(36);
        }
        let slow_tick = self.refresh_counter.is_multiple_of(8);
        if slow_tick {
            let (bat, chg) = read_battery_status();
            self.battery_pct = bat;
            self.battery_charging = chg;
            self.net_kind = read_network_kind();
        }
        if include_monitor && (slow_tick || self.disk_total_gb <= 0.01) {
            let (used, total) = read_root_disk_gb();
            self.disk_used_gb = used;
            self.disk_total_gb = total;
            self.ports = read_listening_ports();
        }
        self.refresh_counter = self.refresh_counter.wrapping_add(1);
    }

    pub fn uptime_formatted(&self) -> String {
        let h = self.uptime_secs / 3600;
        let m = (self.uptime_secs % 3600) / 60;
        let s = self.uptime_secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }

    pub fn mem_pct(&self) -> u16 {
        if self.mem_total_mb == 0 {
            return 0;
        }
        (self.mem_used_mb.saturating_mul(100) / self.mem_total_mb).min(100) as u16
    }

    pub fn disk_pct(&self) -> u16 {
        if self.disk_total_gb <= 0.01 {
            return 0;
        }
        ((self.disk_used_gb / self.disk_total_gb) * 100.0).clamp(0.0, 100.0) as u16
    }

    pub fn process_starttime(pid: u32) -> Option<u64> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        parse_proc_stat_starttime(&stat)
    }

    pub fn kill_pid(pid: u32, expected_starttime: u64) -> Result<String, String> {
        if pid <= 1 || pid == std::process::id() || pid > i32::MAX as u32 {
            return Err(format!("Refusing to signal protected/self PID {pid}"));
        }
        #[cfg(unix)]
        {
            let status_raw = fs::read_to_string(format!("/proc/{pid}/status"))
                .map_err(|_| format!("Process {pid} no longer exists or is unreadable"))?;
            let my_uid = crate::config::current_uid();
            match parse_proc_status_uids(&status_raw) {
                Some((ruid, euid)) if ruid == my_uid && euid == my_uid => {}
                _ => return Err(format!("Refusing to signal PID {pid} owned by another user")),
            }
            if Self::process_starttime(pid) != Some(expected_starttime) {
                return Err(format!("Refusing to signal recycled PID {pid}"));
            }
        }
        let kill_bin = if std::path::Path::new("/bin/kill").is_file() { "/bin/kill" } else { "/usr/bin/kill" };
        let out = Command::new(kill_bin)
            .args(["-TERM", &pid.to_string()])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(format!("Sent SIGTERM to PID {pid}"))
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("Failed to stop PID {pid}")
            } else {
                err
            })
        }
    }

    fn sample_cpu(&mut self) {
        let Ok(raw) = fs::read_to_string("/proc/stat") else {
            return;
        };
        let mut current = Vec::new();
        for line in raw.lines() {
            if !line.starts_with("cpu") {
                break;
            }
            let nums: Vec<u64> = line
                .split_whitespace()
                .skip(1)
                .filter_map(|v| v.parse::<u64>().ok())
                .collect();
            if nums.len() >= 4 {
                let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
                let total: u64 = nums.iter().copied().fold(0u64, u64::saturating_add);
                current.push((idle, total));
            }
        }

        if self.prev_cpu.len() == current.len() && !current.is_empty() {
            let mut pcts = Vec::with_capacity(current.len());
            for (prev, curr) in self.prev_cpu.iter().zip(current.iter()) {
                let d_idle = curr.0.saturating_sub(prev.0);
                let d_total = curr.1.saturating_sub(prev.1);
                let pct = d_total
                    .saturating_sub(d_idle)
                    .saturating_mul(100)
                    .checked_div(d_total)
                    .unwrap_or(0)
                    .min(100) as u16;
                pcts.push(pct);
            }
            self.cpu_total_pct = pcts[0];
            self.cpu_cores_pct = pcts[1..].to_vec();
            self.cpu_history.push_back(self.cpu_total_pct as u64);
            while self.cpu_history.len() > 60 {
                self.cpu_history.pop_front();
            }
        } else if current.len() > 1 {
            self.cpu_cores_pct = vec![self.cpu_total_pct; current.len() - 1];
        }
        self.prev_cpu = current;
    }

    fn sample_mem(&mut self) {
        let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
            return;
        };
        let mut total = 0u64;
        let mut avail: Option<u64> = None;
        let mut mem_free = 0u64;
        let mut buffers = 0u64;
        let mut cached = 0u64;
        let mut swap_total = 0u64;
        let mut swap_free = 0u64;

        for line in raw.lines() {
            let mut parts = line.split_whitespace();
            let Some(key) = parts.next() else { continue };
            let val = parts
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            match key {
                "MemTotal:" => total = val,
                "MemAvailable:" => avail = Some(val),
                "MemFree:" => mem_free = val,
                "Buffers:" => buffers = val,
                "Cached:" => cached = val,
                "SwapTotal:" => swap_total = val,
                "SwapFree:" => swap_free = val,
                _ => {}
            }
        }

        let effective_avail = avail.unwrap_or_else(|| {
            mem_free
                .saturating_add(buffers)
                .saturating_add(cached)
                .min(total)
        });
        self.mem_total_mb = total / 1024;
        self.mem_used_mb = total.saturating_sub(effective_avail) / 1024;
        self.mem_cached_mb = cached / 1024;
        self.swap_total_mb = swap_total / 1024;
        self.swap_used_mb = swap_total.saturating_sub(swap_free) / 1024;

        let pct = self.mem_pct() as u64;
        self.mem_history.push_back(pct);
        while self.mem_history.len() > 60 {
            self.mem_history.pop_front();
        }
    }
}

fn resolve_sys_bin(candidates: &[&str]) -> Option<&'static str> {
    for &c in candidates {
        if std::path::Path::new(c).is_file() {
            return Some(match c {
                "/bin/df" => "/bin/df",
                "/usr/bin/df" => "/usr/bin/df",
                "/usr/bin/ss" => "/usr/bin/ss",
                "/bin/ss" => "/bin/ss",
                "/sbin/ss" => "/sbin/ss",
                "/usr/sbin/ss" => "/usr/sbin/ss",
                _ => continue,
            });
        }
    }
    None
}

fn parse_df_pk_line(line: &str) -> Option<(f64, f64)> {
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 6 {
        return None;
    }
    // POSIX `df -Pk`: Filesystem 1024-blocks Used Available Capacity Mounted-on
    let n = cols.len();
    let total_kb = cols[n - 5].parse::<f64>().ok()?;
    let used_kb = cols[n - 4].parse::<f64>().ok()?;
    Some((used_kb / 1_048_576.0, total_kb / 1_048_576.0))
}

fn read_root_disk_gb() -> (f64, f64) {
    let Some(df_bin) = resolve_sys_bin(&["/bin/df", "/usr/bin/df"]) else {
        return (0.0, 0.0);
    };
    let Ok(out) = Command::new(df_bin).args(["-Pk", "/"]).output() else {
        return (0.0, 0.0);
    };
    if !out.status.success() {
        return (0.0, 0.0);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .nth(1)
        .and_then(parse_df_pk_line)
        .unwrap_or((0.0, 0.0))
}

fn read_listening_ports() -> Vec<PortEntry> {
    let Some(ss_bin) = resolve_sys_bin(&["/usr/bin/ss", "/bin/ss", "/usr/sbin/ss", "/sbin/ss"]) else {
        return Vec::new();
    };
    let Ok(out) = Command::new(ss_bin).args(["-tulpnH"]).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();

    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let proto = crate::notifications::sanitize_ipc_text(&cols[0].to_ascii_uppercase());
        let local = cols[4];
        let Some((addr, port_str)) = local.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let proc_col = line.find("users:(").map(|i| &line[i..]).unwrap_or("");
        let (process, pid) = parse_ss_process(proc_col);
        entries.push(PortEntry {
            proto,
            port,
            bind_addr: crate::notifications::sanitize_ipc_text(addr),
            process,
            pid,
        });
    }
    entries.sort_by(|a, b| (a.port, &a.proto, &a.bind_addr, a.pid).cmp(&(b.port, &b.proto, &b.bind_addr, b.pid)));
    entries.dedup_by(|a, b| a.port == b.port && a.proto == b.proto && a.bind_addr == b.bind_addr && a.pid == b.pid);
    entries
}

fn parse_ss_process(raw: &str) -> (String, Option<u32>) {
    // users:(("node",pid=1234,fd=21))
    let mut name = "system".to_string();
    let mut pid = None;
    if let Some(pid_marker) = raw.rfind("\",pid=") {
        let after_pid = &raw[pid_marker + 6..];
        let digits: String = after_pid.chars().take_while(|c| c.is_ascii_digit()).collect();
        let tail = &after_pid[digits.len()..];
        let valid_tail = if let Some(after_fd) = tail.strip_prefix(",fd=") {
            let fd_len = after_fd.chars().take_while(|c| c.is_ascii_digit()).count();
            fd_len > 0 && after_fd.as_bytes().get(fd_len) == Some(&b')')
        } else {
            tail.starts_with(')')
        };
        if !digits.is_empty() && valid_tail {
            pid = digits.parse::<u32>().ok();
        }
        let prefix = &raw[..pid_marker];
        if let Some(open_idx) = prefix.rfind("(\"") {
            let clean = crate::notifications::sanitize_ipc_text(&prefix[open_idx + 2..]);
            if !clean.is_empty() {
                name = clean;
            }
        }
    } else if let Some(open_q) = raw.find('"') {
        let after_open = &raw[open_q + 1..];
        if let Some(close_q) = after_open.find('"') {
            let clean = crate::notifications::sanitize_ipc_text(&after_open[..close_q]);
            if !clean.is_empty() {
                name = clean;
            }
        }
    }
    (name, pid)
}

fn read_hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| crate::notifications::sanitize_ipc_text(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "termos-host".to_string())
}

fn read_kernel() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| {
            crate::notifications::sanitize_ipc_text(
                s.trim().split('-').next().unwrap_or("linux"),
            )
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "linux".to_string())
}

fn read_uptime() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v as u64)
        .unwrap_or(0)
}

fn read_loadavg() -> (f64, f64, f64) {
    let Ok(raw) = fs::read_to_string("/proc/loadavg") else {
        return (0.0, 0.0, 0.0);
    };
    let nums: Vec<f64> = raw
        .split_whitespace()
        .take(3)
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if nums.len() == 3 {
        (nums[0], nums[1], nums[2])
    } else {
        (0.0, 0.0, 0.0)
    }
}

fn read_top_processes(limit: usize) -> Vec<ProcEntry> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut list = Vec::new();

    for entry in entries.flatten() {
        let fname = entry.file_name();
        let pid_str = fname.to_string_lossy();
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let status_path = entry.path().join("status");
        let Ok(raw) = fs::read_to_string(status_path) else {
            continue;
        };
        let mut name = String::new();
        let mut state = 'S';
        let mut rss_kb = 0u64;
        let mut threads = 1u32;

        for line in raw.lines() {
            if let Some(v) = line.strip_prefix("Name:") {
                name = crate::notifications::sanitize_ipc_text(v);
            } else if let Some(v) = line.strip_prefix("State:") {
                state = v.trim().chars().next().unwrap_or('S');
            } else if let Some(v) = line.strip_prefix("VmRSS:") {
                rss_kb = v
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<u64>().ok())
                    .unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("Threads:") {
                threads = v.trim().parse::<u32>().unwrap_or(1);
            }
        }

        if !name.is_empty() {
            list.push(ProcEntry {
                pid,
                name,
                state,
                mem_mb: rss_kb as f64 / 1024.0,
                threads,
            });
        }
    }

    list.sort_by(|a, b| {
        b.mem_mb
            .partial_cmp(&a.mem_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    list.truncate(limit);
    list
}

fn parse_proc_stat_starttime(stat: &str) -> Option<u64> {
    let after_comm = stat.rsplit_once(')')?.1;
    // Field 3 (state) is index 0 after ')'; field 22 (starttime) is index 19.
    after_comm.split_whitespace().nth(19)?.parse().ok()
}

fn parse_proc_status_uids(status: &str) -> Option<(u32, u32)> {
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            let mut parts = rest.split_whitespace();
            let ruid = parts.next()?.parse().ok()?;
            let euid = parts.next()?.parse().ok()?;
            return Some((ruid, euid));
        }
    }
    None
}


fn read_battery_status() -> (Option<u8>, bool) {
    let Ok(rd) = fs::read_dir("/sys/class/power_supply") else {
        return (None, false);
    };
    for entry in rd.flatten().take(16) {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        if let Ok(cap_s) = fs::read_to_string(dir.join("capacity")) {
            if let Ok(pct) = cap_s.trim().parse::<u8>() {
                let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
                let charging = matches!(status.trim(), "Charging" | "Full");
                return (Some(pct.min(100)), charging);
            }
        }
    }
    (None, false)
}

fn read_network_kind() -> NetKind {
    let Ok(rd) = fs::read_dir("/sys/class/net") else {
        return NetKind::Offline;
    };
    let mut has_eth = false;
    for entry in rd.flatten().take(32) {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" || name.starts_with("docker") || name.starts_with("veth") || name.starts_with("br-") {
            continue;
        }
        let dir = entry.path();
        let state = fs::read_to_string(dir.join("operstate")).unwrap_or_default();
        if state.trim() != "up" {
            continue;
        }
        if dir.join("wireless").is_dir() || name.starts_with("wl") {
            return NetKind::Wifi;
        }
        has_eth = true;
    }
    if has_eth {
        NetKind::Ethernet
    } else {
        NetKind::Offline
    }
}


pub fn read_audio_volume() -> Option<(u8, bool)> {
    // Try PipeWire wpctl first
    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        let muted = s.contains("MUTED");
        for tok in s.split_whitespace() {
            if let Ok(v) = tok.parse::<f32>() {
                return Some(((v * 100.0).round().clamp(0.0, 150.0) as u8, muted));
            }
        }
    }
    // Try PulseAudio pactl
    if let Ok(out) = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        for tok in s.split_whitespace() {
            if let Some(num) = tok.strip_suffix('%')
                && let Ok(pct) = num.parse::<u8>()
            {
                let muted = Command::new("pactl")
                    .args(["get-sink-mute", "@DEFAULT_SINK@"])
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).contains("yes"))
                    .unwrap_or(false);
                return Some((pct.min(150), muted));
            }
        }
    }
    None
}

pub fn adjust_audio_volume(delta_pct: i8) {
    if delta_pct == 0 {
        let _ = Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            .status()
            .or_else(|_| Command::new("pactl").args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).status());
        return;
    }
    let wp_arg = if delta_pct > 0 {
        format!("{}%+", delta_pct)
    } else {
        format!("{}%-", delta_pct.unsigned_abs())
    };
    let pa_arg = if delta_pct > 0 {
        format!("+{}%", delta_pct)
    } else {
        format!("-{}%", delta_pct.unsigned_abs())
    };
    let _ = Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &wp_arg])
        .status()
        .or_else(|_| Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", &pa_arg]).status());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ss_process_ignores_spoofed_pid_inside_name() {
        let (name, pid) = parse_ss_process(r#"users:(("x,pid=1234",pid=9876,fd=3))"#);
        assert_eq!(name, "x,pid=1234");
        assert_eq!(pid, Some(9876));
    }

    #[test]
    fn parse_ss_process_sanitizes_control_chars() {
        let (name, pid) = parse_ss_process("users:((\"app\x1b[31m\",pid=4242,fd=5))");
        assert_eq!(name, "app");
        assert_eq!(pid, Some(4242));
    }

    #[test]
    fn parse_ss_process_blocks_embedded_quote_spoofing() {
        let (name, pid) = parse_ss_process(r#"users:(("a",pid=4242,",pid=9999,fd=3))"#);
        assert_eq!(pid, Some(9999));
        assert!(name.contains("4242"));
    }

    #[test]
    fn parses_proc_stat_starttime_and_status_uids() {
        let stat = "1234 (my (weird) proc) S 1 1234 1234 0 -1 4194304 10 0 0 0 1 2 0 0 20 0 1 0 987654 12345 100";
        assert_eq!(parse_proc_stat_starttime(stat), Some(987654));
        let status = "Name:\tbash\nUid:\t1000\t1000\t1000\t1000\nGid:\t1000\n";
        assert_eq!(parse_proc_status_uids(status), Some((1000, 1000)));
        let (used, total) = parse_df_pk_line("my disk /dev/sda1 2097152 1048576 1048576 50% /").unwrap();
        assert!((used - 1.0).abs() < 0.001 && (total - 2.0).abs() < 0.001);
    }
}
