//! 색, 글꼴, 파일, 폴더를 고르는 시스템 대화상자. macOS용 `choose_*`는 `mac`에 있다.
use crate::*;

/// `i`번 색상 칸의 색을 바꾸고 그 색으로 쓴다.
pub unsafe fn pick_custom_color(a: &mut App, i: usize) {
    close_fly(a);
    take_keys();
    let color = choose_color(a.toolbar, a.palette[i]);
    give_back_keys();
    if let Some(c) = color {
        a.palette[i] = c;
        a.color = i;
        select::apply_style(a, true, false);
        save_palette(&a.palette);
        pen_if_idle(a);
    }
    a.refresh_toolbar();
}

pub fn open_capture_folder() {
    let dir = capture_dir();
    let _ = std::fs::create_dir_all(&dir);
    open_path(&dir);
}

pub unsafe fn pick_capture_dir(a: &mut App) {
    close_fly(a);
    take_keys();
    let path = choose_folder(a.toolbar, &capture_dir());
    give_back_keys();
    let Some(path) = path else { return };
    if config::save("capture_dir.txt", &path) { a.show_saved(); } else { warn(a.toolbar, "저장 폴더를 바꾸지 못했습니다."); }
}

/// 내장 PDF 뷰어를 판서 모니터에 띄운다. 뷰어는 자기 자신을 `--pdf`로 실행한 별도 프로세스다.
pub unsafe fn open_pdf(a: &mut App) {
    take_keys();
    // 골랐으면 돌려주지 않는다. 키보드를 갖고 있어야 새로 띄운 뷰어가 앞으로 나올 수 있다
    let Some(path) = choose_pdf(a.toolbar) else { return give_back_keys() };
    let r = a.monitors[a.mon_idx];
    let at = [(r.left + r.right) / 2, (r.top + r.bottom) / 2].map(|v| v.to_string());
    let viewer = std::env::current_exe().and_then(|me| {
        std::process::Command::new(me).arg("--pdf").arg(path).arg("--at").args(at).spawn()
    });
    if viewer.is_err() { warn(a.toolbar, "PDF 뷰어를 실행하지 못했습니다."); }
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::UI::Controls::Dialogs::*;

    pub fn until_null(s: &[u16]) -> String { String::from_utf16_lossy(s.split(|&c| c == 0).next().unwrap_or(s)) }

    pub unsafe fn choose_color(owner: HWND, c: [u8; 3]) -> Option<[u8; 3]> {
        static mut CUSTOM: [u32; 16] = [0x00ffffff; 16];
        let mut cc: CHOOSECOLORW = std::mem::zeroed();
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = owner;
        cc.rgbResult = rgb(c[0], c[1], c[2]);
        cc.lpCustColors = std::ptr::addr_of_mut!(CUSTOM) as *mut u32;
        cc.Flags = CC_RGBINIT | CC_FULLOPEN;
        if ChooseColorW(&mut cc) == 0 { return None; }
        let v = cc.rgbResult;
        Some([v as u8, (v >> 8) as u8, (v >> 16) as u8])
    }

    pub unsafe fn choose_font(owner: HWND, current: &str) -> Option<String> {
        let mut lf: LOGFONTW = std::mem::zeroed();
        for (to, c) in lf.lfFaceName.iter_mut().take(31).zip(current.encode_utf16()) { *to = c; }
        lf.lfHeight = -20;
        let mut cf: CHOOSEFONTW = std::mem::zeroed();
        cf.lStructSize = std::mem::size_of::<CHOOSEFONTW>() as u32;
        cf.hwndOwner = owner;
        cf.lpLogFont = &mut lf;
        cf.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_NOSIZESEL | CF_NOSTYLESEL | CF_NOSCRIPTSEL;
        (ChooseFontW(&mut cf) != 0).then(|| until_null(&lf.lfFaceName))
    }

    pub unsafe fn choose_pdf(owner: HWND) -> Option<String> { choose_path(owner, None) }

    pub unsafe fn choose_folder(owner: HWND, start: &std::path::Path) -> Option<String> {
        let _ = std::fs::create_dir_all(start);
        choose_path(owner, Some(start))
    }

    /// 탐색기 모양의 선택 창. `folder`가 있으면 거기서 시작해 폴더를, 없으면 PDF 파일을 고른다.
    unsafe fn choose_path(owner: HWND, folder: Option<&std::path::Path>) -> Option<String> {
        use windows::core::{w, HSTRING};
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, *};
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        // NOCHANGEDIR: 고른 폴더를 작업 폴더로 붙잡고 있으면 USB를 뺄 수 없다
        let mut opts = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR;
        if let Some(start) = folder {
            opts |= FOS_PICKFOLDERS;
            let _ = dlg.SetTitle(w!("캡처 저장 폴더 선택"));
            let _ = dlg.SetOkButtonLabel(w!("이 폴더 사용"));
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.as_os_str()), None) { let _ = dlg.SetFolder(&item); }
        } else {
            opts |= FOS_FILEMUSTEXIST;
            let _ = dlg.SetFileTypes(&[
                COMDLG_FILTERSPEC { pszName: w!("PDF 문서"), pszSpec: w!("*.pdf") },
                COMDLG_FILTERSPEC { pszName: w!("모든 파일"), pszSpec: w!("*.*") },
            ]);
        }
        dlg.SetOptions(opts).ok()?;
        dlg.Show(Some(windows::Win32::Foundation::HWND(owner as _))).ok()?;
        let p = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
