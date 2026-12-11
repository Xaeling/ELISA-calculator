// Windows 下以 release 编译时，不弹出黑色控制台窗口（子系统改为 windows）。
// 如果希望 debug 构建也不出现控制台，把下一行改成： #![windows_subsystem = "windows"]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! ELISACalc：ELISA 回归/拟合计算程序。
//!
//! 分层：
//! * `models` / `fitting` / `transform` — 纯计算（线性方程组、Levenberg–Marquardt、非线性方程求根），
//!   与任何 UI 框架无关，可单独测试；
//! * `export` — 把结果画成固定排版的 JPEG/PNG（自带排版引擎，不依赖窗口）；
//! * `app` — 应用状态与交互动作（`App` + `do_fit` / `do_export` / 反算…）；
//! * `ui` — Rune 界面：`view(&App, &mut Cx<App>) -> El` 现场生成整棵元素树。
//!
//! UI 层从 Slint 迁到 Rune 后，`App` 是唯一的状态源：视图只读它，事件只改它。

mod app;
mod export;
mod fitting;
mod models;
mod transform;
mod ui;

use rune::{AppSpec, ColorScheme, Key, KeyEvent, Titlebar, Tx};

use app::{App, Menu, View};

/// 中文字体随二进制一起打包（和旧版一样不依赖用户系统装了什么）
const FONT_REGULAR: &[u8] = include_bytes!("../ui/assets/MiSans-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../ui/assets/MiSans-Demibold.ttf");
fn main() {
    let mut spec = AppSpec::<App>::new(
        "ELISACalc 回归/拟合计算程序",
        (1120.0, 880.0),
        App::default,
        ui::view,
    );
    spec.min_size = Some((1020.0, 620.0));
    // 截图 / 自测用的命名场景：`cargo run -- --scene equation --snap a.png`
    spec.scenes = &[
        ("data", |_s| {}),
        ("fit", |s| s.seed_fit()),
        ("equation", |s| s.seed_equation()),
        ("calc", |s| s.seed_calc()),
        ("export", |s| s.seed_export()),
        // 展开模型下拉框，用来检查浮层贴不贴触发器、会不会被侧栏裁掉
        ("menu", |s: &mut App| {
            s.seed_fit();
            s.open_menu = Some(Menu::Model);
        }),
        // 导出面板靠近窗口底部：检查“下面放不下就翻到上面”
        ("menu-res", |s: &mut App| {
            s.seed_export();
            s.open_menu = Some(Menu::ExportRes);
        }),
        // 打开帮助浮层：检查它是否贴着【帮助】向上弹出、有没有把侧栏撑破
        ("help", |s: &mut App| {
            s.seed_fit();
            s.help_open = true;
        }),
    ];
    spec.fonts = &[FONT_REGULAR, FONT_SEMIBOLD];
    // 字体族名列表：MiSans 优先，缺字时回落到雅黑 / Noto
    spec.families = ("MiSans, MiSans VF, Microsoft YaHei, Noto Sans CJK SC", "ui-monospace");
    spec.poll = Some(poll);
    // 数据页上 Ctrl+V = 从剪贴板整列导入（焦点在输入框时优先由输入框自己粘贴）
    spec.on_key = Some(on_key);
    // 窗口 / 任务栏图标用 exe 里 id=1 的图标资源（build.rs 负责嵌入）
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    // 自绘标题栏：拿走系统标题栏，标题栏由 `ui::title_bar` 画（可拖动、双击最大化），
    // 缩放边、Aero Snap、Alt+Space 窗口菜单和最小化/最大化/关闭三个按钮仍由系统提供，
    // Rune 把三个按钮画在我们的标题栏右端，`Cx::chrome_insets()` 告诉视图它们占多宽。
    rune::App::new(spec)
        .titlebar(Titlebar::new(ui::TITLE_H))
        .run();
}

/// 每帧一次：让按钮的“完成”闪动按时消失；主题切换时把配色同步给窗口，
/// 自绘标题栏右端那三个系统按钮（Rune 画的）才有正确的深/浅底色。
fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let mut redraw = s.tick(now);
    if s.scheme_applied != s.theme_mode as i8 {
        s.scheme_applied = s.theme_mode as i8;
        tx.set_color_scheme(match s.theme_mode {
            1 => ColorScheme::Light,
            2 => ColorScheme::Dark,
            _ => ColorScheme::System,
        });
        redraw = true;
    }
    redraw
}

/// 全局快捷键：Ctrl/⌘+V 在数据页触发「从剪贴板导入」；Esc 收起下拉框与帮助浮层
fn on_key(s: &mut App, e: &KeyEvent, _tx: &mut Tx) -> bool {
    if e.key == Key::Escape {
        let menu = s.open_menu.take().is_some();
        let help = s.help_open;
        s.help_open = false;
        if menu || help {
            return true;
        }
    }
    if s.view == View::Data && e.is_command('v') {
        s.paste_table_from_clipboard();
        return true;
    }
    false
}
