//! The `sample` operation: raw counters from `/proc` and `df`.
//!
//! One `cat` reads six files. Their output is concatenated, so each line is
//! classified by its shape, not its position:
//!
//! - `cpu  <n> <n> ...`            aggregate line of `/proc/stat`
//! - `MemTotal:  123 kB`           `/proc/meminfo` (at most 3 tokens)
//! - `0.1 0.2 0.3 1/234 5678`      `/proc/loadavg` (4th token contains `/`)
//! - `8 0 sda 1 2 3 ...`           `/proc/diskstats` (14+ numeric fields)
//! - `  eth0: 1 2 3 ... 16 fields` `/proc/net/dev` (16 numbers after the colon)
//! - `1234.56 7890.12`             `/proc/uptime` (exactly two decimals)
//!
//! Anything else is ignored. Rates are not computed here.
use crate::{next_token, run_command};
use ossiframe_core::{CancelToken, ExecError, Executor};
use serde::Serialize;
use std::collections::HashSet;
pub const MAX_DISKS: usize = 64;
pub const MAX_INTERFACES: usize = 64;
pub const MAX_FILESYSTEMS: usize = 64;
/// Longer lines are ignored.
const MAX_LINE: usize = 1024;
const MAX_LINES: usize = 20_000;
const PROC_FILES: [&str; 6] = [
    "/proc/stat",
    "/proc/meminfo",
    "/proc/loadavg",
    "/proc/diskstats",
    "/proc/net/dev",
    "/proc/uptime",
];
/// GNU coreutils `df`: portable output, bytes, no pseudo or image filesystems.
const DF_ARGS: [&str; 12] = [
    "-P", "-B1", "-x", "tmpfs", "-x", "devtmpfs", "-x", "squashfs", "-x", "overlay", "-x",
    "efivarfs",
];
/// Aggregate CPU time in jiffies since boot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuJiffies {
    pub user: u64,
    pub nice: u64,
    pub system: u64,
    pub idle: u64,
    pub iowait: u64,
    pub irq: u64,
    pub softirq: u64,
    pub steal: u64,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total_kb: u64,
    pub available_kb: u64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}
/// Cumulative sectors (512 bytes each) of one whole block device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCounters {
    pub name: String,
    pub sectors_read: u64,
    pub sectors_written: u64,
}
/// Cumulative bytes of one network interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetCounters {
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Filesystem {
    pub source: String,
    pub mount: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub observed_at: String,
    pub cpu: CpuJiffies,
    pub memory: Memory,
    pub load: Load,
    pub uptime_seconds: f64,
    pub disks: Vec<DiskCounters>,
    pub interfaces: Vec<NetCounters>,
    pub filesystems: Vec<Filesystem>,
    pub limitations: Vec<String>,
}
/// Everything the single `cat` provides.
#[derive(Debug, Default, PartialEq)]
pub struct ProcData {
    pub cpu: Option<CpuJiffies>,
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub swap_total_kb: Option<u64>,
    pub swap_free_kb: Option<u64>,
    pub load: Option<Load>,
    pub uptime_seconds: Option<f64>,
    pub disks: Vec<DiskCounters>,
    pub interfaces: Vec<NetCounters>,
}
fn nums(s: &str) -> Option<Vec<u64>> {
    s.split_whitespace().map(|t| t.parse().ok()).collect()
}
fn finite(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}
/// Whole block devices only: `sd[a-z]+`, `vd[a-z]+`, `xvd[a-z]+`,
/// `nvme<N>n<M>`, `mmcblk<N>`. Partitions (`sda1`, `nvme0n1p1`, `mmcblk0p1`),
/// `loop*`, `ram*`, `zram*`, `dm-*` and `md*` do not match. Device-mapper and
/// md devices are skipped on purpose: they sit on top of devices that are
/// already counted, so including them would double count the traffic.
pub fn is_whole_disk(name: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let letters = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase());
    for prefix in ["xvd", "sd", "vd"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return letters(rest);
        }
    }
    if let Some(rest) = name.strip_prefix("nvme") {
        return match rest.split_once('n') {
            Some((a, b)) => digits(a) && digits(b),
            None => false,
        };
    }
    if let Some(rest) = name.strip_prefix("mmcblk") {
        return digits(rest);
    }
    false
}
fn plausible_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'@' | b':'))
}
/// Parses the concatenated `/proc` output. Malformed lines are ignored; the
/// first occurrence of each single-valued item wins.
pub fn parse_proc(text: &str) -> ProcData {
    let mut d = ProcData::default();
    let mut disk_seen = HashSet::new();
    let mut net_seen = HashSet::new();
    for line in text.lines().take(MAX_LINES) {
        if line.len() > MAX_LINE {
            continue;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // /proc/stat aggregate line. `cpu0` and friends are not matched.
        if let Some(rest) = line.strip_prefix("cpu ") {
            if d.cpu.is_none()
                && let Some(v) = nums(rest)
                && v.len() >= 4
            {
                let g = |i: usize| v.get(i).copied().unwrap_or(0);
                d.cpu = Some(CpuJiffies {
                    user: g(0),
                    nice: g(1),
                    system: g(2),
                    idle: g(3),
                    iowait: g(4),
                    irq: g(5),
                    softirq: g(6),
                    steal: g(7),
                });
            }
            continue;
        }
        // Interface lines: "name: <16 numbers>". Checked before meminfo, whose
        // lines have at most 3 tokens after the colon.
        if let Some((name, rest)) = line.split_once(':') {
            let name = name.trim();
            if let Some(v) = nums(rest)
                && v.len() >= 16
            {
                if name != "lo" && plausible_name(name) && net_seen.insert(name.to_owned()) {
                    d.interfaces.push(NetCounters {
                        name: name.to_owned(),
                        rx_bytes: v[0],
                        tx_bytes: v[8],
                    });
                }
                continue;
            }
            let mut t = rest.split_whitespace();
            let value = t.next().and_then(|x| x.parse::<u64>().ok());
            if let Some(value) = value
                && t.next().is_none_or(|u| u == "kB")
                && t.next().is_none()
            {
                match name {
                    "MemTotal" => d.mem_total_kb.get_or_insert(value),
                    "MemAvailable" => d.mem_available_kb.get_or_insert(value),
                    "SwapTotal" => d.swap_total_kb.get_or_insert(value),
                    "SwapFree" => d.swap_free_kb.get_or_insert(value),
                    _ => continue,
                };
            }
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        // /proc/loadavg
        if toks.len() == 5 && toks[3].contains('/') {
            if d.load.is_none()
                && let (Some(a), Some(b), Some(c)) =
                    (finite(toks[0]), finite(toks[1]), finite(toks[2]))
            {
                d.load = Some(Load {
                    one: a,
                    five: b,
                    fifteen: c,
                });
            }
            continue;
        }
        // /proc/uptime
        if toks.len() == 2 {
            if d.uptime_seconds.is_none()
                && let (Some(up), Some(_idle)) = (finite(toks[0]), finite(toks[1]))
            {
                d.uptime_seconds = Some(up);
            }
            continue;
        }
        // /proc/diskstats: major minor name + at least 11 counters
        if toks.len() >= 14
            && toks[0].bytes().all(|b| b.is_ascii_digit())
            && toks[1].bytes().all(|b| b.is_ascii_digit())
        {
            let name = toks[2];
            if is_whole_disk(name)
                && let Some(v) = nums(&toks[3..].join(" "))
                && disk_seen.insert(name.to_owned())
            {
                // v: reads, reads merged, sectors read, ms, writes, writes merged, sectors written
                d.disks.push(DiskCounters {
                    name: name.to_owned(),
                    sectors_read: v[2],
                    sectors_written: v[6],
                });
            }
        }
    }
    d.disks.truncate(MAX_DISKS);
    d.interfaces.truncate(MAX_INTERFACES);
    d
}
/// Parses `df -P -B1`. One entry per source device: when the same device is
/// mounted more than once (bind mounts, btrfs subvolumes) the shortest mount
/// path is kept. Returns the list and whether it was cut at the cap.
pub fn parse_df(text: &str) -> (Vec<Filesystem>, bool) {
    let mut out: Vec<Filesystem> = Vec::new();
    for line in text.lines().take(MAX_LINES) {
        if line.len() > MAX_LINE {
            continue;
        }
        let Some((source, rest)) = next_token(line) else {
            continue;
        };
        let mut rest = rest;
        let mut n = [0u64; 3];
        let mut ok = true;
        for slot in n.iter_mut() {
            match next_token(rest).and_then(|(t, r)| t.parse::<u64>().ok().map(|v| (v, r))) {
                Some((v, r)) => {
                    *slot = v;
                    rest = r;
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
        // Capacity column, e.g. "42%" or "-".
        let Some((cap, mount)) = next_token(rest) else {
            continue;
        };
        let mount = mount.trim();
        if !ok || !(cap.ends_with('%') || cap == "-") || !mount.starts_with('/') {
            continue; // header, wrapped or garbage line
        }
        let fs = Filesystem {
            source: source.to_owned(),
            mount: mount.to_owned(),
            total_bytes: n[0],
            used_bytes: n[1],
            available_bytes: n[2],
        };
        match out.iter_mut().find(|f| f.source == fs.source) {
            Some(existing) => {
                if (fs.mount.len(), &fs.mount) < (existing.mount.len(), &existing.mount) {
                    *existing = fs;
                }
            }
            None => out.push(fs),
        }
    }
    let truncated = out.len() > MAX_FILESYSTEMS;
    out.truncate(MAX_FILESYSTEMS);
    (out, truncated)
}
/// Builds the result from the two command outputs. `df` is `Err(reason)` when
/// it could not be read.
pub fn assemble(
    observed_at: String,
    proc_text: &str,
    df: Result<&str, String>,
) -> Result<Sample, String> {
    let p = parse_proc(proc_text);
    let (Some(cpu), Some(total), Some(avail), Some(load), Some(up)) = (
        p.cpu,
        p.mem_total_kb,
        p.mem_available_kb,
        p.load,
        p.uptime_seconds,
    ) else {
        return Err("the /proc output was not in the expected format".to_owned());
    };
    let mut limitations = Vec::new();
    let filesystems = match df {
        Ok(text) => {
            let (fs, truncated) = parse_df(text);
            if truncated {
                limitations.push(format!("Only {MAX_FILESYSTEMS} filesystems are listed."));
            }
            fs
        }
        Err(reason) => {
            limitations.push(format!("Filesystem usage is unavailable: {reason}"));
            Vec::new()
        }
    };
    Ok(Sample {
        observed_at,
        cpu,
        memory: Memory {
            total_kb: total,
            available_kb: avail,
            swap_total_kb: p.swap_total_kb.unwrap_or(0),
            swap_free_kb: p.swap_free_kb.unwrap_or(0),
        },
        load,
        uptime_seconds: up,
        disks: p.disks,
        interfaces: p.interfaces,
        filesystems,
        limitations,
    })
}
pub async fn collect(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
) -> Result<Sample, ossiframe_core::OperationError> {
    use ossiframe_core::OperationError;
    let proc = run_command(exec, cancel, "cat", &PROC_FILES).await?;
    if !proc.exit.success() || proc.truncated {
        return Err(OperationError::Failed(
            "could not read the /proc counters".to_owned(),
        ));
    }
    // A df failure (timeout, odd mounts) must not hide the other metrics.
    let df = match run_command(exec, cancel, "df", &DF_ARGS).await {
        Ok(r) if r.exit.success() || !r.stdout.is_empty() => Ok(r.stdout),
        Ok(_) => Err("df failed".to_owned()),
        Err(ExecError::Timeout) => Err("df timed out".to_owned()),
        Err(ExecError::Channel(_)) => Err("df could not run".to_owned()),
        Err(e) => return Err(e.into()),
    };
    assemble(
        observed_at,
        &proc.stdout,
        df.as_deref().map_err(String::clone),
    )
    .map_err(OperationError::Failed)
}
#[cfg(test)]
mod tests {
    use super::*;
    const STAT: &str = "cpu  4705 150 1120 16250 520 0 30 12 0 0\ncpu0 2000 70 500 8000 200 0 20 6 0 0\nintr 123456 0 1\nctxt 999\nbtime 1700000000\nprocesses 4242\n";
    const MEM: &str = "MemTotal:        8000000 kB\nMemFree:          100000 kB\nMemAvailable:    5000000 kB\nSwapTotal:       2097148 kB\nSwapFree:        2000000 kB\nHugePages_Total:       0\n";
    const LOAD: &str = "0.52 0.34 0.20 2/312 9876\n";
    const DISK: &str = "   7       0 loop0 10 0 20 5 0 0 0 0 0 4 5 0 0 0 0 0 0\n 259       0 nvme0n1 100 0 2000 50 200 0 4000 80 0 90 130 0 0 0 0 0 0\n 259       1 nvme0n1p1 90 0 1800 40 190 0 3900 70 0 80 110 0 0 0 0 0 0\n   8       0 sda 10 0 100 5 20 0 300 8 0 9 13 0 0 0 0 0 0\n   8       1 sda1 5 0 50 2 10 0 150 4 0 4 6 0 0 0 0 0 0\n 252       0 dm-0 7 0 70 3 6 0 60 2 0 3 5 0 0 0 0 0 0\n   9       0 md0 7 0 70 3 6 0 60 2 0 3 5 0 0 0 0 0 0\n 179       0 mmcblk0 4 0 40 3 6 0 60 2 0 3 5 0 0 0 0 0 0\n 179       1 mmcblk0p1 4 0 40 3 6 0 60 2 0 3 5 0 0 0 0 0 0\n 253       0 vda 4 0 40 3 6 0 60 2 0 3 5 0 0 0 0 0 0\n   8       0 sda 1 0 1 1 1 0 1 1 0 1 1 0 0 0 0 0 0\n";
    const NET: &str = "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n    lo: 1000 10 0 0 0 0 0 0 1000 10 0 0 0 0 0 0\n  eth0: 5000000 400 0 0 0 0 0 0 7000000 300 0 0 0 0 0 0\neth1:123456789012 1 0 0 0 0 0 0 42 1 0 0 0 0 0 0\n  eth0: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0\n";
    const UP: &str = "12345.67 45678.90\n";
    fn all() -> String {
        [STAT, MEM, LOAD, DISK, NET, UP].concat()
    }
    #[test]
    fn parses_every_proc_file_from_one_concatenation() {
        let d = parse_proc(&all());
        let c = d.cpu.unwrap();
        assert_eq!((c.user, c.nice, c.system, c.idle), (4705, 150, 1120, 16250));
        assert_eq!((c.iowait, c.irq, c.softirq, c.steal), (520, 0, 30, 12));
        assert_eq!(d.mem_total_kb, Some(8_000_000));
        assert_eq!(d.mem_available_kb, Some(5_000_000));
        assert_eq!(d.swap_total_kb, Some(2_097_148));
        assert_eq!(d.swap_free_kb, Some(2_000_000));
        assert_eq!(
            d.load,
            Some(Load {
                one: 0.52,
                five: 0.34,
                fifteen: 0.20
            })
        );
        assert_eq!(d.uptime_seconds, Some(12345.67));
    }
    #[test]
    fn keeps_only_whole_disks_and_dedupes() {
        let d = parse_proc(DISK);
        let names: Vec<_> = d.disks.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["nvme0n1", "sda", "mmcblk0", "vda"]);
        let nvme = &d.disks[0];
        assert_eq!((nvme.sectors_read, nvme.sectors_written), (2000, 4000));
        // first `sda` wins over the later duplicate
        assert_eq!(d.disks[1].sectors_read, 100);
    }
    #[test]
    fn disk_name_matching() {
        for ok in [
            "sda", "sdab", "vdb", "xvda", "nvme0n1", "nvme12n3", "mmcblk0",
        ] {
            assert!(is_whole_disk(ok), "{ok}");
        }
        for bad in [
            "sda1",
            "nvme0n1p1",
            "mmcblk0p1",
            "loop0",
            "ram0",
            "zram0",
            "dm-0",
            "md0",
            "sd",
            "nvme0",
            "nvme0n",
            "mmcblk",
            "sdA",
            "",
            "sr0",
            "hda",
        ] {
            assert!(!is_whole_disk(bad), "{bad}");
        }
    }
    #[test]
    fn interfaces_skip_loopback_and_dedupe_and_split_glued_counters() {
        let d = parse_proc(NET);
        let names: Vec<_> = d.interfaces.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["eth0", "eth1"]);
        assert_eq!(
            (d.interfaces[0].rx_bytes, d.interfaces[0].tx_bytes),
            (5_000_000, 7_000_000)
        );
        assert_eq!(d.interfaces[1].rx_bytes, 123_456_789_012);
    }
    #[test]
    fn garbage_is_ignored() {
        let d = parse_proc(
            "\u{0}\u{1}garbage\n::\ncpu abc\ncpu  1 2\nMemTotal: x kB\nMemTotal: 5 MB\n a: 1 2\n1 2 3\n8 0 sda x\n",
        );
        assert_eq!(d, ProcData::default());
        let huge = format!("MemTotal: {} kB\n", "9".repeat(2000));
        assert_eq!(parse_proc(&huge), ProcData::default());
        assert!(assemble(String::new(), "junk", Ok("")).is_err());
    }
    #[test]
    fn caps_disks_and_interfaces() {
        let mut t = String::new();
        for i in 0..100 {
            t += &format!(
                "8 0 sd{} 1 0 1 1 1 0 1 1 0 1 1\n",
                ["a", "b"][0].to_owned() + &"a".repeat(i)
            );
            t += &format!("eth{i}: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0\n");
        }
        let d = parse_proc(&t);
        assert_eq!(d.disks.len(), MAX_DISKS);
        assert_eq!(d.interfaces.len(), MAX_INTERFACES);
    }
    const DF: &str = "Filesystem     1-blocks        Used   Available Capacity Mounted on\n/dev/sda1   100000000000 40000000000 60000000000      40% /\n/dev/sda1   100000000000 40000000000 60000000000      40% /var/lib/docker/btrfs\n/dev/sdb1     5000000000     1000000     4999000000       1% /mnt/my data\n/dev/sdb1     5000000000     1000000     4999000000       1% /srv/bind\n/dev/vdc      1000 10 990 1% /mnt/b\n/dev/vdc      1000 10 990 1% /mnt/a\nweird line\n/dev/x 1 2 notnum 3% /x\n";
    #[test]
    fn df_dedupes_by_device_keeping_shortest_mount() {
        let (fs, truncated) = parse_df(DF);
        assert!(!truncated);
        let got: Vec<_> = fs
            .iter()
            .map(|f| (f.source.as_str(), f.mount.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("/dev/sda1", "/"),
                ("/dev/sdb1", "/srv/bind"),
                ("/dev/vdc", "/mnt/a")
            ]
        );
        assert_eq!(fs[0].total_bytes, 100_000_000_000);
        assert_eq!(fs[0].available_bytes, 60_000_000_000);
    }
    #[test]
    fn df_mount_with_spaces_and_cap() {
        let (fs, _) = parse_df("/dev/sdb1 5 1 4 1% /mnt/my data\n");
        assert_eq!(fs[0].mount, "/mnt/my data");
        let mut t = String::new();
        for i in 0..100 {
            t += &format!("/dev/d{i} 10 1 9 10% /m{i}\n");
        }
        let (fs, truncated) = parse_df(&t);
        assert_eq!(fs.len(), MAX_FILESYSTEMS);
        assert!(truncated);
    }
    #[test]
    fn assemble_reports_df_failure_as_limitation() {
        let s = assemble("t".into(), &all(), Err("df timed out".into())).unwrap();
        assert!(s.filesystems.is_empty());
        assert_eq!(s.limitations.len(), 1);
        assert_eq!(s.disks.len(), 4);
        let s = assemble("t".into(), &all(), Ok(DF)).unwrap();
        assert_eq!(s.filesystems.len(), 3);
        assert_eq!(s.observed_at, "t");
    }
}
