//! Rune 版界面：整棵树由 `view(&App, &mut Cx<App>)` 现场生成。
//!
//! 布局沿用旧版：顶部标题 → 左侧操作栏（264pt）→ 右侧内容（页面 + 绘图 + 导出）→ 底部状态栏。

pub mod pages;
pub mod plot;
pub mod theme;
pub mod widgets;

use std::rc::Rc;

use rune::{
    Align, Color, Cx, El, ScrollSpec, Side, Spring, SpringPair, TextStyle, Transition, col, el, row,
    spacer, text,
};

use crate::app::{App, Menu, View};
use crate::export;
use crate::models;
use crate::transform::Transform;

use theme::Pal;
use widgets::{
    CAPTION, MEDIUM, SMALL, SMALL_MEDIUM, button, checkbox, dropdown, dropdown_menu, hint_text,
    input, is_done, link_button, menu_scrim, section, sep,
};

/// 左侧操作栏宽度
const SIDE_W: f32 = 268.0;
/// 右下导出面板宽度
const EXPORT_W: f32 = 236.0;
/// 自绘标题栏高度（`main.rs` 里 `Titlebar::new` 必须用同一个值）
pub const TITLE_H: f32 = 38.0;
/// Windows 标题栏三个系统按钮的宽度（缩放 / 最大化 / 关闭），交给 Rune 画在我们的标题栏上
const CAPTION_W: f32 = 46.0;

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let p = Pal::new(dark);
    // 系统按钮实际占的宽度（Windows 上是 3 × 46）；headless 截图里宿主不上报，按同一数值留白
    let caption = cx.chrome_insets().trailing;
    let caption = if caption > 0.0 { caption } else { CAPTION_W * 3.0 };

    let mut root = col()
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(title_bar(s, &p, caption))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(10.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(8.0)
                        .child(side_panel(s, &p))
                        .child(main_area(s, &p)),
                )
                .child(status_bar(s, &p)),
        );

    // 浮层挂在根节点：先铺一层点空白即收起的遮罩，再把内容画在它上面。
    // （挂在侧栏里会被侧栏的圆角裁剪切掉，`anchored*` 必须放在裁剪区外面）
    if let Some(menu) = s.open_menu {
        root = root.child(menu_scrim(&p, menu));
    }
    if s.help_open {
        root = root.child(help_scrim(&p));
    }
    if let Some(menu) = s.open_menu {
        if let Some(layer) = menu_layer(s, &p, menu) {
            root = root.child(layer);
        }
    }
    if s.help_open {
        root = root.child(help_popover(&p));
    }
    root
}


/// 当前展开的那个下拉框：选项、当前项、浮层宽度、选中后怎么改状态
fn menu_layer(s: &App, p: &Pal, menu: Menu) -> Option<El> {
    let (items, current, width): (Vec<&'static str>, usize, f32) = match menu {
        Menu::Model => (
            models::Model::ALL.iter().map(|m| m.label()).collect(),
            s.model,
            SIDE_W - 20.0,
        ),
        Menu::XTransform => (
            Transform::ALL.iter().map(|t| t.label()).collect(),
            s.x_tf,
            SIDE_W - 20.0,
        ),
        Menu::YTransform => (
            Transform::ALL.iter().map(|t| t.label()).collect(),
            s.y_tf,
            SIDE_W - 20.0,
        ),
        Menu::Theme => (vec!["跟随系统", "浅色", "深色"], s.theme_mode, SIDE_W - 20.0),
        Menu::ExportFormat => (vec!["JPEG", "PNG"], s.fmt_idx, EXPORT_W - 20.0),
        Menu::ExportRes => (
            export::RES_PRESETS.iter().map(|(_, n)| *n).collect(),
            s.res_idx,
            EXPORT_W - 20.0,
        ),
    };
    let pick: Rc<dyn Fn(&mut App, usize)> = match menu {
        Menu::Model => Rc::new(|s: &mut App, i: usize| s.model = i),
        Menu::XTransform => Rc::new(|s: &mut App, i: usize| s.x_tf = i),
        Menu::YTransform => Rc::new(|s: &mut App, i: usize| s.y_tf = i),
        Menu::Theme => Rc::new(|s: &mut App, i: usize| s.theme_mode = i),
        Menu::ExportFormat => Rc::new(|s: &mut App, i: usize| s.fmt_idx = i),
        Menu::ExportRes => Rc::new(|s: &mut App, i: usize| s.res_idx = i),
    };
    Some(dropdown_menu(p, menu, &items, current, width, pick))
}

/// 自绘标题栏：窗口不再有系统标题栏（`Titlebar::new(TITLE_H)`），这条带子既是标题，
/// 也是拖动窗口的把手（`.window_drag()`）——按下拖动移动窗口，双击最大化/还原，
/// 右键弹系统窗口菜单，都由系统接管；三个系统按钮由 Rune 画在右端，所以右侧留出
/// `caption` 宽度，别把文字塞到按钮底下。缩放仍走系统窗口边框。
fn title_bar(s: &App, p: &Pal, caption: f32) -> El {
    col()
        .w_full()
        .shrink()
        .child(
            row()
                .w_full()
                .h(TITLE_H)
                .pl(14.0)
                .pr(caption + 8.0)
                .gap(10.0)
                .center_y()
                .window_drag()
                .child(
                    text("ELISACalc")
                        .font(TextStyle::new(14.0, 600.0))
                        .color(p.accent)
                        .max_lines(1),
                )
                .child(
                    text("回归 / 拟合计算")
                        .font(CAPTION)
                        .color(p.dim)
                        .max_lines(1),
                )
                .child(spacer())
                .child(
                    text(if s.has_result() { "已有拟合结果" } else { "等待数据" })
                        .font(CAPTION)
                        .color(if s.has_result() { p.ok } else { p.dim })
                        .max_lines(1),
                ),
        )
        .child(el().w_full().h(1.0).fill(p.border))
}

fn status_bar(s: &App, p: &Pal) -> El {
    el()
        .w_full()
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(4.0)
        .border(1.0, p.border)
        .fill(p.panel)
        .child(
            text(s.status.clone())
                .font(SMALL)
                .color(p.dim)
                .max_lines(1)
                .wrap(),
        )
}

// ---------------- 左侧操作栏 ----------------

fn nav(p: &Pal, label: &str, active: bool) -> El {
    el()
        .h(32.0)
        .grow(1.0)
        .center()
        .radius(6.0)
        .border(1.0, if active { p.accent } else { p.border })
        .fill(if active { p.accent_soft() } else { p.input })
        .hover(if active { Color::TRANSPARENT } else { p.hover })
        .press(p.press)
        .press_scale(0.97)
        .focusable(true)
        .role("tab")
        .label(label.to_string())
        .checked(active)
        .child(
            text(label.to_string())
                .font(MEDIUM)
                .color(if active { p.accent } else { p.text })
                .max_lines(1)
                .a11y_hidden(),
        )
}

fn side_panel(s: &App, p: &Pal) -> El {
    let models = models::Model::ALL.iter().map(|m| m.label()).collect::<Vec<_>>();
    let transforms = Transform::ALL.iter().map(|t| t.label()).collect::<Vec<_>>();

    let nav_row1 = row()
        .w_full()
        .gap(6.0)
        .child(nav(p, "数据输入", s.view == View::Data).on_press(|s: &mut App| {
            s.view = View::Data;
            s.open_menu = None;
        }))
        .child(nav(p, "回归方程", s.view == View::Equation).on_press(|s: &mut App| {
            s.view = View::Equation;
            s.open_menu = None;
        }));
    // 反算页两侧（由 Y 算 X / 由 X 算 Y）合成一个入口：进去后两列并排，各填各的
    let nav_row2 = row()
        .w_full()
        .gap(6.0)
        .child(nav(p, "由函数计算", s.view == View::Calc).on_press(|s: &mut App| {
            s.view = View::Calc;
            s.open_menu = None;
        }));

    let blank_row = if s.blank_on {
        input(p, &s.blank, "本底：0.05 或 0.05,0.06,0.07").on_edit(|s: &mut App| &mut s.blank)
    } else {
        el()
            .h(28.0)
            .w_full()
            .px(8.0)
            .center_y()
            .radius(5.0)
            .fill(p.readonly)
            .border(1.0, p.border.alpha(0.5))
            .child(
                text("勾选后填写本底读数（支持多个取均值）")
                    .font(SMALL)
                    .color(p.dim.alpha(0.7))
                    .max_lines(1),
            )
    };

    let mut panel = col()
        .w(SIDE_W)
        .h_full()
        .min_h(0.0)
        .padding(10.0)
        .gap(8.0)
        .radius(4.0)
        .border(1.0, p.border)
        .fill(p.panel)
        .child(nav_row1)
        .child(nav_row2)
        .child(sep(p))
        .child(section(p, "数据名称"))
        .child(input(p, &s.data_name, "如：IL-6 标准曲线").on_edit(|s: &mut App| &mut s.data_name))
        .child(section(p, "模型"))
        .child(dropdown(p, s, Menu::Model, "模型", &models, s.model))
        .child(hint_text(p, s.model().formula().to_string()))
        .child(section(p, "X 转换"))
        .child(dropdown(p, s, Menu::XTransform, "X 转换", &transforms, s.x_tf))
        .child(section(p, "Y 转换"))
        .child(dropdown(p, s, Menu::YTransform, "Y 转换", &transforms, s.y_tf))
        .child(checkbox(p, "扣除本底", s.blank_on).on_press(|s: &mut App| s.blank_on = !s.blank_on))
        .child(blank_row)
        .child(checkbox(p, "对数 X 轴", s.log_x).on_press(|s: &mut App| {
            s.log_x = !s.log_x;
            if s.has_result() {
                s.do_fit();
            }
        }))
        .child(section(p, "主题"))
        .child(dropdown(p, s, Menu::Theme, "主题", &["跟随系统", "浅色", "深色"], s.theme_mode))
        .child(sep(p))
        .child(
            button(p, "回归 / 拟合", true, true, is_done(s, crate::app::Btn::Fit))
                .w_full()
                .on_press(|s: &mut App| s.do_fit()),
        )
        .child(
            button(p, "复制结果", false, s.has_result(), is_done(s, crate::app::Btn::Copy))
                .w_full()
                .on_press(|s: &mut App| s.copy_result()),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    link_button(p, "帮助", false)
                        .key("help-btn")
                        .grow(1.0)
                        .on_press(|s: &mut App| s.help_open = !s.help_open),
                )
                .child(
                    link_button(p, "清空", true)
                        .grow(1.0)
                        .on_press(|s: &mut App| s.clear_all()),
                ),
        );

    panel
}

/// 帮助浮层的内容：贴着【帮助】按钮向上弹出，不占侧栏高度，所以再长也不会把侧栏撑破。
/// 文案按现在这版界面写（三个页面、粘贴按钮、由函数计算、导出目录）。
fn help_popover(p: &Pal) -> El {
    let steps: [(&str, &str); 5] = [
        (
            "① 填数据",
            "Excel 里选 X、Y 两列复制，点数据页右上『粘贴 / 导入数据』，或直接 Ctrl+V。多于 20 行点『+ 5 行』。",
        ),
        (
            "② 选模型",
            "常规标准曲线用『直线回归』；四参数 / 五参数 Logistic 用于免疫检测。X / Y 转换、扣除本底、对数 X 轴都在左侧栏。",
        ),
        (
            "③ 拟合",
            "点『回归 / 拟合』，右侧画曲线；【回归方程】页给出方程、参数、R² 可信度与残差表。",
        ),
        (
            "④ 反算",
            "进【由函数计算】：左列由 Y 求 X，右列由 X 求 Y，整列粘贴后『批量计算』，『复制结果』可直接贴回 Excel。",
        ),
        (
            "⑤ 出图",
            "右下角选格式与分辨率，点『导出图片』，文件存到 exe 同目录（ELISA曲线_<名称>_<时间>.jpg）。",
        ),
    ];

    let mut c = col()
        .key("help-popover")
        .w(336.0)
        .padding(12.0)
        .gap(9.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(p.panel)
        .border(1.0, p.border)
        .shadow(12.0, 28.0, Color::BLACK.alpha(0.35))
        .anchored_fit("help-btn", Side::Top, Align::Start, 6.0)
        .anchored_round()
        .transition(
            Transition::offset(0.0, 4.0)
                .combined(Transition::scale(0.98))
                .springs(SpringPair::new(
                    Spring::snappy(0.22, 0.0),
                    Spring::snappy(0.16, 0.0),
                )),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("使用说明").font(MEDIUM).color(p.accent).max_lines(1))
                .child(
                    link_button(p, "关闭", false).on_press(|s: &mut App| s.help_open = false),
                ),
        );
    for (title, body) in steps {
        c = c.child(
            col()
                .w_full()
                .gap(2.0)
                .child(text(title).font(SMALL_MEDIUM).color(p.text).max_lines(1))
                .child(text(body.to_string()).font(SMALL).color(p.dim).wrap()),
        );
    }
    c.child(sep(p)).child(
        text("Ctrl+V 粘贴（焦点在单元格里时只贴该格）· Esc 收起下拉框与帮助")
            .font(CAPTION)
            .color(p.dim.alpha(0.85))
            .wrap(),
    )
}

/// 点空白处收起帮助用的全窗遮罩
fn help_scrim(p: &Pal) -> El {
    el()
        .key("help-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .anchored_backdrop("help-btn")
        .fill(p.bg.alpha(0.008))
        .transition(Transition::opacity())
        .on_press(|s: &mut App| s.help_open = false)
}

// ---------------- 右侧内容 ----------------

fn main_area(s: &App, p: &Pal) -> El {
    let page = match s.view {
        View::Data => pages::page_data(s, p),
        View::Equation => pages::page_equation(s, p),
        View::Calc => pages::page_calc(s, p),
    };

    col()
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .child(
            el()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .radius(4.0)
                .border(1.0, p.border)
                .fill(p.panel)
                .clip_rounded(4.0)
                .child(
                    col()
                        .w_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(page),
                ),
        )
        .child(
            row()
                .w_full()
                .h(336.0)
                .gap(8.0)
                .child(plot_card(s, p))
                .child(export_panel(s, p)),
        )
}

fn plot_card(s: &App, p: &Pal) -> El {
    col()
        .grow(1.0)
        .h_full()
        .padding(10.0)
        .gap(6.0)
        .radius(4.0)
        .border(1.0, p.border)
        .fill(p.panel)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("回归曲线").font(MEDIUM).color(p.text).max_lines(1))
                .child(
                    text(if s.log_x { "X 轴：log10" } else { "X 轴：线性" })
                        .font(CAPTION)
                        .color(p.dim)
                        .max_lines(1),
                ),
        )
        .child(row().w_full().h_full().center().child(plot::plot_area(s, p)))
}

fn export_panel(s: &App, p: &Pal) -> El {
    let fmts = ["JPEG", "PNG"];
    let res: Vec<&str> = export::RES_PRESETS.iter().map(|(_, n)| *n).collect();

    let mut c = col()
        .w(EXPORT_W)
        .h_full()
        .padding(10.0)
        .gap(6.0)
        .radius(4.0)
        .border(1.0, p.border)
        .fill(p.panel)
        .child(text("导出曲线图片").font(MEDIUM).color(p.text).max_lines(1))
        .child(section(p, "格式"))
        .child(dropdown(p, s, Menu::ExportFormat, "格式", &fmts, s.fmt_idx))
        .child(section(p, "分辨率"))
        .child(dropdown(p, s, Menu::ExportRes, "分辨率", &res, s.res_idx))
        .child(
            button(p, "导出图片", true, s.has_result(), is_done(s, crate::app::Btn::Export))
                .w_full()
                .on_press(|s: &mut App| s.do_export()),
        )
        .child(hint_text(
            p,
            "含方程、参数、统计、残差说明；保存到程序所在目录（ELISA曲线_*.jpg）。".to_string(),
        ));

    if let Some(name) = &s.export_saved {
        c = c.child(
            el()
                .w_full()
                .padding(8.0)
                .radius(4.0)
                .fill(p.ok.alpha(0.12))
                .border(1.0, p.ok.alpha(0.35))
                .child(text(format!("已保存：{}", name)).font(SMALL).color(p.ok).wrap()),
        );
    }
    c
}

// 让 `Align` 的导入在页面模块之外也可用（部分运行时装在其它模块里）
const _: Option<Align> = None;
