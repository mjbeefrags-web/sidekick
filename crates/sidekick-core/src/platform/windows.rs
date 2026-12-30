use std::{
    fs::File,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicIsize, Ordering},
    },
};

use async_trait::async_trait;
use tokio::{sync::oneshot, task::spawn_blocking};
use url::Url;
use windows::{
    Graphics::Capture::{GraphicsCaptureItem, GraphicsCapturePicker},
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND},
        Storage::FileSystem::{FILE_NAME_NORMALIZED, GetFinalPathNameByHandleW},
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::{
            Shell::{IInitializeWithWindow, ShellExecuteW},
            WindowsAndMessaging::{GetWindowTextW, GetWindowThreadProcessId, IsWindow, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};

use super::{Captured, Clipboard, PdfText, Platform, SystemStatus, WindowInfo, capture, credentials, recognise, status};
use crate::{CoreError, Result, secret::Secret};

/// The path Windows says an open file really has, with links resolved.
pub fn final_path(file: &File) -> Result<PathBuf> {
    let handle = HANDLE(file.as_raw_handle());
    let mut buffer = vec![0u16; 1024];
    loop {
        // SAFETY: the handle is open for the lifetime of `file` and the buffer length is passed.
        let n = unsafe { GetFinalPathNameByHandleW(handle, &mut buffer, FILE_NAME_NORMALIZED) } as usize;
        match n {
            0 => return Err(CoreError::system("That file couldn't be checked.")),
            n if n < buffer.len() => return Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..n]))),
            n => buffer.resize(n + 1, 0),
        }
    }
}

/// Executable name without extension, for example "chrome".
pub(super) fn process_name(pid: u32) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: the handle is closed on every path and the buffer length is passed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        named.ok()?;
    }
    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// What captures need from the window layer.
pub trait Shell: Send + Sync + 'static {
    fn run_on_ui_thread(&self, work: Box<dyn FnOnce() + Send>);
    /// A visible Sidekick window to own the picker.
    fn owner_window(&self) -> Option<isize>;
    /// While true, Sidekick's own windows stay open but are left out of any picture.
    fn set_capturing(&self, capturing: bool);
}

/// Ends the capture state however the capture ends.
struct Capturing(Arc<dyn Shell>);

impl Capturing {
    fn begin(shell: &Arc<dyn Shell>) -> Self {
        shell.set_capturing(true);
        Self(shell.clone())
    }
}

impl Drop for Capturing {
    fn drop(&mut self) {
        self.0.set_capturing(false);
    }
}

pub struct WindowsPlatform {
    shell: Arc<dyn Shell>,
    credential: String,
    /// Handle of the window in front before Sidekick opened. Only the handle is kept; its title is
    /// read when the user asks for it.
    active: AtomicIsize,
}

impl WindowsPlatform {
    pub fn new(shell: Arc<dyn Shell>, app: &str) -> Self {
        Self { shell, credential: format!("{app}/anthropic-api-key"), active: AtomicIsize::new(0) }
    }

    pub fn remember_active_window(&self, hwnd: isize) {
        self.active.store(hwnd, Ordering::Relaxed);
    }

    pub fn remembered_window(&self) -> Option<isize> {
        self.active_handle().ok()
    }

    fn active_handle(&self) -> Result<isize> {
        let hwnd = self.active.load(Ordering::Relaxed);
        // SAFETY: IsWindow accepts any value.
        if hwnd == 0 || !unsafe { IsWindow(Some(HWND(hwnd as *mut _))) }.as_bool() {
            return Err(CoreError::new(
                "no_active_window",
                "There's no earlier window to use. Open Sidekick with the shortcut while you're in another app.",
            ));
        }
        Ok(hwnd)
    }

    async fn capture(&self, item: GraphicsCaptureItem) -> Result<Captured> {
        let label = item
            .DisplayName()
            .map(|n| n.to_string_lossy())
            .ok()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Screen".into());
        // Gives Windows time to redraw without Sidekick or the picker.
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let frame = spawn_blocking(move || capture::grab(&item)).await;
        let frame = frame.map_err(|_| CoreError::system("The capture stopped unexpectedly."))??;
        let (image, text) = spawn_blocking(move || {
            // A capture is still useful to a model that can see if Windows can't read its text.
            let text = recognise::pixels_text(&frame.bgra, frame.width, frame.height).unwrap_or_default();
            capture::to_png(&frame.bgra, frame.width, frame.height, [2, 1, 0]).map(|image| (image, text))
        })
        .await
        .map_err(worker_failed)??;
        Ok(Captured { label, image, text })
    }
}

fn worker_failed(_: tokio::task::JoinError) -> CoreError {
    CoreError::system("That operation stopped unexpectedly.")
}

fn shell_open(target: &HSTRING) -> Result<()> {
    // SAFETY: both strings are valid and null-terminated. Values above 32 mean success.
    let code = unsafe { ShellExecuteW(None, w!("open"), target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if code.0 as usize > 32 { Ok(()) } else { Err(CoreError::system("Windows couldn't open that.")) }
}

#[async_trait]
impl Platform for WindowsPlatform {
    fn active_window(&self) -> Result<WindowInfo> {
        let hwnd = HWND(self.active_handle()? as *mut _);
        let mut buffer = [0u16; 512];
        let mut pid = 0;
        // SAFETY: the handle was just checked and stale handles only cause a failure result.
        let len = unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            GetWindowTextW(hwnd, &mut buffer)
        };
        Ok(WindowInfo {
            title: String::from_utf16_lossy(&buffer[..len.max(0) as usize]),
            app: process_name(pid).unwrap_or_else(|| "Unknown app".into()),
        })
    }

    async fn capture_active_window(&self) -> Result<Captured> {
        if !capture::supported() {
            return Err(CoreError::new("capture_failed", "This version of Windows doesn't support screen capture."));
        }
        let item = capture::item_for_window(self.active_handle()?)?;
        let _capturing = Capturing::begin(&self.shell);
        self.capture(item).await
    }

    async fn pick_and_capture(&self) -> Result<Option<Captured>> {
        if !capture::supported() {
            return Err(CoreError::new("capture_failed", "This version of Windows doesn't support screen capture."));
        }
        let owner = self.shell.owner_window().ok_or_else(|| CoreError::system("Open Sidekick first."))?;
        let _capturing = Capturing::begin(&self.shell);
        let (tx, rx) = oneshot::channel();
        self.shell.run_on_ui_thread(Box::new(move || {
            let mut tx = Some(tx);
            let opened = (|| -> windows::core::Result<()> {
                let picker = GraphicsCapturePicker::new()?;
                // SAFETY: the owner is a live window that belongs to this process.
                unsafe { picker.cast::<IInitializeWithWindow>()?.Initialize(HWND(owner as *mut _))? };
                let operation = picker.PickSingleItemAsync()?;
                let sender = tx.take();
                operation.when(move |picked| {
                    if let Some(tx) = sender {
                        // Closing the picker completes with no item, which surfaces as an error here.
                        let _ = tx.send(Ok(picked.ok()));
                    }
                })
            })();
            if let (Err(e), Some(tx)) = (opened, tx) {
                let _ = tx.send(Err(CoreError::from(e)));
            }
        }));
        let picked = rx.await.map_err(|_| CoreError::system("The capture picker couldn't open."))??;
        match picked {
            Some(item) => self.capture(item).await.map(Some),
            None => Ok(None),
        }
    }

    async fn image_text(&self, bytes: Vec<u8>) -> Result<String> {
        spawn_blocking(move || recognise::image_text(&bytes)).await.map_err(worker_failed)?
    }

    async fn pdf_text(&self, bytes: Vec<u8>) -> Result<PdfText> {
        spawn_blocking(move || recognise::pdf_text(&bytes)).await.map_err(worker_failed)?
    }

    async fn system_status(&self) -> Result<SystemStatus> {
        spawn_blocking(status::read).await.map_err(worker_failed)?
    }

    fn read_clipboard(&self) -> Result<Clipboard> {
        let mut c =
            arboard::Clipboard::new().map_err(|_| CoreError::system("The clipboard is in use by another app. Try again."))?;
        if let Ok(text) = c.get_text()
            && !text.trim().is_empty()
        {
            return Ok(Clipboard::Text(text));
        }
        match c.get_image() {
            Ok(i) => Ok(Clipboard::Image(capture::to_png(&i.bytes, i.width as u32, i.height as u32, [0, 1, 2])?)),
            Err(_) => Ok(Clipboard::Empty),
        }
    }

    fn write_clipboard(&self, text: &str) -> Result<()> {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text))
            .map_err(|_| CoreError::system("The clipboard is in use by another app. Try again."))
    }

    fn open_url(&self, url: &Url) -> Result<()> {
        shell_open(&HSTRING::from(url.as_str()))
    }

    fn open_file(&self, path: &Path) -> Result<()> {
        // Some apps don't accept the verbatim prefix.
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
        shell_open(&HSTRING::from_wide(wide.strip_prefix(prefix.as_slice()).unwrap_or(&wide)))
    }

    fn load_key(&self) -> Result<Option<Secret>> {
        credentials::load(&self.credential)
    }

    fn save_key(&self, key: &Secret) -> Result<()> {
        credentials::save(&self.credential, key)
    }

    fn delete_key(&self) -> Result<()> {
        credentials::delete(&self.credential)
    }
}
