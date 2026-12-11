//! Windows 原生窗口操作：无边框窗口的**居中**、**原生八向缩放**与**拖动**。
//!
//! ## 为什么必须用 Win32
//!
//! `no-frame: true` 后，Slint 只能提供「鼠标在窗口内的坐标」。若据此自己
//! `set_position()` 移动窗口，窗口一动该坐标就被**抵消回原值**，下一帧算出位移为 0
//! → 窗口回弹 → 表现为拖动时**持续闪烁/抖动**。这是坐标反馈循环，纯 Slint 层无解。
//!
//! 正确做法是把按下事件交给 Windows 自己处理：
//!
//! ```text
//! ReleaseCapture();
//! SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);          // 移动
//! SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTLEFT / HTTOPLEFT, 0);  // 八向缩放
//! ```
//!
//! `DefWindowProc` 随即进入原生的移动/缩放模态循环 —— 与拖动原生标题栏完全一致，
//! 平滑、不闪烁。
//!
//! ## 缩放为什么要「补样式 + 接管命中测试」
//!
//! winit 对无边框窗口会主动**去掉** `WS_THICKFRAME`（`WS_SIZEBOX`），并且
//! 用 `WM_NCCALCSIZE` 把客户区撑满整个窗口 —— 于是 `DefWindowProc` 的默认
//! `WM_NCHITTEST` 永远返回 `HTCLIENT`，窗口边缘既没有缩放光标、也拖不动。
//!
//! 所以这里做两件事：
//!   1. `SetWindowLongPtrW(GWL_STYLE, style | WS_THICKFRAME)` + `SWP_FRAMECHANGED`
//!      —— 让系统认为这是一扇「可缩放」的窗口（DWM 还会顺带补上投影）；
//!   2. 子类化窗口过程（`GWLP_WNDPROC`，winit 用的是**窗口类**过程，链式安全），
//!      只拦 `WM_NCHITTEST`：保存 `DefWindowProc` 的其余行为不变，在窗口外侧
//!      8 DIP 的一圈返回 `HTLEFT/HTTOP/...`，其余仍交还原过程。
//!
//! 因为 `WM_NCCALCSIZE` 仍由 winit 处理（客户区=整窗），所以**外观完全不变**：
//! 没有原生标题栏、没有可见边框，只是边缘多了一圈「可抓取」的命中区。
//! `WM_GETMINMAXINFO` 也由 winit 依据 Slint 的 `min-width/min-height` 处理，
//! 因此拖到最小尺寸会被系统钳住，不会把布局拖坏。
//!
//! ## 两个必须知道的细节
//!
//! 1. **取原过程要退到「窗口类过程」**：winit 用 `RegisterWindowClass` 的类过程实现
//!    `public_window_callback`，从没给窗口设置过实例过程，于是
//!    `GetWindowLongPtrW(GWLP_WNDPROC)` 读出来是 **0**。此时必须用
//!    `GetClassLongPtrW(GCLP_WNDPROC)` 取类过程作为链式目标 —— 否则会误判成
//!    "拿不到原过程"而放弃子类化，表现为边缘完全拖不动。
//! 2. **`ui.show()` 之后窗口还不存在**：Slint 只是标记可见，真正的 HWND 要等
//!    事件循环第一次迭代才创建。所以 `setup()` 需要由 `main.rs` 用短定时器**重试**，
//!    并且以「命中测试是否真的装上」作为成功判据。
//!
//! 这里**手写 FFI**，不引入第三方 crate：`user32` / `dwmapi` 均为系统 DLL，
//! 不影响「单文件免安装」，也不带来额外许可与版本兼容风险。

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;

pub type Hwnd = usize;

// ---- 常量 ----

const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const WM_NCHITTEST: u32 = 0x0084;

const GWL_STYLE: i32 = -16;
const GWLP_WNDPROC: i32 = -4;
const GCLP_WNDPROC: i32 = -24;

const WS_THICKFRAME: u32 = 0x0004_0000;

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;

const MONITOR_DEFAULTTONEAREST: u32 = 2;
const SPI_GETWORKAREA: u32 = 0x0030;

/// 边缘命中区宽度（DIP）。Windows 自己用的是 SM_CXSIZEFRAME + SM_CXPADDEDBORDER
/// （100% 缩放下约 8px），这里取 8 DIP 并按 DPI 换算。
const RESIZE_BAND_DIP: i32 = 8;

/// 右上角「自绘窗口按钮条」的宽度（DIP）：3 个 46px 按钮 = 138px。
///
/// 顶部缩放带要在这段 x 区间里让位 —— 否则点「关闭」按钮最上面几个像素会被系统
/// 当成「抓上边框」，变成纵向缩放而不是关闭。Windows 自己的做法是把标题栏整体
/// 下移到边框之下，这里等价于：只把「上边框」在该区间内让给客户区（右边框、
/// 右上角仍保留，因为它们落在按钮条之外的 11px 留白里）。
const CAPTION_STRIP_DIP: i32 = 138;

/// 移动窗口（标题栏）
pub const HTCAPTION: usize = 2;
// 八向缩放命中码
pub const HTLEFT: usize = 10;
pub const HTRIGHT: usize = 11;
pub const HTTOP: usize = 12;
pub const HTTOPLEFT: usize = 13;
pub const HTTOPRIGHT: usize = 14;
pub const HTBOTTOM: usize = 15;
pub const HTBOTTOMLEFT: usize = 16;
pub const HTBOTTOMRIGHT: usize = 17;

// ---- Ctrl+V 接管用到的常量 ----
const WM_KEYDOWN: u32 = 0x0100;
const VK_CONTROL: i32 = 0x11;
const VK_V: usize = 0x56;
const CF_UNICODETEXT: u32 = 13;

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    flags: u32,
}

#[link(name = "user32")]
extern "system" {
    #[allow(dead_code)]
    fn EnumWindows(cb: unsafe extern "system" fn(Hwnd, isize) -> i32, param: isize) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
    fn SendMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn IsZoomed(hwnd: Hwnd) -> i32;
    fn ReleaseCapture() -> i32;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn GetClassLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn CallWindowProcW(prev: isize, hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn SetWindowPos(
        hwnd: Hwnd,
        insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn GetWindowRect(hwnd: Hwnd, out: *mut Rect) -> i32;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn MonitorFromWindow(hwnd: Hwnd, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, out: *mut Rect, win_ini: u32) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    // ---- Ctrl+V 接管用 ----
    fn GetKeyState(vk: i32) -> i16;
    fn OpenClipboard(owner: Hwnd) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Hwnd;
    fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(handle: Hwnd) -> *mut u16;
    fn GlobalUnlock(handle: Hwnd) -> i32;
}

// ---- 句柄缓存 ----

static CACHE: OnceLock<std::sync::Mutex<Hwnd>> = OnceLock::new();
static FIND_PID: AtomicIsize = AtomicIsize::new(0);
static FIND_TITLE: std::sync::atomic::AtomicPtr<u16> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static FIND_RESULT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// 这个窗口属于当前进程吗
unsafe fn owned_by_us(h: Hwnd) -> bool {
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid == std::process::id()
}

/// `EnumWindows` 回调：只挑「本进程 + 标题完全一致」的顶层窗口
unsafe extern "system" fn find_window_cb(h: Hwnd, _param: isize) -> i32 {
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    if pid as isize != FIND_PID.load(Ordering::Relaxed) {
        return 1; // 继续枚举
    }
    let want = FIND_TITLE.load(Ordering::Relaxed);
    if want.is_null() {
        return 0;
    }
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), 256) };
    if n <= 0 {
        return 1;
    }
    let n = n as usize;
    // 逐个 u16 比对（want 以 0 结尾）
    let mut i = 0usize;
    let ok = loop {
        let wc = unsafe { *want.add(i) };
        if wc == 0 {
            break i == n;
        }
        if i >= n || buf[i] != wc {
            break false;
        }
        i += 1;
    };
    if ok {
        FIND_RESULT.store(h, Ordering::Relaxed);
        return 0; // 找到，停止枚举
    }
    1
}

/// 子类化前的原窗口过程（winit 的）
static PREV_PROC: AtomicIsize = AtomicIsize::new(0);

/// 当前视图（0=数据输入 1=回归方程 2=反算）。由 Slint 侧切换视图时同步过来，
/// 用来决定 Ctrl+V 要不要接管（只在「数据输入」页接管，别抢别的页面的粘贴）。
static CURRENT_VIEW: AtomicIsize = AtomicIsize::new(0);
/// 多值数据块的粘贴回调（由 `main.rs` 注册；内部再抛回 Slint 事件循环）
static PASTE_HANDLER: OnceLock<Box<dyn Fn(String) + Send + Sync>> = OnceLock::new();

/// UTF-16 以 0 结尾
fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut v: Vec<u16> = std::ffi::OsStr::new(s).encode_wide().collect();
    v.push(0);
    v
}

/// 取窗口句柄：优先用缓存；缓存失效（窗口已销毁）时按标题重新查找
///
/// **必须限定在「本进程」范围内查找**：`FindWindowW` 只按标题匹配，如果用户
/// 开了两个实例（或上一次启动的进程还留着窗口），第二次启动就会把子类化
/// 装到**别人**的窗口上——`SetWindowLongPtrW` 跨进程无效，于是 Ctrl+V 接管、
/// 边缘缩放、最大化判定全部静默失灵。所以这里改成 `EnumWindows` +
/// `GetWindowThreadProcessId` 只认自己进程的窗口。
fn hwnd(title: &str) -> Option<Hwnd> {
    let m = CACHE.get_or_init(|| std::sync::Mutex::new(0));
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    if *g != 0 && unsafe { IsWindow(*g) } != 0 && unsafe { owned_by_us(*g) } {
        return Some(*g);
    }
    let w = wide(title);
    // 回调里拿不到闭包，只能走静态；EnumWindows 是同步调用，栈上的 w 在调用期间有效
    FIND_PID.store(std::process::id() as isize, Ordering::Relaxed);
    FIND_TITLE.store(w.as_ptr() as *mut u16, Ordering::Relaxed);
    FIND_RESULT.store(0, Ordering::Relaxed);
    unsafe { EnumWindows(find_window_cb, 0) };
    FIND_TITLE.store(std::ptr::null_mut(), Ordering::Relaxed);
    let h = FIND_RESULT.load(Ordering::Relaxed);
    *g = h;
    if h == 0 {
        None
    } else {
        Some(h)
    }
}

// ---- 命中测试子类化 ----

/// 计算某个屏幕坐标落在窗口的哪条边 / 哪个角上；不在边缘带内返回 0。
///
/// 只按「窗口矩形」判断，不依赖客户区 —— 因为客户区与窗口矩形是重合的
/// （winit 在 `WM_NCCALCSIZE` 里就是这么设的）。
unsafe fn hit_test_edge(h: Hwnd, x: i32, y: i32) -> usize {
    if IsZoomed(h) != 0 {
        // 最大化时没有可拖的边框（否则会把窗口从最大化状态拖变形）
        return 0;
    }
    let mut rc = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if GetWindowRect(h, &mut rc) == 0 {
        return 0;
    }
    let dpi = GetDpiForWindow(h) as i32;
    let band = if dpi > 0 {
        (RESIZE_BAND_DIP * dpi / 96).max(4)
    } else {
        RESIZE_BAND_DIP
    };

    let left = x >= rc.left && x < rc.left + band;
    let right = x < rc.right && x >= rc.right - band;
    // 顶部带要让开右上角的窗口按钮条（见 CAPTION_STRIP_DIP）；
    // 但最右侧 band 内的「右上角」例外 —— 那块在按钮条右侧的留白里，仍可斜向缩放。
    let strip = CAPTION_STRIP_DIP * dpi.max(96) / 96;
    let in_caption_strip = x >= rc.right - strip && x < rc.right - band;
    let top = y >= rc.top && y < rc.top + band && !in_caption_strip;
    let bottom = y < rc.bottom && y >= rc.bottom - band;

    match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => 0,
    }
}

// ---- Ctrl+V：把「多值数据块」从 Slint 手里抢过来 ----
//
// Slint 的 `TextInput` 自己实现 Ctrl+V：把剪贴板整段塞进当前单元格。从 Excel
// 复制的一片数据就会全挤进一个格子里。这里在窗口过程里提前判断内容形态，
// 命中「数值表格」就**吞掉按键**（返回 0，不往 winit 转发），再由回调把文本
// 交给 Rust 侧做智能解析。

/// 由 `main.rs` 在切换视图时同步（0=数据输入 1=回归方程 2=反算）
pub fn set_current_view(v: i32) {
    CURRENT_VIEW.store(v as isize, Ordering::Relaxed);
}

/// 注册「数据块粘贴」回调。回调内部应当只做**投递**（`invoke_from_event_loop`），
/// 不要在窗口过程里直接调 Slint API。
pub fn set_table_paste_handler(f: impl Fn(String) + Send + Sync + 'static) {
    let _ = PASTE_HANDLER.set(Box::new(f));
}

/// 读剪贴板纯文本（`CF_UNICODETEXT`，纯 Win32，不走 COM，可在窗口过程里安全调用）
fn clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        let mut out = None;
        let h = GetClipboardData(CF_UNICODETEXT);
        if h != 0 {
            let p = GlobalLock(h);
            if !p.is_null() {
                // 读到 UTF-16 的结尾 0；上限 1M 个字符，防止异常数据把界面卡住
                let mut len = 0usize;
                while len < (1 << 20) && *p.add(len) != 0 {
                    len += 1;
                }
                let s = std::slice::from_raw_parts(p, len);
                out = Some(String::from_utf16_lossy(s));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

/// 这段文本「像不像一块数值表格」？
///
/// 判据刻意保守，避免抢走普通文本的粘贴：
///   * 单行且没有制表符 → 不动（把一个数粘进单元格、或往『本底』里粘 `0.1,0.2,0.3` 都走原路径）；
///   * 其余情况要求**最后一行整行都是数字**（Excel 数据块必然如此，普通段落几乎不可能）。
fn looks_like_table(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 && !t.contains('\t') {
        return false;
    }
    let Some(last) = lines.last() else {
        return false;
    };
    let cells: Vec<&str> = if last.contains('\t') {
        last.split('\t').collect()
    } else if last.contains(';') {
        last.split(';').collect()
    } else if last.contains(',') {
        last.split(',').collect()
    } else {
        last.split_whitespace().collect()
    };
    let cells: Vec<&str> = cells
        .into_iter()
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .collect();
    !cells.is_empty() && cells.iter().all(|c| c.parse::<f64>().is_ok())
}

unsafe extern "system" fn subclass_proc(
    h: Hwnd,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if msg == WM_KEYDOWN
        && wparam == VK_V
        && unsafe { GetKeyState(VK_CONTROL) } < 0
        && CURRENT_VIEW.load(Ordering::Relaxed) == 0
    {
        // 只在「数据输入」页接管；其它页面的粘贴照常交给 Slint
        if let Some(cb) = PASTE_HANDLER.get() {
            if let Some(text) = clipboard_text() {
                if looks_like_table(&text) {
                    cb(text);
                    return 0; // 吞掉：Slint 收不到 Ctrl+V，就不会把整段塞进当前单元格
                }
            }
        }
    }
    if msg == WM_NCHITTEST {
        // lParam 低/高 16 位是**屏幕坐标**（有符号）
        let x = (lparam as i32 & 0xFFFF) as i16 as i32;
        let y = ((lparam as i32 >> 16) & 0xFFFF) as i16 as i32;
        let code = unsafe { hit_test_edge(h, x, y) };
        if code != 0 {
            return code as isize;
        }
    }
    let prev = PREV_PROC.load(Ordering::Relaxed);
    if prev == 0 {
        return 0;
    }
    unsafe { CallWindowProcW(prev, h, msg, wparam, lparam) }
}

// ---- 对外操作 ----

/// 一次性把窗口调整到「居中 + 可用原生缩放」的状态。
///
/// **注意时序**：`ui.show()` 只是把 Slint 窗口标记为可见，真正的 HWND 要等事件
/// 循环第一次迭代才创建 —— 因此这个方法在 `show()` 之后调用通常会「找不到窗口」，
/// 需要由调用方用短间隔定时器**重试**，直到返回 `true` 为止（见 `main.rs`）。
/// 只有「命中测试真正装上」才算成功，避免重试提前结束。
pub fn setup(title: &str) -> bool {
    let Some(h) = hwnd(title) else {
        return false;
    };
    let ok = make_resizable(h);
    if ok {
        center_on_work_area(h);
    }
    ok
}

/// 给无边框窗口补上 `WS_THICKFRAME`，并装上边缘命中测试。
///
/// winit 建窗时其实已带了 `WS_THICKFRAME`，但 `DefWindowProc` 的默认
/// `WM_NCHITTEST` 在「客户区=整窗」的窗口上并不会给出可拖拽的边框码，
/// 所以真正起作用的是后面的子类化，样式只是让系统把它当成可缩放窗口对待
/// （DWM 会顺带给上投影）。
fn make_resizable(h: Hwnd) -> bool {
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        if style & WS_THICKFRAME == 0 {
            SetWindowLongPtrW(h, GWL_STYLE, (style | WS_THICKFRAME) as isize);
            // FRAMECHANGED 让系统按新样式重算非客户区（包含 DWM 的投影）
            SetWindowPos(
                h,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
    install_hit_test(h)
}

/// 子类化窗口过程：只接管 `WM_NCHITTEST` 的边缘命中，其余原样转发。
fn install_hit_test(h: Hwnd) -> bool {
    let this: isize = subclass_proc as *const () as isize;
    unsafe {
        let current = GetWindowLongPtrW(h, GWLP_WNDPROC);
        if current == this {
            return true; // 已装过
        }
        // 注意：winit 用的是**窗口类**过程，从没设置过实例过程，
        // 所以 GWLP_WNDPROC 读出来是 0 —— 这种时候链式目标要取类过程
        // （`GetClassLongPtrW(GCLP_WNDPROC)`），直接放弃会导致子类化永远装不上。
        let prev = if current != 0 {
            current
        } else {
            GetClassLongPtrW(h, GCLP_WNDPROC)
        };
        if prev == 0 {
            return false;
        }
        PREV_PROC.store(prev, Ordering::Relaxed);
        SetWindowLongPtrW(h, GWLP_WNDPROC, this);
    }
    true
}

/// 把窗口居中到「它所在显示器的工作区」——`rcWork` 已排除任务栏
/// （以及 Windows 11 顶部/侧边停靠的 AppBar），所以不会被任务栏挡住。
fn center_on_work_area(h: Hwnd) {
    unsafe {
        let mut rc = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(h, &mut rc) == 0 {
            return;
        }
        let w = rc.right - rc.left;
        let hgt = rc.bottom - rc.top;
        if w <= 0 || hgt <= 0 {
            return; // 还没尺寸，交给下一帧（中心点无意义）
        }

        // 优先用窗口所在显示器的工作区；取不到再退到「主显示器工作区」
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect { left: 0, top: 0, right: 0, bottom: 0 },
            rc_work: Rect { left: 0, top: 0, right: 0, bottom: 0 },
            flags: 0,
        };
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let work = if mon != 0 && GetMonitorInfoW(mon, &mut mi) != 0 {
            mi.rc_work
        } else {
            let mut wr = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wr, 0) == 0 {
                return;
            }
            wr
        };

        let area_w = work.right - work.left;
        let area_h = work.bottom - work.top;
        let mut x = work.left + (area_w - w) / 2;
        let mut y = work.top + (area_h - hgt) / 2;
        // 窗口比工作区还大时也别让标题跑出屏幕
        if x < work.left {
            x = work.left;
        }
        if y < work.top {
            y = work.top;
        }
        SetWindowPos(
            h,
            0,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// 窗口当前是否处于**最大化**状态（`IsZoomed`，由系统说了算）。
///
/// 不用 `slint::Window::is_maximized()`：winit 后端在系统侧（Win+Up、双击标题栏、
/// Aero 贴边）改变状态时，Slint 层的这个值可能滞后一拍，导致「再点一下最大化按钮
/// 没反应」—— 因为读到的仍是「未最大化」，于是又发了一次「最大化」。
pub fn is_zoomed(title: &str) -> Option<bool> {
    let h = hwnd(title)?;
    Some(unsafe { IsZoomed(h) != 0 })
}

/// 切换最大化 / 还原：走系统自己的 `ShowWindow`，winit 会收到 `WM_SIZE` 重排布局，
/// `WM_NCCALCSIZE` 也会按 `rcWork` 把客户区裁到工作区（不留标题栏/边框的空隙）。
pub fn toggle_maximize(title: &str) -> bool {
    let Some(h) = hwnd(title) else {
        return false;
    };
    const SW_MAXIMIZE: i32 = 3;
    const SW_RESTORE: i32 = 9;
    let zoomed = unsafe { IsZoomed(h) != 0 };
    unsafe {
        ShowWindow(h, if zoomed { SW_RESTORE } else { SW_MAXIMIZE });
    }
    true
}

/// 开始拖动窗口（系统原生移动循环）。该调用是**同步**的，直到松开鼠标才返回。///
/// 当前版本没有使用它：拖动改由 Slint 侧按「屏幕位移」自己算（更跟手、跨平台），
/// 这里保留作为备用入口。
#[allow(dead_code)]
pub fn start_drag(title: &str) -> bool {
    let Some(h) = hwnd(title) else {
        return false;
    };
    unsafe {
        // 必须先释放可能存在的鼠标捕获，否则系统不会进入移动循环
        ReleaseCapture();
        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION, 0);
    }
    true
}

/// 开始缩放窗口边缘 / 角（系统原生缩放循环）。`code` 取 HTLEFT..HTBOTTOMRIGHT。
///
/// 当前版本没有使用它：缩放已经由 `WS_THICKFRAME` + `WM_NCHITTEST` 交给系统，
/// 用户直接在边缘按下即可进入原生缩放循环；这里保留作为备用入口。
#[allow(dead_code)]
pub fn start_resize(title: &str, code: usize) -> bool {
    if !(HTLEFT..=HTBOTTOMRIGHT).contains(&code) {
        return false;
    }
    let Some(h) = hwnd(title) else {
        return false;
    };
    unsafe {
        ReleaseCapture();
        SendMessageW(h, WM_NCLBUTTONDOWN, code, 0);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::looks_like_table;

    /// 单个数值：绝不能接管（用户就是要粘进某一个单元格）
    #[test]
    fn single_number_is_not_table() {
        assert!(!looks_like_table("3.14"));
        assert!(!looks_like_table("  12.5  "));
    }

    /// 单行的逗号列表：不接管（『本底』输入框支持 "0.1,0.2,0.3" 这种写法）
    #[test]
    fn single_line_comma_list_is_not_table() {
        assert!(!looks_like_table("0.1,0.2,0.3"));
    }

    /// 真正的数据块：接管
    #[test]
    fn data_block_is_table() {
        assert!(looks_like_table("1\t2\n3\t4"));
        assert!(looks_like_table("1.5\t2.5")); // 单行但带制表符
        assert!(looks_like_table("0.512\n2.345")); // 一列多行
    }

    /// 普通文字段落：即使有多行也不接管
    #[test]
    fn paragraph_is_not_table() {
        assert!(!looks_like_table("这是第一行文字\n这是最后一行 2024"));
        assert!(!looks_like_table("标准曲线\n请检查数据"));
    }
}

