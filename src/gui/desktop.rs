use super::*;
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::{
    Foundation::*, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*,
};
use winreg::{RegKey, enums::*};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const KEY: &str = "CleanUpPortable";
fn command() -> Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}
pub fn startup() -> Result<bool> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN)?;
    match key.get_value::<String, _>(KEY) {
        Ok(v) => Ok(v == command()?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
pub fn set_start(enabled: bool) -> Result<()> {
    let key =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE | KEY_READ)?;
    if enabled {
        if key.get_raw_value(KEY).is_ok() && !startup()? {
            return Err(cleanup::invalid(
                "Já existe uma entrada de outra instalação.",
            ));
        }
        key.set_value(KEY, &command()?)
    } else if startup()? {
        key.delete_value(KEY)
    } else {
        Ok(())
    }
}
pub fn existing() -> bool {
    // The process retains the named mutex until exit. Never close another process.
    unsafe {
        let name = windows_sys::core::w!("Local\\Max13713.CleanUp.3");
        let mutex = CreateMutexW(std::ptr::null(), 0, name);
        if mutex.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        CloseHandle(mutex);
        for _ in 0..30 {
            let hwnd = FindWindowW(std::ptr::null(), windows_sys::core::w!("CleanUp"));
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return true;
            }
            std::thread::sleep(Duration::from_millis(50))
        }
        true
    }
}
fn make_tray() -> std::result::Result<TrayIcon, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    for (id, title) in [
        ("open", "Abrir"),
        ("history", "Histórico"),
        ("settings", "Configurações"),
        ("scan", "Analisar (simulação)"),
        ("exit", "Encerrar por completo"),
    ] {
        menu.append(&MenuItem::with_id(id, title, true, None))?;
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png"))?;
    let icon = tray_icon::Icon::from_rgba(icon.rgba, icon.width, icon.height)?;
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(true)
        .with_icon(icon)
        .with_tooltip("CleanUp")
        .build()?)
}
#[derive(Default)]
pub struct Desktop {
    tray: Option<TrayIcon>,
    events: Option<mpsc::Receiver<String>>,
    exit: bool,
    started: bool,
    pub startup: bool,
}
impl App {
    pub(crate) fn native_options(&mut self, mut vp: ViewportBuilder) -> Option<ViewportBuilder> {
        if self.settings.single && existing() {
            return None;
        }
        if self.settings.remember
            && let Some([x, y, w, h]) = self.settings.window
        {
            vp = vp.with_inner_size([w.clamp(900., 3000.), h.clamp(600., 2000.)]);
            if x >= 0.
                && y >= 0.
                && x < unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32 - 100.
                && y < unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32 - 60.
            {
                vp = vp.with_position([x, y])
            }
        }
        Some(vp)
    }
    pub(super) fn desktop_tick(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if !self.desktop.started {
            self.desktop.started = true;
            match startup() {
                Ok(v) => self.desktop.startup = v,
                Err(e) => self.message = e.to_string(),
            }
            if self.settings.minimized {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
            }
            let (tx, rx) = mpsc::channel();
            self.desktop.events = Some(rx);
            let wake = ctx.clone();
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd = frame
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                    _ => None,
                });
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let _ = tx.send(e.id.0);
                // Hidden windows may not receive repaint events until restored.
                if let Some(hwnd) = hwnd {
                    unsafe {
                        ShowWindowAsync(hwnd as HWND, SW_RESTORE);
                    }
                }
                wake.request_repaint()
            }));
        }
        if self.settings.tray && self.desktop.tray.is_none() {
            match make_tray() {
                Ok(icon) => self.desktop.tray = Some(icon),
                Err(e) => {
                    self.message = format!("Bandeja indisponível: {e}");
                    self.settings.tray = false;
                    self.persist()
                }
            }
        }
        if !self.settings.tray {
            self.desktop.tray = None
        }
        if let Some(action) = self.desktop.events.as_ref().and_then(|q| q.try_recv().ok()) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            if action == "exit" {
                self.desktop.exit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            } else if self.outcome.is_none() && self.work.is_none() && self.editor.is_none() {
                match action.as_str() {
                    "history" => {
                        self.page = 4;
                        self.category = 4
                    }
                    "settings" => {
                        self.page = 4;
                        self.category = 0
                    }
                    "scan" => self.start(ctx, Mode::default()),
                    _ => (),
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.work.is_some() {
                self.desktop.exit = false;
                return;
            }
            if self.settings.remember
                && let Some((p, s)) = ctx.input(|i| {
                    let v = i.viewport();
                    Some((v.outer_rect?.min, v.inner_rect?.size()))
                })
            {
                self.settings.window = Some([p.x, p.y, s.x, s.y]);
                self.persist()
            }
            if self.desktop.tray.is_some() && !self.desktop.exit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        }
    }
}
