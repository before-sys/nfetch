use std::fs::File;
use std::io::{self, Read, Write};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

// v3 math
#[derive(Clone, Copy, Debug)]
struct V3 {
    x: f32,
    y: f32,
    z: f32,
}

impl V3 {
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn scale(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
    fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: V3) -> V3 {
        V3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn norm(self) -> V3 {
        let l = self.len();
        if l < 1e-8 {
            V3::new(0.0, 0.0, 0.0)
        } else {
            self.scale(1.0 / l)
        }
    }
    fn rot_x(self, a: f32) -> V3 {
        let (s, c) = a.sin_cos();
        V3::new(self.x, self.y * c - self.z * s, self.y * s + self.z * c)
    }
    fn rot_y(self, a: f32) -> V3 {
        let (s, c) = a.sin_cos();
        V3::new(self.x * c + self.z * s, self.y, -self.x * s + self.z * c)
    }
    fn rot_z(self, a: f32) -> V3 {
        let (s, c) = a.sin_cos();
        V3::new(self.x * c - self.y * s, self.x * s + self.y * c, self.z)
    }
}

#[derive(Clone, Copy, Debug)]
struct Tri {
    n: V3,
    v: [V3; 3],
    color: u8, // 0 = cyan, 1 = blue
}

fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    let b = [buf[off], buf[off + 1], buf[off + 2], buf[off + 3]];
    f32::from_le_bytes(b)
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    let b = [buf[off], buf[off + 1], buf[off + 2], buf[off + 3]];
    u32::from_le_bytes(b)
}

fn model_bounds(tris: &[Tri]) -> (V3,V3) {
    let mut min = V3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = V3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for t in tris {
        for v in &t.v {
            min.x = min.x.min(v.x); min.y = min.y.min(v.y); min.z = min.z.min(v.z);
            max.x = max.x.max(v.x); max.y = max.y.max(v.y); max.z = max.z.max(v.z);
        }
    }
    (min,max)
}

fn auto_orient(tris: &mut [Tri]) {
    let (min,max) = model_bounds(tris);
    let sx = (max.x-min.x).abs();
    let sy = (max.y-min.y).abs();
    let sz = (max.z-min.z).abs();
    let pi2 = std::f32::consts::FRAC_PI_2;
    // A plate lying on the floor (thin in Y) stands up by 90 degrees around X.
    // A plate thin in X turns 90 degrees around Y to face the viewer.
    // A plate thin in Z already faces the viewer (XY plane).
    if sy < sx * 0.6 && sy < sz * 0.6 {
        for t in tris.iter_mut() {
            for v in t.v.iter_mut() { *v = v.rot_x(pi2); }
            t.n = t.n.rot_x(pi2);
        }
    } else if sx < sy * 0.6 && sx < sz * 0.6 {
        for t in tris.iter_mut() {
            for v in t.v.iter_mut() { *v = v.rot_y(pi2); }
            t.n = t.n.rot_y(pi2);
        }
    }
}

// embedded distro logos with brand colours
struct Logo {
    id: &'static str,
    aliases: &'static [&'static str],
    data: &'static [u8],
    palette: &'static [(u8, u8, u8)],
    twotone: bool,
}

static LOGOS: &[Logo] = &[
    Logo {
        id: "cachyos",
        aliases: &["cachy"],
        data: include_bytes!("../logos/cachy_os.stl"),
        palette: &[(0, 180, 216)],
        twotone: false,
    },
    Logo {
        id: "arch",
        aliases: &["archlinux", "manjaro", "endeavouros", "garuda"],
        data: include_bytes!("../logos/arch.stl"),
        palette: &[(23, 147, 209)],
        twotone: false,
    },
    Logo {
        id: "fedora",
        aliases: &[],
        data: include_bytes!("../logos/fedora.stl"),
        palette: &[(81, 162, 218)],
        twotone: false,
    },
    Logo {
        id: "kali",
        aliases: &[],
        data: include_bytes!("../logos/kali.stl"),
        palette: &[(54, 123, 240)],
        twotone: false,
    },
    Logo {
        id: "nixos",
        aliases: &["nix"],
        data: include_bytes!("../logos/nixos_logo.stl"),
        palette: &[(82, 119, 195), (126, 107, 210)],
        twotone: true,
    },
    Logo {
        id: "suse",
        aliases: &["opensuse", "sles", "suse_or_opensuse"],
        data: include_bytes!("../logos/suse_or_opensuse.stl"),
        palette: &[(115, 186, 37)],
        twotone: false,
    },
    Logo {
        id: "void",
        aliases: &[],
        data: include_bytes!("../logos/void.stl"),
        palette: &[(71, 128, 97)],
        twotone: false,
    },
];

fn find_logo_by_key(key: &str) -> Option<&'static Logo> {
    let key = key.to_lowercase();
    if key.is_empty() {
        return None;
    }
    for logo in LOGOS {
        if logo.id == key || logo.aliases.iter().any(|a| *a == key) {
            return Some(logo);
        }
    }
    for logo in LOGOS {
        if key.contains(logo.id) || logo.aliases.iter().any(|a| key.contains(a)) {
            return Some(logo);
        }
    }
    None
}

// parse /etc/os-release into key/value pairs
fn os_release_pairs() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(content) = read_to_string("/etc/os-release") else {
        return out;
    };
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
            out.push((k.trim().to_string(), v));
        }
    }
    out
}

// pick the logo for the current distro from /etc/os-release
fn detect_logo() -> &'static Logo {
    let pairs = os_release_pairs();
    let get = |k: &str| -> Option<String> {
        pairs
            .iter()
            .find(|(pk, _)| pk == k)
            .map(|(_, v)| v.clone())
    };
    // 1. exact ID
    if let Some(id) = get("ID") {
        if let Some(logo) = find_logo_by_key(&id) {
            return logo;
        }
    }
    // 2. ID_LIKE (parent distro, e.g. cachyos -> arch)
    if let Some(like) = get("ID_LIKE") {
        for token in like.split_whitespace() {
            if let Some(logo) = find_logo_by_key(token) {
                return logo;
            }
        }
    }
    // 3. names
    for key in ["NAME", "PRETTY_NAME", "VARIANT_ID"] {
        if let Some(v) = get(key) {
            if let Some(logo) = find_logo_by_key(&v) {
                return logo;
            }
        }
    }
    // fallback: generic Linux logo
    &LOGOS[1]
}

// stl loader
fn load_stl_from_bytes(buf: &[u8], twotone: bool) -> io::Result<Vec<Tri>> {
    if buf.len() < 84 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "stl too small"));
    }
    let n = read_u32_le(buf, 80) as usize;
    let expected = 84 + n * 50;
    if buf.len() < expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("stl size mismatch: expected {expected}, got {}", buf.len()),
        ));
    }
    let mut tris = Vec::with_capacity(n);
    for i in 0..n {
        let off = 84 + i * 50;
        let normal = V3::new(
            read_f32_le(buf, off),
            read_f32_le(buf, off + 4),
            read_f32_le(buf, off + 8),
        );
        let mut v = [V3::new(0.0, 0.0, 0.0); 3];
        for j in 0..3 {
            let vo = off + 12 + j * 12;
            v[j] = V3::new(
                read_f32_le(buf, vo),
                read_f32_le(buf, vo + 4),
                read_f32_le(buf, vo + 8),
            );
        }
        let nrm = v[1].sub(v[0]).cross(v[2].sub(v[0])).norm();
        let nrm = if nrm.len() < 1e-6 { normal.norm() } else { nrm };
        // two-tone sectors
        let cx = (v[0].x + v[1].x + v[2].x) / 3.0;
        let cy = (v[0].y + v[1].y + v[2].y) / 3.0;
        let ang = cy.atan2(cx); // -pi..pi
        let sector = ((ang + std::f32::consts::PI) / (std::f32::consts::PI / 3.0)).floor() as i32;
        let color = if twotone && sector.rem_euclid(2) == 0 { 0 } else { 1 };
        tris.push(Tri { n: nrm, v, color });
    }
    auto_orient(&mut tris);
    Ok(normalize_tris(tris))
}

fn load_stl(path: &str, twotone: bool) -> io::Result<Vec<Tri>> {
    let mut f = File::open(path)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    load_stl_from_bytes(&buf, twotone)
}

fn normalize_tris(tris: Vec<Tri>) -> Vec<Tri> {
    let mut min = V3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = V3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for t in &tris {
        for v in &t.v {
            min.x = min.x.min(v.x);
            min.y = min.y.min(v.y);
            min.z = min.z.min(v.z);
            max.x = max.x.max(v.x);
            max.y = max.y.max(v.y);
            max.z = max.z.max(v.z);
        }
    }
    let center = V3::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5, (min.z + max.z) * 0.5);
    let size = (max.x - min.x).max(max.y - min.y).max(max.z - min.z).max(1e-6);
    let mut out = Vec::with_capacity(tris.len());
    for t in &tris {
        let mut v = [V3::new(0.0, 0.0, 0.0); 3];
        for i in 0..3 {
            v[i] = t.v[i].sub(center).scale(2.0 / size);
        }
        let nrm = v[1].sub(v[0]).cross(v[2].sub(v[0])).norm();
        out.push(Tri { n: nrm, v, color: t.color });
    }
    out
}


// canvas
struct Canvas {
    w: usize,
    h: usize,
    z: Vec<f32>,
    c: Vec<char>,
    color: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            z: vec![f32::NEG_INFINITY; w * h],
            c: vec![' '; w * h],
            color: vec![0; w * h],
        }
    }
    fn clear(&mut self) {
        self.z.fill(f32::NEG_INFINITY);
        self.c.fill(' ');
        self.color.fill(0);
    }
    fn set(&mut self, x: i32, y: i32, z: f32, ch: char, color: u8) {
        if x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.w || y >= self.h {
            return;
        }
        let idx = y * self.w + x;
        if z > self.z[idx] {
            self.z[idx] = z;
            self.c[idx] = ch;
            self.color[idx] = color;
        }
    }
}

fn edge(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
}

fn shade_char(intensity: f32) -> char {
    // shade ramp
    const PALETTE: &[char] = &['.', ':', '-', '=', '+', '*', '#', '%', '@'];
    let i = (intensity.clamp(0.0, 1.0) * ((PALETTE.len() - 1) as f32)).round() as usize;
    PALETTE[i]
}

// raster with 2x2 supersampling for sharper, smoother edges
fn render(tris: &[Tri], angle: f32, w: usize, h: usize, axis: char, base_rx: f32, base_ry: f32, base_rz: f32) -> Canvas {
    const SS: usize = 2;
    let w2 = w * SS;
    let h2 = h * SS;
    let mut canvas = Canvas::new(w, h);
    let light = V3::new(-0.45, 0.35, 0.85).norm();
    let ambient = 0.22f32;

    // rotate + fit
    let mut rotated: Vec<[V3; 3]> = Vec::with_capacity(tris.len());
    let mut minx = f32::INFINITY;
    let mut maxx = f32::NEG_INFINITY;
    let mut miny = f32::INFINITY;
    let mut maxy = f32::NEG_INFINITY;
    for t in tris {
        let mut rv = [V3::new(0.0, 0.0, 0.0); 3];
        for i in 0..3 {
            let mut v = t.v[i].rot_x(base_rx).rot_y(base_ry).rot_z(base_rz);
            v = match axis {
                'x' | 'X' => v.rot_x(angle),
                _ => v.rot_y(angle), // default: spin y
            };
            rv[i] = v;
            minx = minx.min(rv[i].x);
            maxx = maxx.max(rv[i].x);
            miny = miny.min(rv[i].y);
            maxy = maxy.max(rv[i].y);
        }
        rotated.push(rv);
    }

    let spanx = (maxx - minx).max(1e-6);
    let spany = (maxy - miny).max(1e-6);
    // cell aspect ~1:2 (subcell keeps the same aspect ratio)
    let usable_w = (w2 as f32 - 2.0 * SS as f32).max(1.0);
    let usable_h = (h2 as f32 - 2.0 * SS as f32).max(1.0);
    let sx0 = usable_w / spanx;
    let sy0 = usable_h / spany;
    let scale = sx0.min(sy0 * 2.0);
    let sx = scale;
    let sy = scale * 0.5;

    let cx = (w2 as f32) * 0.5;
    let cy = (h2 as f32) * 0.5;
    let midx = (minx + maxx) * 0.5;
    let midy = (miny + maxy) * 0.5;

    let neg = f32::NEG_INFINITY;
    let mut zbuf = vec![neg; w2 * h2];
    let mut shade = vec![0f32; w2 * h2];
    let mut colbuf = vec![0u8; w2 * h2];

    for (ti, t) in tris.iter().enumerate() {
        let rv = rotated[ti];
        let n = rv[1].sub(rv[0]).cross(rv[2].sub(rv[0])).norm();
        let view = V3::new(0.0, 0.0, 1.0);
        let facing = n.dot(view);
        let mut intensity = ambient + (1.0 - ambient) * n.dot(light).max(0.0);
        if facing < 0.0 {
            intensity = ambient * 0.55 + (1.0 - ambient) * 0.20 * n.scale(-1.0).dot(light).max(0.0);
        }

        let mut p2 = [(0.0f32, 0.0f32); 3];
        let mut zvals = [0.0f32; 3];
        for i in 0..3 {
            p2[i] = (cx + (rv[i].x - midx) * sx, cy - (rv[i].y - midy) * sy);
            zvals[i] = rv[i].z;
        }

        let min_x = p2[0].0.min(p2[1].0).min(p2[2].0).floor() as i32;
        let max_x = p2[0].0.max(p2[1].0).max(p2[2].0).ceil() as i32;
        let min_y = p2[0].1.min(p2[1].1).min(p2[2].1).floor() as i32;
        let max_y = p2[0].1.max(p2[1].1).max(p2[2].1).ceil() as i32;
        let area = edge(p2[0], p2[1], p2[2]);
        if area.abs() < 1e-6 {
            continue;
        }
        let inv = 1.0 / area;
        for y in min_y.max(0)..=max_y.min((h2 as i32) - 1) {
            for x in min_x.max(0)..=max_x.min((w2 as i32) - 1) {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = edge(p2[1], p2[2], p);
                let w1 = edge(p2[2], p2[0], p);
                let w2e = edge(p2[0], p2[1], p);
                if (w0 >= 0.0 && w1 >= 0.0 && w2e >= 0.0 && area > 0.0)
                    || (w0 <= 0.0 && w1 <= 0.0 && w2e <= 0.0 && area < 0.0)
                {
                    let l0 = w0 * inv;
                    let l1 = w1 * inv;
                    let l2 = w2e * inv;
                    let z = l0 * zvals[0] + l1 * zvals[1] + l2 * zvals[2];
                    let idx = (y as usize) * w2 + x as usize;
                    if z > zbuf[idx] {
                        zbuf[idx] = z;
                        shade[idx] = intensity;
                        colbuf[idx] = t.color;
                    }
                }
            }
        }
    }

    // downsample 2x2 subcells into one character cell
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0f32;
            let mut count = 0usize;
            let mut best_z = neg;
            let mut best_col = 0u8;
            for dy in 0..SS {
                for dx in 0..SS {
                    let idx = (y * SS + dy) * w2 + (x * SS + dx);
                    if zbuf[idx] > neg {
                        sum += shade[idx];
                        count += 1;
                        if zbuf[idx] > best_z {
                            best_z = zbuf[idx];
                            best_col = colbuf[idx];
                        }
                    }
                }
            }
            if count > 0 {
                let avg = sum / count as f32;
                let out_idx = y * w + x;
                canvas.z[out_idx] = best_z;
                canvas.c[out_idx] = shade_char(avg);
                canvas.color[out_idx] = best_col;
            }
        }
    }
    canvas
}

// sysinfo
fn gather_info() -> Vec<String> {
    // use fastfetch if present
    if let Ok(out) = Command::new("fastfetch")
        .args(["--logo", "none", "--pipe", "false"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_string();
            let mut lines: Vec<String> = s.lines().map(|l| l.to_string()).collect();
            while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
                lines.pop();
            }
            if !lines.is_empty() {
                return lines;
            }
        }
    }
    gather_info_fallback()
}

fn gather_info_fallback() -> Vec<String> {
    // fallback
    let mut lines: Vec<String> = Vec::new();

    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let host = hostname().unwrap_or_else(|| "unknown".into());
    lines.push(format!("\x1b[1;36m{}@{}\x1b[0m", user, host));
    lines.push("-".repeat(user.len() + 1 + host.len()));

    if let Some(os) = os_pretty_name() {
        lines.push(kv("OS", &os));
    }
    if let Some(k) = kernel() {
        lines.push(kv("Kernel", &k));
    }
    if let Some(u) = uptime() {
        lines.push(kv("Uptime", &u));
    }
    if let Some(s) = shell() {
        lines.push(kv("Shell", &s));
    }
    if let Some(cpu) = cpu_model() {
        lines.push(kv("CPU", &cpu));
    }
    if let Some(mem) = memory() {
        lines.push(kv("Memory", &mem));
    }
    if let Some(d) = disk_root() {
        lines.push(kv("Disk (/)", &d));
    }
    if let Some(ip) = local_ip() {
        lines.push(kv("Local IP", &ip));
    }
    lines
}

fn kv(k: &str, v: &str) -> String {
    format!("\x1b[1;36m{}\x1b[0m: {}", k, v)
}

fn read_to_string(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn hostname() -> Option<String> {
    read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            Command::new("hostname")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
}

fn os_pretty_name() -> Option<String> {
    let content = read_to_string("/etc/os-release")?;
    for line in content.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            let v = v.trim().trim_matches('"').to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn kernel() -> Option<String> {
    read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| format!("Linux {}", s.trim()))
        .filter(|s| s.len() > 6)
}

fn uptime() -> Option<String> {
    let s = read_to_string("/proc/uptime")?;
    let secs: f64 = s.split_whitespace().next()?.parse().ok()?;
    let total = secs as u64;
    let days = total / 86400;
    let hours = (total % 86400) / 3600;
    let mins = (total % 3600) / 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{} day{}", days, if days == 1 { "" } else { "s" }));
    }
    if hours > 0 {
        parts.push(format!("{} hour{}", hours, if hours == 1 { "" } else { "s" }));
    }
    if mins > 0 || parts.is_empty() {
        parts.push(format!("{} min{}", mins, if mins == 1 { "" } else { "s" }));
    }
    Some(parts.join(", "))
}

fn shell() -> Option<String> {
    let sh = std::env::var("SHELL").ok()?;
    let name = sh.rsplit('/').next().unwrap_or(&sh);
    let ver = Command::new(&sh)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|out| {
            // first number = version
            let first = out.lines().next()?.to_string();
            let v = first
                .split_whitespace()
                .find(|t| t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))?
                .trim_matches(|c: char| !c.is_ascii_digit() && c != '.')
                .to_string();
            if v.is_empty() { None } else { Some(v) }
        });
    Some(match ver {
        Some(v) => format!("{} {}", name, v),
        None => name.to_string(),
    })
}

fn cpu_model() -> Option<String> {
    let content = read_to_string("/proc/cpuinfo")?;
    let mut model = None;
    let mut cores = 0usize;
    for line in content.lines() {
        if line.to_lowercase().starts_with("model name") {
            cores += 1;
            if model.is_none() {
                model = line.split(':').nth(1).map(|s| s.trim().to_string());
            }
        }
    }
    let model = model?;
    // collapse spaces
    let model = model.split_whitespace().collect::<Vec<_>>().join(" ");
    if cores > 0 {
        Some(format!("{} ({})", model, cores))
    } else {
        Some(model)
    }
}

fn mem_kb(line: &str) -> Option<u64> {
    line.split_whitespace().nth(1)?.parse().ok()
}

fn memory() -> Option<String> {
    let content = read_to_string("/proc/meminfo")?;
    let mut total: Option<u64> = None;
    let mut avail: Option<u64> = None;
    for line in content.lines() {
        if line.starts_with("MemTotal:") {
            total = mem_kb(line);
        } else if line.starts_with("MemAvailable:") {
            avail = mem_kb(line);
        }
    }
    let total = total?;
    let avail = avail.unwrap_or(0);
    let used = total.saturating_sub(avail);
    let pct = if total > 0 { (used as f64 / total as f64 * 100.0).round() as u64 } else { 0 };
    Some(format!("{} / {} ({}%)", fmt_gib(used), fmt_gib(total), pct))
}

fn fmt_gib(kb: u64) -> String {
    let gib = kb as f64 / 1024.0 / 1024.0;
    format!("{:.2} GiB", gib)
}

fn disk_root() -> Option<String> {
    let out = Command::new("df").args(["-kP", "/"]).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    let line = s.lines().nth(1)?;
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 6 { return None; }
    let total: u64 = parts[1].parse().ok()?;
    let used: u64 = parts[2].parse().ok()?;
    let pct = parts[4].to_string();
    let fs = parts.get(0).unwrap_or(&"").to_string();
    // fs type
    let fstype = Command::new("findmnt").args(["-n", "-o", "FSTYPE", "/"]).output().ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let mut base = format!("{} / {} ({})", fmt_gib(used), fmt_gib(total), pct);
    if let Some(t) = fstype { base.push_str(&format!(" - {}", t)); }
    let _ = fs;
    Some(base)
}

fn local_ip() -> Option<String> {
    let out = Command::new("ip").args(["-4", "-o", "addr", "show", "scope", "global"]).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    for line in s.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        // skip loopback
        if let (Some(ifname), Some(addr_idx)) = (parts.get(1), parts.iter().position(|&p| p == "inet")) {
            if let Some(addr) = parts.get(addr_idx + 1) {
                if !addr.starts_with("127.") {
                    return Some(format!("{} ({})", addr, ifname));
                }
            }
        }
    }
    None
}

// signals
use std::sync::atomic::{AtomicBool, Ordering};
static RUNNING: AtomicBool = AtomicBool::new(true);

extern "C" fn handle_sigint(_: i32) {
    RUNNING.store(false, Ordering::Relaxed);
}

fn install_sigint() {
    unsafe {
        // catch sigint/sigterm
        #[repr(C)]
        struct SigAction {
            sa_handler: usize,
            sa_mask: [u64; 16],
            sa_flags: i32,
            sa_restorer: usize,
        }
        extern "C" {
            fn sigaction(signum: i32, act: *const SigAction, oldact: *mut SigAction) -> i32;
        }
        let mut act: SigAction = std::mem::zeroed();
        act.sa_handler = handle_sigint as *const () as usize;
        act.sa_flags = 0;
        // 1 = SIGHUP, 2 = SIGINT, 15 = SIGTERM
        sigaction(1, &act, std::ptr::null_mut());
        sigaction(2, &act, std::ptr::null_mut());
        sigaction(15, &act, std::ptr::null_mut());
    }
}

// term
use std::os::raw::{c_int, c_short, c_uchar, c_uint, c_ulong, c_ushort};

const STDIN_FD: c_int = 0;
const STDOUT_FD: c_int = 1;
const TCSANOW: c_int = 0;
const ICANON: c_uint = 0o000_002;
const ECHO: c_uint = 0o000_010;
const POLLIN: c_short = 0x0001;
const POLLERR: c_short = 0x0008;
const POLLHUP: c_short = 0x0010;
const POLLNVAL: c_short = 0x0020;

#[allow(dead_code)]
#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    c_iflag: c_uint,
    c_oflag: c_uint,
    c_cflag: c_uint,
    c_lflag: c_uint,
    c_line: c_uchar,
    c_cc: [c_uchar; 32],
    c_ispeed: c_uint,
    c_ospeed: c_uint,
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: c_short,
    revents: c_short,
}

extern "C" {
    fn isatty(fd: c_int) -> c_int;
    fn tcgetattr(fd: c_int, termios_p: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, optional_actions: c_int, termios_p: *const Termios) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut u8, count: usize) -> isize;
}

struct TerminalGuard {
    orig: Option<Termios>,
}

impl TerminalGuard {
    fn enter(raw_input: bool) -> Self {
        let orig = if raw_input {
            unsafe {
                if isatty(STDIN_FD) == 1 {
                    let mut term: Termios = std::mem::zeroed();
                    if tcgetattr(STDIN_FD, &mut term) == 0 {
                        let saved = term;
                        // raw input, keep ISIG
                        term.c_lflag &= !(ICANON | ECHO);
                        term.c_cc[5] = 0; // VTIME
                        term.c_cc[6] = 0; // VMIN
                        if tcsetattr(STDIN_FD, TCSANOW, &term) == 0 {
                            Some(saved)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        } else {
            None
        };
        Self { orig }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if let Some(orig) = self.orig.take() {
            unsafe {
                tcsetattr(STDIN_FD, TCSANOW, &orig);
            }
        }
        // restore cursor
        print!("\x1b[?25h");
        let _ = io::stdout().flush();
    }
}

// wait for enter or timeout
fn wait_for_enter_or_delay(delay: Duration, stdin_open: &mut bool) -> bool {
    let deadline = Instant::now() + delay;
    loop {
        if !RUNNING.load(Ordering::Relaxed) {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        let remaining = deadline - now;
        if !*stdin_open {
            thread::sleep(remaining);
            return !RUNNING.load(Ordering::Relaxed);
        }
        let timeout_ms = remaining.as_millis().clamp(1, c_int::MAX as u128) as c_int;
        let mut pfd = PollFd {
            fd: STDIN_FD,
            events: POLLIN,
            revents: 0,
        };
        let ret = unsafe { poll(&mut pfd, 1, timeout_ms) };
        if ret < 0 {
            if !RUNNING.load(Ordering::Relaxed) {
                return true;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                *stdin_open = false;
            }
            continue;
        }
        if ret == 0 {
            return false;
        }
        if pfd.revents & POLLIN != 0 {
            let mut buf = [0u8; 64];
            let n = unsafe { read(STDIN_FD, buf.as_mut_ptr(), buf.len()) };
            if n > 0 {
                if buf[..n as usize].iter().any(|&b| b == b'\r' || b == b'\n') {
                    RUNNING.store(false, Ordering::Relaxed);
                    return true;
                }
            } else if n == 0 {
                *stdin_open = false;
            } else {
                let kind = io::Error::last_os_error().kind();
                if kind != io::ErrorKind::Interrupted && kind != io::ErrorKind::WouldBlock {
                    *stdin_open = false;
                }
            }
        } else if pfd.revents & (POLLERR | POLLHUP | POLLNVAL) != 0 {
            *stdin_open = false;
        }
    }
}


fn color_for(col: u8, palette: &[(u8, u8, u8)], mono: bool, forced: Option<(u8, u8, u8)>) -> (u8, u8, u8) {
    if let Some((r, g, b)) = forced {
        (r, g, b)
    } else if mono || palette.len() < 2 {
        palette.first().copied().unwrap_or((235, 80, 70))
    } else {
        palette[(col as usize) % palette.len()]
    }
}

fn push_truncated(out: &mut String, s: &str, max_cols: usize) {
    let mut used = 0usize;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            out.push(c);
            if let Some(n) = it.next() {
                out.push(n);
                if n == '[' {
                    for c2 in it.by_ref() {
                        out.push(c2);
                        if ('@'..='~').contains(&c2) {
                            break;
                        }
                    }
                }
            }
            continue;
        }
        if used >= max_cols {
            out.push_str("\x1b[0m");
            return;
        }
        out.push(c);
        used += 1;
    }
}

fn draw_dock_frame(
    canvas: &Canvas,
    logo_w: usize,
    band_h: usize,
    band_top: usize,
    rows: usize,
    info: &[String],
    cols: usize,
    palette: &[(u8, u8, u8)],
    mono: bool,
    forced_color: Option<(u8, u8, u8)>,
) -> String {
    let mut out = String::new();
    let max_cols = cols.saturating_sub(1);
    // sync output
    out.push_str("\x1b[?2026h");
    out.push_str("\x1b7"); // save cursor
    // scroll region
    out.push_str(&format!("\x1b[{};{}r", band_top + band_h, rows));
    for y in 0..band_h {
        out.push_str(&format!("\x1b[{};1H\x1b[2K", band_top + y));
        let mut used = 0usize;
        let row_start = y * canvas.w;
        let mut cur_color: u8 = 255;
        for x in 0..logo_w.min(canvas.w) {
            if used >= max_cols {
                break;
            }
            let ch = canvas.c[row_start + x];
            if ch == ' ' {
                if cur_color != 255 {
                    out.push_str("\x1b[0m");
                    cur_color = 255;
                }
                out.push(' ');
            } else {
                let col = canvas.color[row_start + x];
                if col != cur_color {
                    let (r, g, b) = color_for(col, palette, mono, forced_color);
                    out.push_str(&format!("\x1b[38;2;{};{};{}m", r, g, b));
                    cur_color = col;
                }
                out.push(ch);
            }
            used += 1;
        }
        if cur_color != 255 {
            out.push_str("\x1b[0m");
        }
        if y < info.len() {
            let start = used + 3;
            if start < max_cols {
                for _ in used..start {
                    out.push(' ');
                }
                push_truncated(&mut out, &info[y], max_cols - start);
            }
        }
    }
    out.push_str("\x1b8"); // restore cursor
    out.push_str("\x1b[?2026l");
    out
}

fn is_tty(fd: c_int) -> bool {
    unsafe { isatty(fd) == 1 }
}

// true if we own the tty
fn is_foreground() -> bool {
    extern "C" {
        fn tcgetpgrp(fd: c_int) -> c_int;
        fn getpgrp() -> c_int;
    }
    if !is_tty(STDIN_FD) {
        return false;
    }
    unsafe { tcgetpgrp(STDIN_FD) == getpgrp() }
}

fn term_size() -> (usize, usize) {
    #[repr(C)]
    struct Winsize {
        ws_row: c_ushort,
        ws_col: c_ushort,
        ws_xpixel: c_ushort,
        ws_ypixel: c_ushort,
    }
    extern "C" {
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }
    const TIOCGWINSZ: c_ulong = 0x5413;
    let mut ws = Winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let ret = unsafe { ioctl(STDOUT_FD, TIOCGWINSZ, &mut ws as *mut Winsize) };
    if ret == 0 && ws.ws_row > 0 && ws.ws_col > 0 {
        (ws.ws_row as usize, ws.ws_col as usize)
    } else {
        (24, 80)
    }
}

// spin engine (dock mode)
fn run_dock(
    tris: &[Tri],
    info: &[String],
    axis: char,
    base_rx: f32,
    base_ry: f32,
    base_rz: f32,
    palette: &[(u8, u8, u8)],
    mono: bool,
    forced_color: Option<(u8, u8, u8)>,
    frames: Option<usize>,
    duration_secs: Option<f32>,
) {
    let band_top = 1usize;
    let (mut rows, mut cols) = term_size();

    let mut stdout = io::stdout();

    // foreground = we own the keyboard
    let interactive = is_foreground();
    let duration = match duration_secs {
        Some(s) if s > 0.0 => Some(Duration::from_secs_f32(s)),
        Some(_) => None,                                   // 0 = spin until stopped
        None if interactive => Some(Duration::from_secs(3)), // fastfetch feel: spin, then settle
        None => None,
    };
    if !interactive {
        // ignore job-control signals
        ignore_job_signals();
    }
    let _term_guard = TerminalGuard::enter(interactive);
    let mut stdin_open = true;
    if interactive {
        let _ = stdout.write_all(b"\x1b[?25l");
        let _ = stdout.flush();
    }

    let (mut band_h, mut logo_w) = band_geometry(rows, cols);
    let mut setup = String::new();
    setup.push_str("\x1b[?2026h");
    // reserve band rows
    for _ in 0..band_h {
        setup.push('\n');
    }
    // save shell line
    setup.push_str("\x1b7");
    for y in 0..band_h {
        setup.push_str(&format!("\x1b[{};1H\x1b[2K", band_top + y));
    }
    setup.push_str(&format!("\x1b[{};{}r", band_top + band_h, rows));
    if interactive {
        // park cursor below art
        setup.push_str(&format!("\x1b[{};1H", band_top + band_h));
    } else {
        setup.push_str("\x1b8");
    }
    setup.push_str("\x1b[?2026l");
    let _ = stdout.write_all(setup.as_bytes());
    let _ = stdout.flush();
    if !interactive {
        // redraw shell prompt
        kick_shell_redraw();
    }

    let start = Instant::now();
    let mut frame: usize = 0;
    let frame_delay = Duration::from_millis(80);
    loop {
        if !RUNNING.load(Ordering::Relaxed) {
            break;
        }
        let (r, c) = term_size();
        if r != rows || c != cols {
            // resize
            rows = r;
            cols = c;
            let (bh, lw) = band_geometry(rows, cols);
            band_h = bh;
            logo_w = lw;
            let mut re = String::new();
            re.push_str("\x1b7\x1b[r");
            for y in 0..band_h {
                re.push_str(&format!("\x1b[{};1H\x1b[2K", band_top + y));
            }
            re.push_str(&format!("\x1b[{};{}r", band_top + band_h, rows));
            re.push_str("\x1b8");
            let _ = stdout.write_all(re.as_bytes());
            let _ = stdout.flush();
        }
        let t = start.elapsed().as_secs_f32();
        let angle = t * 1.8;
        let canvas = render(
            tris, angle, logo_w, band_h, axis, base_rx, base_ry, base_rz,
        );
        let out = draw_dock_frame(
            &canvas,
            logo_w,
            band_h,
            band_top,
            rows,
            info,
            cols,
            palette,
            mono,
            forced_color,
        );
        if stdout.write_all(out.as_bytes()).is_err() || stdout.flush().is_err() {
            break;
        }
        frame += 1;
        if let Some(n) = frames {
            if frame >= n {
                break;
            }
        }
        if let Some(d) = duration {
            if start.elapsed() >= d {
                break;
            }
        }
        if interactive {
            if wait_for_enter_or_delay(frame_delay, &mut stdin_open) {
                break;
            }
        } else {
            thread::sleep(frame_delay);
        }
    }

    // keep last frame
    let mut cleanup = String::new();
    cleanup.push_str("\x1b[?2026h");
    cleanup.push_str("\x1b[r");
    if interactive {
        cleanup.push_str(&format!("\x1b[{};1H", band_top + band_h.min(rows.saturating_sub(1))));
        cleanup.push_str("\x1b[?25h");
    } else {
        cleanup.push_str("\x1b8");
    }
    cleanup.push_str("\x1b[?2026l");
    let _ = stdout.write_all(cleanup.as_bytes());
    let _ = stdout.flush();
}

fn kick_shell_redraw() {
    extern "C" {
        fn getppid() -> c_int;
        fn kill(pid: c_int, sig: c_int) -> c_int;
    }
    // SIGWINCH 28: shell redraws prompt
    unsafe {
        kill(getppid(), 28);
    }
}

fn ignore_job_signals() {
    unsafe {
        #[repr(C)]
        struct SigAction {
            sa_handler: usize,
            sa_mask: [u64; 16],
            sa_flags: i32,
            sa_restorer: usize,
        }
        extern "C" {
            fn sigaction(signum: i32, act: *const SigAction, oldact: *mut SigAction) -> i32;
        }
        let mut act: SigAction = std::mem::zeroed();
        act.sa_handler = 1; // SIG_IGN
        sigaction(21, &act, std::ptr::null_mut()); // SIGTTOU
        sigaction(22, &act, std::ptr::null_mut()); // SIGTTIN
    }
}

fn band_geometry(rows: usize, cols: usize) -> (usize, usize) {
    let band_h = 22usize.min(rows.saturating_sub(4)).max(3);
    let logo_w = 56usize.min(cols.saturating_sub(2)).max(8);
    (band_h, logo_w)
}

fn print_help() {
    println!("nfetch - fastfetch-like info with a spinning 3D logo (from STL)");
    println!();
    println!("Usage:");
    println!("  nfetch [options] [path/to/logo.stl]");
    println!();
    println!("Options:");
    println!("  -h, --help        Show this help");
    println!("  --once, -1        Render a single frame and exit");
    println!("  --frames <n>      Render n frames then exit");
    println!("  --axis-x          Rotate around X axis (vertical tumbling)");
    println!("  --axis-y          Rotate around Y axis (horizontal spin, default)");
    println!("  --rx <deg>        Initial rotation around X (degrees)");
    println!("  --ry <deg>        Initial rotation around Y (degrees)");
    println!("  --rz <deg>        Initial rotation around Z (degrees)");
    println!("  --mono            Single color (no two-tone split)");
    println!("  --color <name>    Color: cyan, blue, red, green, white, yellow, magenta");
    println!("  --duration <sec>  How long the logo spins, then it stays as normal output");
    println!("                    (default 3 in the foreground; 0 = spin until stopped)");
    println!("  --fullscreen      Old mode: draw over the whole block, no shell prompt below");
    println!();
    println!("Notes:");
    println!("  - The art is pinned in the top rows. The shell keeps its own area below it.");
    println!("  - Enter or Ctrl+C stops the spin early; the last frame stays on screen and the");
    println!("    shell prompt appears under it, and scrolls up with the next output like fastfetch.");
    println!("  - `nfetch --duration 0 &` spins while you type; `nfetch --duration 0` stops on Enter.");
    println!("  - Info is taken from `fastfetch --logo none --pipe false` when available.");
    println!("  - The distro logo is chosen from /etc/os-release (logos/*.stl embedded).");
    println!("  - Each logo uses its brand color; flat models are stood up by 90 degrees by default.");
}

fn parse_f32_arg(args: &[String], name: &str) -> f32 {
    args.iter().position(|a| a == name)
        .and_then(|i| args.get(i+1))
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(0.0)
}

fn parse_color(name: &str) -> (u8,u8,u8) {
    match name.to_lowercase().as_str() {
        "red" => (235, 80, 70),
        "green" => (120, 220, 120),
        "white" => (235, 235, 235),
        "yellow" => (255, 220, 80),
        "magenta" => (255, 120, 220),
        "blue" => (89, 160, 255),
        "cyan" => (125, 228, 255),
        "orange" => (255, 140, 60),
        _ => (235, 80, 70),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    let once = args.iter().any(|a| a == "--once" || a == "-1");
    let frames: Option<usize> = args.iter().position(|a| a == "--frames").and_then(|i| args.get(i+1)).and_then(|s| s.parse().ok());
    let base_rx = parse_f32_arg(&args, "--rx").to_radians();
    let base_ry = parse_f32_arg(&args, "--ry").to_radians();
    let base_rz = parse_f32_arg(&args, "--rz").to_radians();
    let mono = args.iter().any(|a| a == "--mono");
    let forced_color = args.iter().position(|a| a == "--color").and_then(|i| args.get(i+1)).map(|s| parse_color(s));

    // model path overrides the distro logo; palette follows the logo name
    let default_palette: &[(u8, u8, u8)] = &[(235, 80, 70)];
    let mut path_logo: Option<&'static Logo> = None;
    let tris = if let Some(path) = args.iter().skip(1).find(|a| !a.starts_with("--") && a.ends_with(".stl")) {
        let lower = path.to_lowercase();
        let stem = lower.rsplit('/').next().unwrap_or(&lower).trim_end_matches(".stl");
        path_logo = find_logo_by_key(stem);
        let twotone = path_logo.map(|l| l.twotone).unwrap_or(false) && !mono;
        match load_stl(path, twotone) {
            Ok(t) => t,
            Err(e) => { eprintln!("Failed to load {path}: {e}"); std::process::exit(1); }
        }
    } else {
        // logo selected from /etc/os-release
        let logo = detect_logo();
        path_logo = Some(logo);
        load_stl_from_bytes(logo.data, logo.twotone && !mono).unwrap_or_else(|e| {
            eprintln!("Failed to load embedded STL for {}: {e}", logo.id);
            std::process::exit(1);
        })
    };
    let palette: &[(u8, u8, u8)] = path_logo.map(|l| l.palette).unwrap_or(default_palette);

    // default: spin y
    let axis = if args.iter().any(|a| a == "--axis-x") { 'x' } else { 'y' };

    let info = gather_info();

    // fastfetch-ish size
    let logo_w: usize = 56;
    let logo_h: usize = 22;

    let mut stdout = io::stdout();
    install_sigint();

    // default: pinned top band
    let fullscreen = args.iter().any(|a| a == "--fullscreen");
    let duration_secs = args
        .iter()
        .position(|a| a == "--duration")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<f32>().ok());
    if !once && !fullscreen && is_tty(STDOUT_FD) {
        run_dock(
            &tris,
            &info,
            axis,
            base_rx,
            base_ry,
            base_rz,
            palette,
            mono,
            forced_color,
            frames,
            duration_secs,
        );
        return;
    }

    let _term_guard = TerminalGuard::enter(!once);
    // hide cursor
    print!("\x1b[?25l");
    let _ = stdout.flush();

    let start = Instant::now();
    let mut frame: usize = 0;
    let frame_delay = Duration::from_millis(80);
    let total_h = logo_h.max(info.len());
    let mut stdin_open = true;

    loop {
        if !RUNNING.load(Ordering::Relaxed) { break; }
        if let Some(n) = frames { if frame >= n { break; } }
        let t = start.elapsed().as_secs_f32();
        let angle = t * 1.8; // radians/sec
        let canvas = render(&tris, angle, logo_w, logo_h, axis, base_rx, base_ry, base_rz);

        let mut out = String::new();
        // move cursor to top
        if frame > 0 {
            out.push_str(&format!("\x1b[{}A", total_h));
        }
        for i in 0..total_h {
            // clear line
            out.push_str("\r\x1b[2K");
            // logo column
            if i < logo_h {
                let row_start = i * logo_w;
                let mut cur_color: u8 = 255;
                for x in 0..logo_w {
                    let ch = canvas.c[row_start + x];
                    let col = canvas.color[row_start + x];
                    if ch == ' ' {
                        if cur_color != 255 {
                            out.push_str("\x1b[0m");
                            cur_color = 255;
                        }
                        out.push(' ');
                    } else {
                        if col != cur_color {
                            // default truecolor
                            let (r,g,b) = color_for(col, palette, mono, forced_color);
                            out.push_str(&format!("\x1b[38;2;{};{};{}m", r, g, b));
                            cur_color = col;
                        }
                        out.push(ch);
                    }
                }
                if cur_color != 255 {
                    out.push_str("\x1b[0m");
                }
            } else {
                for _ in 0..logo_w { out.push(' '); }
            }
            out.push_str("   ");
            // info column
            if i < info.len() {
                out.push_str(&info[i]);
            }
            out.push('\n');
        }
        print!("{}", out);
        let _ = stdout.flush();
        frame += 1;
        if once { break; }
        if wait_for_enter_or_delay(frame_delay, &mut stdin_open) { break; }
    }
}

