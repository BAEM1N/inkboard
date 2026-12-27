//! 모니터 목록과 판서할 모니터 기억.
use crate::*;

const FILE: &str = "monitor.txt";

pub fn enum_monitors() -> Vec<RECT> {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let v = &mut *(data as *mut Vec<RECT>);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut mi) != 0 { v.push(mi.rcMonitor); }
        1
    }
    let mut v: Vec<RECT> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cb), &mut v as *mut _ as LPARAM); }
    v.sort_by_key(|r| (r.left, r.top));
    smoke::monitors(v)
}

pub fn same_rect(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// 모니터마다 다른 장치 이름. 해상도, 배치, 주 화면이 바뀌어도 그대로다.
#[cfg(windows)]
fn device(r: &RECT) -> Option<String> {
    unsafe {
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi as *mut _ as *mut MONITORINFO) == 0 { return None; }
        let mut d: DISPLAY_DEVICEW = std::mem::zeroed();
        d.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        let found = EnumDisplayDevicesW(mi.szDevice.as_ptr(), 0, &mut d, EDD_GET_DEVICE_INTERFACE_NAME) != 0;
        d.DeviceID.split(|&c| c == 0).next().map(String::from_utf16_lossy).filter(|name| found && !name.is_empty())
    }
}
#[cfg(target_os = "macos")]
fn device(r: &RECT) -> Option<String> { unsafe { display_id(*r) }.map(|id| id.to_string()) }

/// 판서할 화면으로 고른 것. 잠시 뽑혀 있어도 다시 꽂으면 그 화면으로 돌아온다.
pub struct Home {
    /// 고른 화면의 자리. 고른 적이 없으면 주 화면을 쓴다
    rect: Option<RECT>,
    /// 장치 이름. 주 화면을 바꾸면 모든 화면의 좌표가 달라지므로 이것으로 먼저 찾는다
    device: Option<String>,
}

impl Home {
    pub fn load() -> Self { Self::parse(&config::read(FILE).unwrap_or_default()) }

    /// 왼쪽,위,오른쪽,아래,장치 이름. 1.2.0까지는 장치 이름이 없었다
    fn parse(text: &str) -> Self {
        let mut parts = text.trim().splitn(5, ',');
        let v: Vec<i32> = parts.by_ref().take(4).filter_map(|x| x.parse().ok()).collect();
        let rect = (v.len() == 4).then(|| RECT { left: v[0], top: v[1], right: v[2], bottom: v[3] });
        Self { device: parts.next().filter(|_| rect.is_some()).map(Into::into), rect }
    }

    pub fn choose(&mut self, r: RECT) {
        self.device = device(&r);
        self.keep(r);
    }

    fn keep(&mut self, r: RECT) {
        self.rect = Some(r);
        config::save(FILE, self.text());
    }

    fn text(&self) -> String {
        let mut v: Vec<_> = self.rect.iter().flat_map(|r| [r.left, r.top, r.right, r.bottom]).map(|n| n.to_string()).collect();
        // macOS의 화면 번호는 다시 켜면 달라질 수 있어 적지 않는다
        if cfg!(windows) { v.extend(self.device.clone()); }
        v.join(",")
    }

    /// 고른 화면이 목록에서 몇 번째인지
    pub fn find(&mut self, list: &[RECT]) -> usize { self.find_by(list, device) }

    fn find_by(&mut self, list: &[RECT], name: impl Fn(&RECT) -> Option<String>) -> usize {
        let known = self.device.as_ref().and_then(|d| list.iter().position(|r| name(r).as_ref() == Some(d)));
        if let Some(i) = known {
            // 배치가 바뀌었으면 새 자리를 기억한다. 옛 자리에는 다른 화면이 와 있을 수 있다
            if self.rect.is_some_and(|h| !same_rect(&h, &list[i])) { self.keep(list[i]); }
            return i;
        }
        let primary = list.iter().position(|r| r.left == 0 && r.top == 0).unwrap_or(0);
        let i = match &self.rect {
            Some(h) => match list.iter().position(|r| same_rect(r, h)) {
                Some(i) => i,
                // 뽑혔거나 해상도가 바뀌었다. 가장 많이 겹치는 화면, 없으면 주 화면에 잠시 둔다
                None => return most_shared(list, h).unwrap_or(primary),
            },
            None if self.device.is_some() => return primary,
            None => primary,
        };
        // 고른 화면이 빠진 동안 그 자리에 온 화면은 잠시 빌려 쓸 뿐이다
        if self.device.is_none() { self.device = name(&list[i]); }
        i
    }
}

/// `h`와 가장 넓게 겹치는 화면
fn most_shared(list: &[RECT], h: &RECT) -> Option<usize> {
    let shared = |r: &RECT| {
        let w = (r.right.min(h.right) - r.left.max(h.left)).max(0) as i64;
        w * (r.bottom.min(h.bottom) - r.top.max(h.top)).max(0) as i64
    };
    (0..list.len()).filter(|&i| shared(&list[i]) > 0).max_by_key(|&i| shared(&list[i]))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(left: i32, top: i32, w: i32, h: i32) -> RECT { RECT { left, top, right: left + w, bottom: top + h } }

    #[test]
    fn stays_on_the_chosen_monitor() {
        let left = r(-2560, 0, 2560, 1440);
        let main = r(0, 0, 1920, 1080);
        // 장치 이름을 알 수 없을 때
        let find = |list: &[RECT], home: Option<RECT>| Home { rect: home, device: None }.find_by(list, |_| None);
        assert_eq!(find(&[left, main], None), 1);
        assert_eq!(find(&[left, main], Some(left)), 0);
        // 왼쪽에 하나가 더 붙어 순서가 밀려도 같은 화면
        assert_eq!(find(&[r(-5120, 0, 2560, 1440), left, main], Some(left)), 1);
        // 해상도가 바뀌면 겹치는 화면
        assert_eq!(find(&[r(-1920, 0, 1920, 1080), main], Some(left)), 0);
        // 뽑히면 주 화면
        assert_eq!(find(&[main], Some(left)), 0);
        assert_eq!(find(&[main, r(1920, 0, 1280, 720)], Some(left)), 0);
    }

    /// 같은 크기의 화면 둘에서 주 화면을 바꾸면 좌표가 서로 뒤바뀐다
    #[test]
    fn follows_the_device_when_the_main_display_changes() {
        let (left, main, right) = (r(-1920, 0, 1920, 1080), r(0, 0, 1920, 1080), r(1920, 0, 1920, 1080));
        for chosen in [Some(main), None] {
            let mut home = Home { rect: chosen, device: None };
            let before = |r: &RECT| Some(if r.left == 0 { "노트북" } else { "외부" }.to_string());
            assert_eq!(home.find_by(&[left, main], before), 1);
            // 외부 화면을 주 화면으로 바꿨다
            let after = |r: &RECT| Some(if r.left == 0 { "외부" } else { "노트북" }.to_string());
            assert_eq!(home.find_by(&[main, right], after), 1, "{}", chosen.is_some());
            // 노트북 화면이 꺼지면 주 화면, 다시 켜지면 돌아온다
            assert_eq!(home.find_by(&[main], after), 0);
            assert_eq!(home.find_by(&[main, right], after), 1);
        }
    }

    /// 고른 주 화면이 빠지면 남은 화면이 그 자리를 차지한다. 그 사이에 앱을 다시 켜도 고른 화면을 기억한다
    #[test]
    fn returns_when_the_chosen_main_display_is_back() {
        let (main, right) = (r(0, 0, 1920, 1080), r(1920, 0, 1920, 1080));
        let mut home = Home::parse("0,0,1920,1080\r\n");
        assert!(home.rect.is_some() && home.device.is_none());
        assert_eq!(home.find_by(&[main], |_| Some("외부".into())), 0);
        if cfg!(windows) {
            assert_eq!(home.text(), "0,0,1920,1080,외부");
            home = Home::parse(&home.text());
        }
        assert_eq!(home.device.as_deref(), Some("외부"));
        assert_eq!(home.find_by(&[main], |_| Some("노트북".into())), 0);
        let both = |r: &RECT| Some(if r.left == 0 { "외부" } else { "노트북" }.to_string());
        assert_eq!(home.find_by(&[main, right], both), 0);
    }
}
