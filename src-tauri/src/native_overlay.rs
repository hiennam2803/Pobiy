use crate::SwingLine;
use std::{
    sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc::{self, Sender},
        Mutex, OnceLock,
    },
    thread,
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreatePen, DeleteObject, EndPaint, InvalidateRect, LineTo, MoveToEx,
            PatBlt, SelectObject, UpdateWindow, HGDIOBJ, BLACKNESS, PS_SOLID,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW, RegisterClassW,
            SetLayeredWindowAttributes, SetWindowPos, ShowWindow, TranslateMessage, WNDCLASSW,
            LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_COLORKEY, MSG, PM_REMOVE, SW_HIDE, SW_SHOWNA,
            SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_ERASEBKGND, WM_PAINT,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
            WS_POPUP,
        },
    },
};

enum Command {
    Show { x: i32, y: i32, width: i32, height: i32 },
    Draw(SwingLine),
    Hide,
    Exit,
}

static COMMANDS: OnceLock<Sender<Command>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static LINE: OnceLock<Mutex<Option<SwingLine>>> = OnceLock::new();

fn commands() -> &'static Sender<Command> {
    COMMANDS.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || run_overlay(rx));
        tx
    })
}

pub fn show(x: f64, y: f64, width: f64, height: f64) {
    let _ = commands().send(Command::Show {
        x: x.round() as i32,
        y: y.round() as i32,
        width: width.round() as i32,
        height: height.round() as i32,
    });
}

pub fn draw(mut line: SwingLine, scale: f64) {
    line.anchor_x *= scale;
    line.anchor_y *= scale;
    line.pet_x *= scale;
    line.pet_y *= scale;
    let _ = commands().send(Command::Draw(line));
}

pub fn hide() {
    if let Some(tx) = COMMANDS.get() {
        let _ = tx.send(Command::Hide);
    }
}

pub fn shutdown() {
    if let Some(tx) = COMMANDS.get() {
        let _ = tx.send(Command::Exit);
    }
}

fn run_overlay(rx: mpsc::Receiver<Command>) {
    let hwnd = match create_overlay_window() {
        Some(hwnd) => hwnd,
        None => {
            eprintln!("[POBIY] không tạo được native swing overlay");
            return;
        }
    };
    WINDOW.store(hwnd.0 as isize, Ordering::Release);

    loop {
        match rx.recv_timeout(Duration::from_millis(8)) {
            Ok(Command::Show { x, y, width, height }) => unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNA);
            },
            Ok(Command::Draw(line)) => {
                *LINE.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(line);
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    let _ = UpdateWindow(hwnd);
                }
            }
            Ok(Command::Hide) => {
                *LINE.get_or_init(|| Mutex::new(None)).lock().unwrap() = None;
                unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            }
            Ok(Command::Exit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }

        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    WINDOW.store(0, Ordering::Release);
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    WINDOW.store(0, Ordering::Release);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
    }
}

fn create_overlay_window() -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let instance = HINSTANCE(module.0);
        let class_name = w!("PobiyNativeSwingOverlay");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!(""),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(
            hwnd,
            COLORREF(0),
            255,
            LAYERED_WINDOW_ATTRIBUTES_FLAGS(LWA_COLORKEY.0),
        );
        Some(hwnd)
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut paint);
            let mut rect = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
            let _ = PatBlt(hdc, 0, 0, rect.right, rect.bottom, BLACKNESS);

            if let Some(line) = LINE.get().and_then(|line| *line.lock().unwrap()) {
                let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00_F5_F5_FF));
                let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                let _ = MoveToEx(hdc, line.anchor_x.round() as i32, line.anchor_y.round() as i32, None);
                let _ = LineTo(hdc, line.pet_x.round() as i32, line.pet_y.round() as i32);
                let _ = SelectObject(hdc, old_pen);
                let _ = DeleteObject(HGDIOBJ(pen.0));
            }

            let _ = EndPaint(hwnd, &paint);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
