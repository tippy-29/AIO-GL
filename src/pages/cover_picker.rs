use eframe::egui;
use std::{path::PathBuf, sync::mpsc};

#[derive(Default)]
pub struct CoverPicker {
    pub path: Option<PathBuf>,
    preview: Option<egui::TextureHandle>,
    receiver: Option<mpsc::Receiver<Option<(PathBuf, egui::ColorImage)>>>,
}

impl CoverPicker {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.receiver {
            match rx.try_recv() {
                Ok(Some((path, image))) => {
                    self.preview = Some(ui.ctx().load_texture(
                        "custom-cover-preview",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.path = Some(path);
                    self.receiver = None;
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        ui.label("Cover artwork (optional)");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.receiver.is_none(), egui::Button::new("Browse…"))
                .clicked()
            {
                let (tx, rx) = mpsc::channel();
                let ctx = ui.ctx().clone();
                if std::thread::Builder::new()
                    .name("cover-picker".into())
                    .spawn(move || {
                        let result = browse().and_then(|path| {
                            let image = super::artwork::decode(&path)?;
                            Some((path, image))
                        });
                        let _ = tx.send(result);
                        ctx.request_repaint();
                    })
                    .is_ok()
                {
                    self.receiver = Some(rx);
                }
            }
            if self.path.is_some() && ui.button("Remove").clicked() {
                self.path = None;
                self.preview = None;
            }
        });
        if let Some(path) = &self.path {
            ui.label(path.file_name().unwrap_or_default().to_string_lossy());
        }
        if let Some(texture) = &self.preview {
            let size = texture.size_vec2();
            let scale = (120. / size.x).min(150. / size.y).min(1.);
            ui.image((texture.id(), size * scale));
        }
    }
}

#[cfg(windows)]
fn browse() -> Option<PathBuf> {
    use std::{ffi::c_void, os::windows::ffi::OsStringExt};
    #[repr(C)]
    struct OpenFileName {
        size: u32,
        owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        default_extension: *const u16,
        custom_data: isize,
        hook: *mut c_void,
        template: *const u16,
        reserved: *mut c_void,
        reserved_word: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(info: *mut OpenFileName) -> i32;
    }
    let filter: Vec<u16> = "Images\0*.jpg;*.jpeg;*.png\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Select cover artwork\0".encode_utf16().collect();
    let mut buffer = vec![0u16; 32768];
    // All pointed-to buffers remain alive for the duration of the dialog.
    let mut info: OpenFileName = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<OpenFileName>() as u32;
    info.filter = filter.as_ptr();
    info.file = buffer.as_mut_ptr();
    info.max_file = buffer.len() as u32;
    info.title = title.as_ptr();
    info.flags = 0x00080000 | 0x00001000 | 0x00000800;
    if unsafe { GetOpenFileNameW(&mut info) } == 0 {
        return None;
    }
    let end = buffer.iter().position(|&v| v == 0)?;
    Some(std::ffi::OsString::from_wide(&buffer[..end]).into())
}

#[cfg(target_os = "linux")]
fn browse() -> Option<PathBuf> {
    let output = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Select cover artwork",
            "--file-filter=Images | *.jpg *.jpeg *.png",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(path.trim_end_matches(['\r', '\n'])))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn browse() -> Option<PathBuf> {
    None
}
impl CoverPicker {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(windows)]
pub fn browse_folder() -> Option<PathBuf> {
    use std::{
        ffi::{c_void, OsString},
        os::windows::ffi::OsStringExt,
    };
    #[repr(C)]
    struct BrowseInfo {
        owner: *mut c_void,
        root: *const c_void,
        display_name: *mut u16,
        title: *const u16,
        flags: u32,
        callback: Option<unsafe extern "system" fn(*mut c_void, u32, isize, isize) -> i32>,
        param: isize,
        image: i32,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(info: *mut BrowseInfo) -> *mut c_void;
        fn SHGetPathFromIDListW(id: *const c_void, path: *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(ptr: *mut c_void);
    }
    let title: Vec<u16> = "Select installation folder\0".encode_utf16().collect();
    let mut display = [0u16; 260];
    let mut path = [0u16; 260];
    let mut info = BrowseInfo {
        owner: std::ptr::null_mut(),
        root: std::ptr::null(),
        display_name: display.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 0x0001 | 0x0040,
        callback: None,
        param: 0,
        image: 0,
    };
    // The shell owns the returned PIDL until it is released below.
    unsafe {
        let id = SHBrowseForFolderW(&mut info);
        if id.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(id, path.as_mut_ptr()) != 0;
        CoTaskMemFree(id);
        if !ok {
            return None;
        }
    }
    let end = path.iter().position(|v| *v == 0)?;
    Some(OsString::from_wide(&path[..end]).into())
}

#[cfg(target_os = "linux")]
pub fn browse_folder() -> Option<PathBuf> {
    let output = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            "--title=Select installation folder",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(path.trim_end_matches(['\r', '\n'])))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn browse_folder() -> Option<PathBuf> {
    None
}
