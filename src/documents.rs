//! PDF가 어느 판서와 짝인지 정한다. 파일을 옮기거나 이름을 바꿔도 내용이 같으면 같은 문서로 본다.
//! 문서마다 번호, 내용의 확인값, 마지막으로 연 자리를 `documents.txt`에 한 줄씩 적는다.
use crate::*;
use std::{fs, io, io::{Read, Seek, SeekFrom}};

const FILE: &str = "documents.txt";

struct Entry {
    id: usize,
    mark: String,
    /// 마지막으로 연 자리. 그 자리를 다른 PDF에 내주었으면 비어 있다
    path: String,
}

fn fnv(start: u64, bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(start, |n, b| (n ^ b as u64).wrapping_mul(1099511628211))
}
const START: u64 = 0xcbf29ce484222325;

/// 경로로 만든 번호. 1.3까지는 이것만으로 문서를 구분했으므로, 그때 쓴 판서를 찾으려면 계산이 바뀌면 안 된다.
fn number(path: &str) -> usize { fnv(START, path.to_lowercase().bytes()) as usize | 1 }

/// 내용의 확인값. 큰 파일도 바로 열리게 크기와 고르게 나눈 32곳만 본다. PDF는 고치면 끝의 목차가 함께 바뀐다.
fn mark(path: &str) -> Option<String> {
    const PART: u64 = 16 << 10;
    const PARTS: u64 = 32;
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok().filter(|m| m.is_file())?.len();
    let mut hash = START;
    let mut buf = vec![];
    if len <= PART * PARTS {
        f.read_to_end(&mut buf).ok()?;
        hash = fnv(hash, buf);
    } else {
        for i in 0..PARTS {
            f.seek(SeekFrom::Start((len - PART) / (PARTS - 1) * i + if i == PARTS - 1 { (len - PART) % (PARTS - 1) } else { 0 })).ok()?;
            buf.resize(PART as usize, 0);
            f.read_exact(&mut buf).ok()?;
            hash = fnv(hash, buf.iter().copied());
        }
    }
    Some(format!("{len:x}-{hash:016x}"))
}

fn same_path(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

fn read() -> io::Result<Option<Vec<Entry>>> {
    let bytes = match config::patiently(|| fs::read(config::dir().join(FILE))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let entry = |l: &str| {
        let mut p = l.splitn(3, '\t');
        Some(Entry { id: usize::from_str_radix(p.next()?, 16).ok()?, mark: p.next()?.into(), path: p.next()?.into() })
    };
    Ok(Some(String::from_utf8_lossy(&bytes).lines().filter_map(entry).collect()))
}

fn write(list: &[Entry]) -> bool {
    config::save(FILE, list.iter().map(|e| format!("{:016x}\t{}\t{}\n", e.id, e.mark, e.path)).collect::<String>())
}

/// 파일의 실제 자리와, 그 자리로 만든 번호
fn place(path: &str) -> (String, usize) {
    let full = fs::canonicalize(path).map_or_else(|_| path.to_string(), |p| p.to_string_lossy().into_owned());
    let id = number(&full);
    let short = match full.strip_prefix(r"\\?\UNC\") {
        Some(p) => format!(r"\\{p}"),
        None => full.strip_prefix(r"\\?\").unwrap_or(&full).to_string(),
    };
    (short, id)
}

/// 1.3까지 판서한 PDF 가운데 아직 제자리에 있는 것. 처음 한 번 적어 두면 그 뒤로는 옮겨도 이어진다.
fn known() -> Vec<Entry> {
    let mut list: Vec<Entry> = vec![];
    for path in pages::seen_files() {
        let (at, id) = place(&path);
        if !pages::has_ink(id) || list.iter().any(|e| e.id == id) { continue; }
        if let Some(mark) = mark(&path) { list.push(Entry { id, mark, path: at }); }
    }
    list
}

/// `at`에 있는 PDF의 번호를 정하고 목록을 고친다. `base`는 그 자리로 만든 번호다.
/// 같은 자리의 내용이 달라졌고 판서가 있으면 `keep`(이어서 쓸지)이 있어야 하고, 없으면 None을 준다.
fn settle(list: &mut Vec<Entry>, at: &str, base: usize, mark_now: &str, keep: Option<bool>, moved: &mut Option<String>) -> Option<usize> {
    let own = list.iter().position(|e| same_path(&e.path, at) && e.mark == mark_now);
    if let Some(i) = own.filter(|&i| pages::has_ink(list[i].id)) { return Some(list[i].id); }

    // 내용이 같은데 원래 자리에는 없는 문서. 원래 자리에 그대로 있으면 사본이므로 따로 본다
    let gone = |e: &Entry| e.mark == mark_now && !same_path(&e.path, at) && (e.path.is_empty() || mark(&e.path).as_ref() != Some(&e.mark));
    let from = (0..list.len()).filter(|&i| gone(&list[i])).max_by_key(|&i| (pages::has_ink(list[i].id), i));
    if let Some(i) = from.filter(|&i| own.is_none() || pages::has_ink(list[i].id)) {
        for e in list.iter_mut().filter(|e| same_path(&e.path, at)) { e.path.clear(); }
        *moved = Some(std::mem::replace(&mut list[i].path, at.into()));
        return Some(list[i].id);
    }
    if let Some(i) = own { return Some(list[i].id); }

    if let Some(e) = list.iter_mut().find(|e| same_path(&e.path, at)) {
        if !pages::has_ink(e.id) || keep? {
            e.mark = mark_now.into();
            return Some(e.id);
        }
        // 앞 판서는 남겨 둔다. 원래 PDF를 다시 열면 이어진다
        e.path.clear();
    }

    // 처음 보는 문서. 그 자리에 있다가 옮겨 간 문서가 번호를 쓰고 있으면 다른 번호를 준다
    let mut id = base;
    while list.iter().any(|e| e.id == id && e.mark != mark_now) { id = fnv(id as u64, mark_now.bytes()) as usize | 1; }
    list.push(Entry { id, mark: mark_now.into(), path: at.into() });
    Some(id)
}

/// 이 PDF의 문서 번호. 같은 자리의 파일이 다른 내용으로 바뀌었으면 `keep`으로 판서를 이어서 쓸지 묻는다.
pub fn find(path: &str, keep: impl FnOnce() -> bool) -> usize {
    let (at, base) = place(path);
    // 줄 단위로 적으므로 이름에 줄바꿈이 있는 파일(macOS)은 자리로만 구분한다
    let Some(mark) = mark(path).filter(|_| !at.contains(['\n', '\r'])) else {
        return read().ok().flatten().and_then(|l| l.iter().find(|e| same_path(&e.path, &at)).map(|e| e.id)).unwrap_or(base);
    };
    let mut moved = None;
    let mut decide = |keep: Option<bool>| {
        let _lock = config::lock(FILE);
        let mut list = match read() {
            Ok(list) => list.unwrap_or_else(known),
            Err(_) => return Some(base), // 지금 읽을 수 없는 목록을 덮어쓰지 않는다
        };
        let id = settle(&mut list, &at, base, &mark, keep, &mut moved);
        if id.is_some() { write(&list); }
        id
    };
    // 묻는 동안에는 목록을 잠그지 않는다
    let id = decide(None).or_else(|| { let keep = keep(); decide(Some(keep)) }).unwrap_or(base);
    if let Some(old) = moved.filter(|p| !p.is_empty()) {
        let page = pages::last_page(&old);
        if page > 0 && pages::last_page(path) == 0 { pages::save_last_page(path, page); }
    }
    id
}

/// 그 문서를 마지막으로 연 자리. 파일이 그대로 있을 때만 준다
pub fn path_of(id: usize) -> Option<String> {
    let list = read().ok()??;
    list.into_iter().rev().find(|e| e.id == id && mark(&e.path).as_ref() == Some(&e.mark)).map(|e| e.path)
}

/// 뷰어가 PDF를 열 때 부른다. macOS에서는 묻지 않고 이어서 쓴다.
pub fn open(_owner: HWND, path: &str) -> usize {
    #[cfg(windows)]
    let keep = || !ask(_owner, "PDF 내용이 지난번과 다릅니다. 앞서 쓴 판서를 이어서 쓸까요?\n새로 시작해도 앞서 쓴 판서는 지우지 않습니다. 원래 PDF를 다시 열면 나옵니다.", ["이어서 쓰기", "새로 시작"], false);
    #[cfg(target_os = "macos")]
    let keep = || true;
    find(path, keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk { dir: std::path::PathBuf, list: Vec<Entry>, ids: Vec<usize> }
    impl Desk {
        fn new(name: &str) -> Self {
            let dir = config::dir().join(name);
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self { dir, list: vec![], ids: vec![] }
        }
        fn at(&self, name: &str) -> String { self.dir.join(name).to_string_lossy().into_owned() }
        fn put(&self, name: &str, text: &str) { fs::write(self.at(name), text).unwrap(); }
        fn mv(&self, a: &str, b: &str) { fs::rename(self.at(a), self.at(b)).unwrap(); }
        fn open(&mut self, name: &str, keep: Option<bool>) -> Option<usize> {
            let path = self.at(name);
            let (at, base) = place(&path);
            let id = settle(&mut self.list, &at, base, &mark(&path).unwrap(), keep, &mut None);
            self.ids.extend(id);
            id
        }
        fn ink(&self, id: usize) {
            fs::create_dir_all(pages::folder(id)).unwrap();
            fs::write(pages::folder(id).join("1.json"), r#"{"version":1,"shapes":[{}],"faces":[]}"#).unwrap();
        }
    }
    impl Drop for Desk {
        fn drop(&mut self) {
            for id in &self.ids { let _ = fs::remove_dir_all(pages::folder(*id)); }
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_moved_file_keeps_its_ink() {
        let mut d = Desk::new("doc-moved");
        d.put("1강.pdf", "가");
        let one = d.open("1강.pdf", None).unwrap();
        assert_eq!(one, place(&d.at("1강.pdf")).1, "1.3까지 쓴 판서와 같은 번호");
        d.ink(one);
        d.mv("1강.pdf", "보관.pdf");
        assert_eq!(d.open("보관.pdf", None), Some(one));
        // 비운 자리에 온 다른 PDF는 새 문서다
        d.put("1강.pdf", "나");
        let two = d.open("1강.pdf", None).unwrap();
        assert_ne!(two, one);
        assert_eq!((d.open("1강.pdf", None), d.open("보관.pdf", None)), (Some(two), Some(one)));
    }

    #[test]
    fn a_copy_is_its_own_document() {
        let mut d = Desk::new("doc-copy");
        d.put("a.pdf", "가");
        let a = d.open("a.pdf", None).unwrap();
        d.ink(a);
        d.put("b.pdf", "가");
        let b = d.open("b.pdf", None).unwrap();
        assert_ne!(a, b);
        // 원본을 지우면 아직 쓰지 않은 사본이 판서를 이어받고, 이미 쓴 사본은 자기 것을 지킨다
        fs::remove_file(d.at("a.pdf")).unwrap();
        d.ink(b);
        assert_eq!(d.open("b.pdf", None), Some(b));
        fs::remove_dir_all(pages::folder(b)).unwrap();
        assert_eq!(d.open("b.pdf", None), Some(a));
    }

    #[test]
    fn a_changed_file_asks_once() {
        let mut d = Desk::new("doc-changed");
        d.put("a.pdf", "가");
        let a = d.open("a.pdf", None).unwrap();
        d.put("a.pdf", "나");
        assert_eq!(d.open("a.pdf", None), Some(a), "판서가 없으면 묻지 않는다");
        d.ink(a);
        d.put("a.pdf", "다");
        assert_eq!(d.open("a.pdf", None), None);
        assert_eq!((d.open("a.pdf", Some(true)), d.open("a.pdf", None)), (Some(a), Some(a)));
        d.put("a.pdf", "라");
        let new = d.open("a.pdf", Some(false)).unwrap();
        assert_ne!(new, a);
        assert_eq!(d.open("a.pdf", None), Some(new));
        // 앞서 쓰던 PDF가 다른 이름으로 돌아오면 그 판서가 나온다
        d.put("옛 자료.pdf", "다");
        assert_eq!(d.open("옛 자료.pdf", None), Some(a));
    }

    /// 두 PDF의 이름을 서로 바꿔도 판서가 따라간다
    #[test]
    fn swapped_files_keep_their_ink() {
        let mut d = Desk::new("doc-swap");
        for (n, t) in [("a.pdf", "가"), ("b.pdf", "나")] { d.put(n, t); }
        let [a, b] = ["a.pdf", "b.pdf"].map(|n| { let id = d.open(n, None).unwrap(); d.ink(id); id });
        d.mv("a.pdf", "c.pdf");
        d.mv("b.pdf", "a.pdf");
        d.mv("c.pdf", "b.pdf");
        assert_eq!((d.open("a.pdf", None), d.open("b.pdf", None)), (Some(b), Some(a)));
        assert_eq!((d.open("a.pdf", None), d.open("b.pdf", None)), (Some(b), Some(a)));
    }

    #[test]
    fn marks_see_both_ends_of_a_big_file() {
        let d = Desk::new("doc-mark");
        let mut big = vec![7u8; 3 << 20];
        let of = |b: &[u8]| { fs::write(d.at("big.pdf"), b).unwrap(); mark(&d.at("big.pdf")).unwrap() };
        let was = of(&big);
        assert_eq!(was, of(&big));
        *big.last_mut().unwrap() = 1;
        let end = of(&big);
        big[0] = 1;
        assert!(was != end && end != of(&big) && was != of(&big[1..]));
        assert_eq!(mark(&d.at("없음.pdf")), None);
    }

    /// 목록 파일을 거쳐도 같다. 1.3까지 쓰던 파일은 처음에 한 번 적는다
    #[test]
    fn the_list_is_saved() {
        let d = Desk::new("doc-list");
        d.put("a.pdf", "목록 가");
        let a = find(&d.at("a.pdf"), || unreachable!());
        d.ink(a);
        d.mv("a.pdf", "b.pdf");
        assert_eq!(find(&d.at("b.pdf"), || unreachable!()), a);
        d.put("b.pdf", "목록 나");
        assert_eq!(find(&d.at("b.pdf"), || true), a);
        d.put("b.pdf", "목록 다");
        let b = find(&d.at("b.pdf"), || false);
        assert!(b != a && find(&d.at("b.pdf"), || unreachable!()) == b);
        let _ = fs::remove_dir_all(pages::folder(a));
    }
}
