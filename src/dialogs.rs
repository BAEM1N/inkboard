//! 파일과 폴더를 고르는 시스템 대화상자. macOS용 `choose_*`는 `mac`에 있다.
use crate::*;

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
