//! 화면 공유: 판서하는 화면을 같은 망의 브라우저에서 보게 하는 작은 HTTP 서버.
//! 화면을 칸으로 나누고, 브라우저가 마지막으로 받은 번호를 보내면 그 뒤에 바뀐 칸만 JPEG로 답한다. 바뀐 것이 없으면 생길 때까지 답을 미룬다.
//! 화면이 크게 움직이는 동안에는 거친 그림을 보내고, 멈추면 그 칸을 선명한 그림으로 다시 보낸다.
//! 주소를 모두 상대 경로로 써서 nginx 같은 리버스 프록시 뒤에서도 그대로 돈다. 앱 상태는 만지지 않는다.
use crate::*;
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader, Read, Result, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{atomic::AtomicBool, Arc, Condvar, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant},
};

/// 앞에서부터 비어 있는 것을 쓴다
const PORTS: std::ops::Range<u16> = 48420..48430;
/// 화면을 읽는 간격
const EVERY: Duration = Duration::from_millis(100);
/// 이만큼 소식이 없으면 보는 사람에서 뺀다
const GONE: Duration = Duration::from_secs(8);
/// 칸의 한 변. JPEG 블록(16)의 배수라야 이음매가 보이지 않는다
const TILE: usize = 64;
/// 화면의 이만큼(1/n)이 한꺼번에 바뀌면 거친 그림을 보낸다
const BUSY: usize = 6;
/// 거친 그림을 보낸 뒤 이만큼 조용하면 선명하게 다시 보낸다
const CALM: Duration = Duration::from_millis(350);
const HOLD: Duration = Duration::from_secs(20);
const MAX_LINKS: usize = 300;
const PAGE: &str = include_str!("share.html");

pub struct Frame { pub w: usize, pub h: usize, pub bgra: Vec<u8> }

/// 왼쪽, 위, 오른쪽, 아래
type Cut = [usize; 4];

/// 바뀐 칸. 왼쪽 위부터 줄마다 차례로 있다
#[derive(Clone, PartialEq, Debug)]
struct Tiles { cols: usize, on: Vec<bool> }

impl Tiles {
    fn new(f: &Frame, on: bool) -> Self {
        let cols = f.w.div_ceil(TILE);
        Self { cols, on: vec![on; cols * f.h.div_ceil(TILE)] }
    }

    /// 두 화면에서 다른 칸
    fn between(a: &Frame, b: &Frame) -> Self {
        let mut t = Self::new(b, false);
        let row = b.w * 4;
        for (y, (p, q)) in a.bgra.chunks_exact(row).zip(b.bgra.chunks_exact(row)).enumerate() {
            if p == q { continue; }
            let line = &mut t.on[y / TILE * t.cols..][..t.cols];
            for (on, (p, q)) in line.iter_mut().zip(p.chunks(TILE * 4).zip(q.chunks(TILE * 4))) { *on = *on || p != q; }
        }
        t
    }

    fn add(&mut self, other: &Self) { for (a, b) in self.on.iter_mut().zip(&other.on) { *a |= b; } }

    fn count(&self) -> usize { self.on.iter().filter(|&&t| t).count() }

    /// 이어진 칸을 묶은 사각형
    fn cuts(&self, f: &Frame) -> Vec<Cut> {
        let mut out: Vec<Cut> = vec![];
        for (y, row) in self.on.chunks_exact(self.cols).enumerate() {
            let mut x = 0;
            while x < self.cols {
                let n = row[x..].iter().take_while(|&&t| t).count();
                if n > 0 {
                    let c = [x * TILE, y * TILE, ((x + n) * TILE).min(f.w), ((y + 1) * TILE).min(f.h)];
                    // 바로 위의 폭이 같은 것에 잇는다
                    match out.iter_mut().find(|o| (o[0], o[2], o[3]) == (c[0], c[2], c[1])) { Some(o) => o[3] = c[3], None => out.push(c) }
                }
                x += n + 1;
            }
        }
        out
    }
}

fn jpeg(f: &Frame, c: Cut, rough: bool) -> Vec<u8> {
    let (w, h) = (c[2] - c[0], c[3] - c[1]);
    let part: Vec<u8> = (c[1]..c[3]).flat_map(|y| &f.bgra[(y * f.w + c[0]) * 4..(y * f.w + c[2]) * 4]).copied().collect();
    let mut out = vec![];
    let mut e = jpeg_encoder::Encoder::new(&mut out, if rough { 55 } else { 88 });
    // 색을 줄이면 가는 글자와 획의 색이 번지므로 거친 그림에서만 줄인다
    e.set_sampling_factor(if rough { jpeg_encoder::SamplingFactor::R_4_2_0 } else { jpeg_encoder::SamplingFactor::R_4_4_4 });
    e.set_optimized_huffman_tables(true);
    let _ = e.encode(&part, w as u16, h as u16, jpeg_encoder::ColorType::Bgra);
    out
}

/// 한 번에 보낼 그림들. 하나마다 왼쪽(2바이트), 위(2), 길이(4), JPEG 순서로 잇는다
fn pack(f: &Frame, t: &Tiles, rough: bool) -> Vec<u8> {
    let cuts = t.cuts(f);
    let mut out = vec![];
    for c in cuts {
        let j = jpeg(f, c, rough);
        out.extend((c[0] as u16).to_be_bytes());
        out.extend((c[1] as u16).to_be_bytes());
        out.extend((j.len() as u32).to_be_bytes());
        out.extend(j);
    }
    out
}

type Pack = Arc<OnceLock<Vec<u8>>>;

#[derive(Default)]
struct Shown {
    frame: Option<Arc<Frame>>,
    seq: u64,
    /// 번호마다 바뀐 칸. 여기 없는 옛 번호에는 화면 전체를 보낸다
    changes: VecDeque<(u64, Tiles)>,
    /// 거친 그림으로 보내서 다시 보내야 할 칸과 마지막으로 바뀐 때
    rough: Option<(Tiles, Instant)>,
    /// 지금 화면에서 만든 그림. 여럿이 보아도 한 번만 만든다
    packs: Vec<(Tiles, Pack)>,
    viewers: HashMap<String, Instant>,
}

#[derive(Default)]
struct Hub {
    shown: Mutex<Shown>,
    wake: Condvar,
    stop: AtomicBool,
    links: AtomicUsize,
    /// 보려는 사람에게 물을 암호
    pin: Mutex<Option<String>>,
    /// 틀린 암호는 한 번에 하나씩 천천히 답해, 차례로 넣어 보지 못하게 한다
    wrong: Mutex<()>,
}

impl Hub {
    fn lock(&self) -> MutexGuard<'_, Shown> { self.shown.lock().unwrap_or_else(|e| e.into_inner()) }

    fn pin(&self) -> Option<String> { self.pin.lock().unwrap_or_else(|e| e.into_inner()).clone() }

    fn allows(&self, given: &str) -> bool {
        if self.pin().is_none_or(|p| p == given) { return true; }
        if !given.is_empty() {
            let _one = self.wrong.lock().unwrap_or_else(|e| e.into_inner());
            std::thread::sleep(Duration::from_millis(300));
        }
        false
    }

    fn viewers(&self) -> usize {
        let mut s = self.lock();
        s.viewers.retain(|_, seen| seen.elapsed() < GONE);
        s.viewers.len()
    }

    fn put(&self, new: Frame) {
        let old = self.lock().frame.clone().filter(|o| (o.w, o.h) == (new.w, new.h));
        let now = old.as_ref().map_or_else(|| Tiles::new(&new, true), |o| Tiles::between(o, &new));
        let mut s = self.lock();
        let n = now.count();
        if n == 0 {
            // 조용해졌으면 거칠게 보낸 칸을 선명하게 다시 보낸다
            if let Some((tiles, _)) = s.rough.take_if(|r| r.1.elapsed() >= CALM) { self.push(s, tiles); }
            return;
        }
        if old.is_none() { (s.rough, s.changes) = Default::default(); }
        let busy = old.is_some() && n * BUSY >= now.on.len();
        match &mut s.rough {
            Some((tiles, at)) => { tiles.add(&now); *at = Instant::now(); }
            None if busy => s.rough = Some((now.clone(), Instant::now())),
            None => {}
        }
        s.frame = Some(Arc::new(new));
        self.push(s, now);
    }

    fn push(&self, mut s: MutexGuard<Shown>, tiles: Tiles) {
        s.seq += 1;
        let seq = s.seq;
        s.changes.push_back((seq, tiles));
        if s.changes.len() > 100 { s.changes.pop_front(); }
        s.packs.clear();
        self.wake.notify_all();
    }

    /// `after` 뒤에 바뀐 것: 번호, 화면 크기, 그림들. `hold` 동안 바뀐 것이 없으면 None
    fn next(&self, after: u64, viewer: &str, hold: Duration) -> Option<(u64, usize, usize, Pack)> {
        let until = Instant::now() + hold;
        let mut s = self.lock();
        let f = loop {
            if self.stop.load(Relaxed) { return None; }
            if s.viewers.insert(viewer.into(), Instant::now()).is_none() { self.wake.notify_all(); }
            if let Some(f) = s.frame.clone().filter(|_| s.seq != after) { break f; }
            let left = until.checked_duration_since(Instant::now())?;
            s = self.wake.wait_timeout(s, left.min(Duration::from_secs(2))).unwrap_or_else(|e| e.into_inner()).0;
        };
        let known = after < s.seq && s.changes.front().is_some_and(|c| c.0 <= after + 1);
        let mut tiles = Tiles::new(&f, !known);
        if known { for c in s.changes.iter().filter(|c| c.0 > after) { tiles.add(&c.1); } }
        let made = s.packs.iter().find(|p| p.0 == tiles).map(|p| p.1.clone());
        let made = made.unwrap_or_else(|| { let p = Pack::default(); s.packs.push((tiles.clone(), p.clone())); p });
        // 나중에 다시 보낼 칸만 거칠게 보낸다
        let rough = s.rough.as_ref().is_some_and(|(r, _)| tiles.on.iter().zip(&r.on).all(|(t, r)| !t || *r));
        let seq = s.seq;
        drop(s);
        made.get_or_init(|| pack(&f, &tiles, rough));
        Some((seq, f.w, f.h, made))
    }

    /// 보는 사람이 있는 동안만 화면을 읽는다. `read`가 None이면 새 화면이 없는 것이다
    fn watch(&self, mut read: impl FnMut() -> Option<Frame>) {
        while !self.stop.load(Relaxed) {
            if self.viewers() == 0 {
                let mut s = self.lock();
                // 다음에 보는 사람에게 지난 화면이 먼저 보이지 않게 비운다
                s.frame = None;
                if s.viewers.is_empty() { drop(self.wake.wait_timeout(s, Duration::from_millis(500))); }
                continue;
            }
            let t = Instant::now();
            if let Some(f) = read() { self.put(f); }
            // 느린 PC에서는 덜 자주 읽어 판서가 끊기지 않게 한다
            std::thread::sleep(EVERY.saturating_sub(t.elapsed()).max(t.elapsed() * 2));
        }
    }

    fn talk(&self, link: TcpStream) -> Result<()> {
        link.set_nodelay(true)?;
        link.set_read_timeout(Some(Duration::from_secs(30)))?;
        link.set_write_timeout(Some(Duration::from_secs(20)))?;
        let mut from = BufReader::new(link.try_clone()?);
        let mut to = link;
        loop {
            let mut head = vec![];
            loop {
                let start = head.len();
                from.by_ref().take(8192).read_until(b'\n', &mut head)?;
                if head.len() == start || head.len() > 16384 { return Ok(()); }
                if head[start..].trim_ascii().is_empty() { break; }
            }
            let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
            let mut first = head.lines().next().unwrap_or("").split(' ');
            let (method, target, version) = (first.next().unwrap_or(""), first.next().unwrap_or(""), first.next().unwrap_or(""));
            let close = version == "http/1.0" || head.lines().any(|l| l.replace(' ', "") == "connection:close");
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            let arg = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).unwrap_or("");
            let tail = if close { "Connection: close\r\n" } else { "" };
            let mut send = |status: &str, more: &str, body: &[u8]| -> Result<()> {
                to.write_all(format!("HTTP/1.1 {status}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{tail}{more}Content-Length: {}\r\n\r\n", body.len()).as_bytes())?;
                to.write_all(body)
            };
            // 프록시가 앞에 붙인 경로는 보지 않는다
            match (method, path.rsplit('/').next().unwrap_or("")) {
                ("get", "") => send("200 OK", "Content-Type: text/html; charset=utf-8\r\n", PAGE.as_bytes())?,
                ("get", "frame") if !self.allows(arg("pin")) => send("403 Forbidden", "", b"")?,
                ("get", "frame") => match self.next(arg("after").parse().unwrap_or(0), arg("id").get(..16).unwrap_or(arg("id")), HOLD) {
                    // 기다리는 사이에 암호를 켰을 수 있다
                    Some(_) if !self.allows(arg("pin")) => send("403 Forbidden", "", b"")?,
                    Some((seq, w, h, body)) => send("200 OK", &format!("Content-Type: application/octet-stream\r\nX-Frame: {seq},{w},{h}\r\n"), body.get().map_or(&[], |b| b))?,
                    None if self.stop.load(Relaxed) => return Ok(()),
                    None => to.write_all(format!("HTTP/1.1 204 No Content\r\nCache-Control: no-store\r\n{tail}\r\n").as_bytes())?,
                },
                ("get", _) => send("404 Not Found", "", b"")?,
                _ => return send("405 Method Not Allowed", "Connection: close\r\n", b""),
            }
            if close { return Ok(()); }
        }
    }

    fn listen(self: Arc<Self>, door: TcpListener) {
        for link in door.incoming() {
            if self.stop.load(Relaxed) { return; }
            let Ok(link) = link else { std::thread::sleep(EVERY); continue };
            if self.links.fetch_add(1, Relaxed) >= MAX_LINKS { self.links.fetch_sub(1, Relaxed); continue; }
            let hub = self.clone();
            let run = move || {
                let _ = hub.talk(link);
                hub.links.fetch_sub(1, Relaxed);
            };
            if std::thread::Builder::new().spawn(run).is_err() { self.links.fetch_sub(1, Relaxed); }
        }
    }
}

/// 켜 둔 공유. 버리면 멈춘다
struct Live { hub: Arc<Hub>, area: Arc<Mutex<RECT>>, url: String, port: u16, qr: Option<qrcodegen::QrCode> }

impl Live {
    fn start(area: RECT, pin: bool) -> Option<Self> {
        let on = if smoke::ON { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let (door, port) = PORTS.chain([0]).find_map(|p| {
            // Windows는 다른 프로그램이 127.0.0.1에만 열어 둔 번호도 내준다. 그러면 이 PC에서 열 때 그 프로그램이 나온다
            if p != 0 && TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, p)), Duration::from_millis(30)).is_ok() { return None; }
            let door = TcpListener::bind((on, p)).ok()?;
            let port = door.local_addr().ok()?.port();
            Some((door, port))
        })?;
        let url = format!("http://{}:{port}", address());
        let mut live = Self { hub: Arc::default(), area: Arc::new(Mutex::new(area)), port, qr: None, url };
        live.set_pin(pin);
        let hub = live.hub.clone();
        std::thread::Builder::new().spawn(move || hub.listen(door)).ok()?;
        #[cfg(windows)]
        {
            let (hub, area) = (live.hub.clone(), live.area.clone());
            let run = move || {
                let mut shot = None;
                hub.watch(|| {
                    let r = *area.lock().unwrap_or_else(|e| e.into_inner());
                    unsafe { read_screen(&mut shot, r) }
                });
            };
            std::thread::Builder::new().spawn(run).ok()?;
        }
        #[cfg(target_os = "macos")]
        {
            let hub = live.hub.clone();
            std::thread::Builder::new().spawn(move || hub.watch(|| MAC_FRAME.lock().unwrap_or_else(|e| e.into_inner()).take())).ok()?;
        }
        Some(live)
    }

    /// 암호를 새로 정하거나 없앤다. QR 코드에는 암호를 함께 담아, 찍어서 열면 묻지 않는다
    fn set_pin(&mut self, on: bool) {
        // 표준 라이브러리의 해시는 운영체제가 준 난수로 시작한다
        use std::hash::{BuildHasher, Hasher};
        let pin = on.then(|| format!("{:06}", std::hash::RandomState::new().build_hasher().finish() % 1_000_000));
        let link = pin.as_ref().map_or(self.url.clone(), |p| format!("{}/#{p}", self.url));
        self.qr = qrcodegen::QrCode::encode_text(&link, qrcodegen::QrCodeEcc::Medium).ok();
        *self.hub.pin.lock().unwrap_or_else(|e| e.into_inner()) = pin;
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.hub.stop.store(true, Relaxed);
        self.hub.wake.notify_all();
        // 손님을 기다리는 스레드를 깨운다
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(200));
    }
}

/// 이 PC의 사내망 주소. UDP 소켓은 연결해도 아무것도 보내지 않고, 나갈 때 쓸 주소만 정해진다
fn address() -> IpAddr {
    ["8.8.8.8:80", "192.168.0.1:80", "10.0.0.1:80"].iter().find_map(|to| {
        let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        s.connect(to).ok()?;
        s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
    }).unwrap_or(Ipv4Addr::LOCALHOST.into())
}

/// 화면과 마우스 커서를 읽는다. 판서, 툴바, 확대 화면도 보이는 그대로 담긴다
#[cfg(windows)]
unsafe fn read_screen(shot: &mut Option<Surface>, r: RECT) -> Option<Frame> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if shot.as_ref().is_none_or(|s| (s.w, s.h) != (w, h)) { *shot = Surface::new(w, h); }
    let s = shot.as_mut()?;
    let dc = GetDC(null_mut());
    let ok = BitBlt(s.dc(), 0, 0, w, h, dc, r.left, r.top, SRCCOPY) != 0;
    ReleaseDC(null_mut(), dc);
    // 동작 시험의 숨은 데스크톱에서는 읽을 화면이 없어 빈 그림을 쓴다
    if !ok && !smoke::ON { return None; }
    let mut c: CURSORINFO = std::mem::zeroed();
    c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    if GetCursorInfo(&mut c) != 0 && c.flags == CURSOR_SHOWING {
        let mut i: ICONINFO = std::mem::zeroed();
        if GetIconInfo(c.hCursor, &mut i) != 0 {
            DrawIconEx(s.dc(), c.ptScreenPos.x - r.left - i.xHotspot as i32, c.ptScreenPos.y - r.top - i.yHotspot as i32, c.hCursor, 0, 0, 0, null_mut(), DI_NORMAL);
            DeleteObject(i.hbmMask);
            DeleteObject(i.hbmColor);
        }
    }
    Some(Frame { w: w as usize, h: h as usize, bgra: s.pixels().to_vec() })
}

/// 화면은 주 스레드에서만 받을 수 있어 여기에 놓아두면 공유 스레드가 가져간다
#[cfg(target_os = "macos")]
static MAC_FRAME: Mutex<Option<Frame>> = Mutex::new(None);

/// 앱이 갖고 있는 공유 상태
#[derive(Default)]
pub struct Share { live: Option<Live>, viewers: usize, copied: Option<Instant> }

impl Share {
    pub fn on(&self) -> bool { self.live.is_some() }
    pub fn viewers(&self) -> usize { self.viewers }

    pub fn pin(&self) -> Option<String> { self.live.as_ref()?.hub.pin() }

    pub fn url(&self) -> &str { self.live.as_ref().map_or("", |l| &l.url) }

    /// 주소 버튼에 쓸 글
    pub fn label(&self) -> String {
        if self.copied.is_some() { return "주소를 복사했습니다".into(); }
        self.url().into()
    }

    /// 주소를 QR 코드로 그린다. 휴대전화가 읽을 수 있게 흰 바탕을 두고 칸을 픽셀에 맞춘다
    pub fn draw_qr(&self, pm: &mut PixmapMut, (x, y, size): (f32, f32, f32), round: f32) {
        let Some(qr) = self.live.as_ref().and_then(|l| l.qr.as_ref()) else { return };
        fill(pm, rrect(x, y, size, size, round), col(255, 255, 255, 255));
        let n = qr.size();
        let cell = (size / (n + 6) as f32).floor().max(1.0);
        let at = |v: f32| (v + (size - cell * n as f32) / 2.0).round();
        let mut dots = PathBuilder::new();
        for (i, j) in (0..n * n).map(|k| (k % n, k / n)).filter(|&(i, j)| qr.get_module(i, j)) {
            if let Some(r) = Rect::from_xywh(at(x) + i as f32 * cell, at(y) + j as f32 * cell, cell, cell) { dots.push_rect(r); }
        }
        fill(pm, dots.finish(), col(28, 30, 35, 255));
    }

    /// 시험에서 그림으로 볼 때. 서버는 켜지 않는다
    #[cfg(test)]
    pub fn sample(viewers: usize) -> Self {
        let url = "http://192.168.0.24:48420".to_string();
        let qr = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Medium).ok();
        Self { live: Some(Live { hub: Arc::default(), area: Arc::new(Mutex::new(RECT { left: 0, top: 0, right: 1, bottom: 1 })), url, port: 9, qr }), viewers, copied: None }
    }
}

/// 켜거나 끈다. 앱을 다시 열면 꺼져 있다
pub unsafe fn toggle(a: &mut App) {
    if a.share.on() { stop(a); return; }
    #[cfg(target_os = "macos")]
    if !screen_access() { return warn(a.toolbar, "화면 기록 권한이 필요합니다.\n시스템 설정에서 Inkboard의 화면 기록을 허용한 뒤 앱을 다시 켜세요."); }
    a.share = Share { live: Live::start(a.monitors[a.mon_idx], a.lesson.pin), ..Default::default() };
    let Some(live) = &a.share.live else { return warn(a.toolbar, "화면 공유를 시작하지 못했습니다.") };
    #[cfg(windows)]
    if smoke::ON { SetPropW(a.overlay, wide("InkSmoke.Port").as_ptr(), live.port as usize as _); }
    #[cfg(target_os = "macos")]
    let _ = live;
}

/// 암호를 물을지 바꾼다. 켤 때마다 새 암호가 되고, 고른 것은 다음에도 남는다
pub unsafe fn toggle_pin(a: &mut App) {
    a.lesson.pin = !a.lesson.pin;
    if let Some(live) = &mut a.share.live { live.set_pin(a.lesson.pin); }
    lesson::save_options(a);
    render_flyout(a);
}

pub unsafe fn stop(a: &mut App) {
    a.share = Share::default();
    #[cfg(target_os = "macos")]
    { screen_stop(); *MAC_FRAME.lock().unwrap_or_else(|e| e.into_inner()) = None; }
}

pub fn copy(a: &mut App) {
    let Some(live) = &a.share.live else { return };
    if copy_text(a.toolbar, &live.url) { a.share.copied = Some(Instant::now()); }
}

/// 0.1초마다: 판서 화면을 옮겼으면 따라가고, 보는 사람 수가 바뀌었으면 패널을 다시 그린다
pub unsafe fn tick(a: &mut App) {
    let Some(live) = &a.share.live else { return };
    let (m, viewers) = (a.monitors[a.mon_idx], live.hub.viewers());
    *live.area.lock().unwrap_or_else(|e| e.into_inner()) = m;
    #[cfg(target_os = "macos")]
    if viewers == 0 { screen_stop(); } else if screen_start(m) {
        if let Some((w, h, bgra)) = screen_frame() { *MAC_FRAME.lock().unwrap_or_else(|e| e.into_inner()) = Some(Frame { w, h, bgra }); }
    }
    let shown = a.share.copied.is_some_and(|t| t.elapsed() > Duration::from_millis(1500));
    if shown { a.share.copied = None; }
    if (std::mem::replace(&mut a.share.viewers, viewers) != viewers || shown) && matches!(a.fly, Some(Fly::Share | Fly::More)) { render_flyout(a); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize, dots: &[(usize, usize)]) -> Frame {
        let mut bgra = vec![255; w * h * 4];
        for (x, y) in dots { bgra[(y * w + x) * 4] = 0; }
        Frame { w, h, bgra }
    }

    /// 받은 그림들의 자리와 크기
    fn parts(mut b: &[u8]) -> Vec<(u16, u16, u16, u16)> {
        let mut out = vec![];
        while !b.is_empty() {
            let two = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
            let n = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as usize;
            let j = &b[8..8 + n];
            assert!(j.starts_with(&[0xff, 0xd8]) && j.ends_with(&[0xff, 0xd9]));
            let at = j.windows(2).position(|w| w == [0xff, 0xc0]).unwrap() + 5; // 크기가 적힌 곳
            let size = |i: usize| u16::from_be_bytes([j[at + i], j[at + i + 1]]);
            out.push((two(0), two(2), size(2), size(0)));
            b = &b[8 + n..];
        }
        out
    }

    #[test]
    fn only_the_changed_tiles() {
        let hub = Hub::default();
        let get = |after| hub.next(after, "a", Duration::ZERO).map(|n| (n.0, parts(n.3.get().unwrap())));
        let (w, h) = (TILE * 5 + 10, TILE * 4 + 3);
        let whole = vec![(0, 0, w as u16, h as u16)];
        assert_eq!(get(0), None);
        hub.put(frame(w, h, &[]));
        hub.put(frame(w, h, &[(1, 1)]));
        hub.put(frame(w, h, &[(1, 1), (w - 1, h - 1)]));
        hub.put(frame(w, h, &[(1, 1), (w - 1, h - 1)])); // 그대로면 번호가 늘지 않는다
        // 멀리 떨어진 두 곳은 사이를 빼고 보낸다
        assert_eq!((get(3), get(2), get(1)), (None, Some((3, vec![(320, 256, 10, 3)])), Some((3, vec![(0, 0, 64, 64), (320, 256, 10, 3)]))));
        // 처음이거나 다시 켜기 전의 번호면 전체
        assert_eq!((get(0), get(99)), (Some((3, whole.clone())), Some((3, whole.clone()))));
        hub.put(frame(9, 9, &[]));
        assert_eq!(get(3), Some((4, vec![(0, 0, 9, 9)])));
        for i in 0..150 { hub.put(frame(w, h, &[(i % 3, 0)])); }
        assert_eq!(get(4).unwrap().1, whole, "기록에서 빠진 번호");
        assert_eq!(hub.viewers(), 1);
    }

    #[test]
    fn sharp_again_after_moving() {
        let hub = Hub::default();
        let noise = |seed: usize| Frame { w: 320, h: 320, bgra: (0..320 * 320 * 4).map(|i| (i * seed / 7 % 251) as u8).collect() };
        hub.put(noise(1));
        hub.put(noise(3));
        let (seq, .., rough) = hub.next(1, "a", Duration::ZERO).unwrap();
        hub.put(noise(3));
        assert!(hub.next(seq, "a", Duration::ZERO).is_none());
        std::thread::sleep(CALM);
        hub.put(noise(3));
        let (.., sharp) = hub.next(seq, "a", Duration::ZERO).unwrap();
        assert!(sharp.get().unwrap().len() > rough.get().unwrap().len() * 2);
        assert_eq!(parts(sharp.get().unwrap()), [(0, 0, 320, 320)]);
        hub.put(noise(3));
        assert!(hub.next(seq + 1, "a", Duration::ZERO).is_none(), "한 번만 다시 보낸다");
    }

    fn ask(port: u16, target: &str, more: &str) -> (String, Vec<u8>) {
        let mut link = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(link, "GET {target} HTTP/1.1\r\nHost: x\r\n{more}Connection: close\r\n\r\n").unwrap();
        let mut all = vec![];
        link.read_to_end(&mut all).unwrap();
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (String::from_utf8(all[..at].to_vec()).unwrap(), all[at..].to_vec())
    }

    #[test]
    fn browser_and_proxy() {
        let hub = Arc::new(Hub::default());
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = door.local_addr().unwrap().port();
        let (h, w) = (hub.clone(), hub.clone());
        std::thread::spawn(move || h.listen(door));
        let watch = std::thread::spawn(move || { let mut n = 0; w.watch(move || { n += 1; Some(frame(64, 48, &[(n % 60, 3)])) }) });
        let (head, page) = ask(port, "/", "");
        assert!(head.starts_with("HTTP/1.1 200") && page == PAGE.as_bytes());
        // 아무도 보지 않으면 화면을 읽지 않는다
        assert!(hub.lock().frame.is_none());
        // 프록시가 경로를 남겨 두어도 된다
        for target in ["/frame?after=0&id=a", "/board/frame?after=0&id=b"] {
            let (head, body) = ask(port, target, "");
            assert!(head.contains(",64,48\r\n") && parts(&body) == [(0, 0, 64, 48)], "{head}");
        }
        assert_eq!(hub.viewers(), 2);
        // 암호를 켜면 맞는 암호가 있어야 보인다
        *hub.pin.lock().unwrap() = Some("012345".into());
        let code = |t: &str| ask(port, t, "").0[9..12].to_string();
        assert_eq!(["/", "/frame?id=a", "/frame?id=a&pin=12345", "/frame?id=a&pin=012345"].map(code), ["200", "403", "403", "200"]);
        *hub.pin.lock().unwrap() = None;
        // 답을 기다리는 사이에 암호를 켜도 새 화면은 나가지 않는다
        let quiet = Arc::new(Hub::default());
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (h, at) = (quiet.clone(), door.local_addr().unwrap().port());
        std::thread::spawn(move || h.listen(door));
        let waiting = std::thread::spawn(move || ask(at, "/frame?id=a", "").0);
        while quiet.viewers() == 0 { std::thread::sleep(Duration::from_millis(5)); }
        *quiet.pin.lock().unwrap() = Some("012345".into());
        quiet.put(frame(64, 48, &[]));
        assert!(waiting.join().unwrap().starts_with("HTTP/1.1 403"));
        assert!(ask(port, "/../secret", "").0.starts_with("HTTP/1.1 404"));
        // 연결 하나로 이어서 묻는다
        let mut link = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        for _ in 0..2 {
            link.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
            let mut got = vec![0; PAGE.len()];
            let mut r = BufReader::new(&link);
            let mut line = String::new();
            while line != "\r\n" { line.clear(); r.read_line(&mut line).unwrap(); }
            r.read_exact(&mut got).unwrap();
            assert_eq!(got, PAGE.as_bytes());
        }
        hub.stop.store(true, Relaxed);
        hub.wake.notify_all();
        watch.join().unwrap();
    }

    /// 실제 화면을 읽는 데 드는 시간. 따로 돌린다: cargo test --release -- --ignored live --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_screen_speed() {
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let r = enum_monitors()[0];
        let mut shot = None;
        for _ in 0..3 {
            let t = Instant::now();
            let f = unsafe { read_screen(&mut shot, r) }.unwrap();
            let read = t.elapsed();
            let same = Tiles::between(&f, &f).count();
            let compare = t.elapsed() - read;
            let all = Tiles::new(&f, true);
            let n = pack(&f, &all, false).len();
            let sharp = t.elapsed() - read - compare;
            let m = pack(&f, &all, true).len();
            println!("{}x{} 읽기 {read:?}, 비교 {compare:?}, 선명 {sharp:?} {}KB, 거침 {:?} {}KB", f.w, f.h, n / 1024, t.elapsed() - read - compare - sharp, m / 1024);
            assert!(f.bgra.iter().any(|&b| b > 30));
            assert_eq!(same, 0);
        }
    }
}
