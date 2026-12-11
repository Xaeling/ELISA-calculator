//! 基础控件：卡片、按钮、复选框、下拉框、文本输入、键值行。
//!
//! Rune 没有“组件 + 属性绑定”那一层：一个控件就是一段函数，入参是只读状态、
//! 返回拼好的 `El`，交互通过 `.on_press(|s: &mut App| ..)` 直接改状态。

use std::rc::Rc;

use rune::{
    Align, Color, El, LineCap, ScrollSpec, Shape, Side, Spring, SpringPair, TextStyle, Transition,
    canvas, col, el, row, text, text_input,
};
use rune::TextEdit;

use super::theme::{Pal, rgba8};
use crate::app::{App, Btn, Menu};

pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const MEDIUM: TextStyle = TextStyle::new(13.0, 500.0);
pub const TITLE: TextStyle = TextStyle::new(15.0, 600.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 400.0);
pub const SMALL_MEDIUM: TextStyle = TextStyle::new(12.0, 500.0);
pub const CAPTION: TextStyle = TextStyle::new(11.0, 500.0);
pub const MONO: TextStyle = TextStyle::new(12.0, 400.0).mono();

/// 段落小标题
pub fn section(p: &Pal, label: &str) -> El {
    text(label.to_string())
        .font(SMALL_MEDIUM)
        .color(p.dim)
        .max_lines(1)
}

/// 分隔线
pub fn sep(p: &Pal) -> El {
    el().h(1.0).w_full().fill(p.border)
}

/// 主/次按钮（不带行为，调用方接 `.on_press`）
pub fn button(p: &Pal, label: &str, primary: bool, enabled: bool, done: bool) -> El {
    let (fill, border, fg) = if done {
        (p.ok, p.ok, p.on_accent)
    } else if primary {
        (p.accent, p.accent, p.on_accent)
    } else {
        (p.input, p.border, p.text)
    };
    let mut b = el()
        .h(32.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .border(1.0, border)
        .fill(fill)
        .role("button")
        .label(label.to_string())
        .focusable(enabled);
    if enabled {
        b = b
            .hover(if primary || done { Color::WHITE.alpha(0.10) } else { p.hover })
            .press(if primary || done { Color::BLACK.alpha(0.12) } else { p.press })
            .press_scale(0.97);
    } else {
        b = b.opacity(0.55);
    }
    b.child(
        text(if done { format!("✓ {}", label) } else { label.to_string() })
            .font(MEDIUM)
            .color(fg)
            .max_lines(1)
            .a11y_hidden(),
    )
}

/// 小号次级按钮（表格底部那排）
pub fn small_button(p: &Pal, label: &str) -> El {
    el()
        .h(26.0)
        .px(10.0)
        .center()
        .radius(5.0)
        .border(1.0, p.border)
        .fill(p.input)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .hover(p.hover)
        .press(p.press)
        .press_scale(0.97)
        .child(text(label.to_string()).font(SMALL_MEDIUM).color(p.text).max_lines(1).a11y_hidden())
}

/// 文字链接式按钮（“清空”“删除”这类次要操作）
pub fn link_button(p: &Pal, label: &str, danger: bool) -> El {
    let c = if danger { p.bad } else { p.dim };
    text(label.to_string())
        .font(SMALL_MEDIUM)
        .color(c)
        .max_lines(1)
        .px(6.0)
        .py(4.0)
        .radius(4.0)
        .hover(p.hover)
        .press(p.press)
        .role("button")
        .label(label.to_string())
        .focusable(true)
}

/// 复选框：方框 + 勾（整个行可点）
pub fn checkbox(p: &Pal, label: &str, on: bool) -> El {
    let check = Shape::new().view_box(16.0, 16.0).line(
        [4.0, 8.5],
        [7.0, 11.5],
        1.8,
        LineCap::Round,
        p.on_accent,
    );
    let check = check.line([7.0, 11.5], [12.0, 4.5], 1.8, LineCap::Round, p.on_accent);
    let box_ = el()
        .size(16.0, 16.0)
        .radius(3.0)
        .border(1.0, if on { p.accent } else { p.border })
        .fill(if on { p.accent } else { p.input })
        .child(if on { canvas(check).size(16.0, 16.0) } else { el() });
    row()
        .gap(8.0)
        .center_y()
        .h(28.0)
        .focusable(true)
        .role("checkbox")
        .label(label.to_string())
        .checked(on)
        .hover(p.hover)
        .press(p.press)
        .child(box_)
        .child(text(label.to_string()).font(BODY).color(p.text).max_lines(1).a11y_hidden())
}

/// 下拉箭头：始终画一个朝下的三角，展开时旋转 180° 变成朝上（旋转走弹簧，不会硬跳）
pub fn chevron(p: &Pal, open: bool) -> El {
    let tri = vec![[0.0, 0.0], [10.0, 0.0], [5.0, 6.0]];
    canvas(Shape::new().view_box(10.0, 6.0).fill(tri, p.dim))
        .size(10.0, 6.0)
        .rotate(if open { std::f32::consts::PI } else { 0.0 })
        .rotate_motion(Spring::snappy(0.22, 0.0))
}

/// 下拉框的触发器。列表由 [`dropdown_menu`] 画在浮层里 —— 触发器不该把列表撑进流式布局，
/// 否则选项会把下面的内容往下推，看起来像“就地长出来”的一段文字。
pub fn dropdown(p: &Pal, s: &App, menu: Menu, label: &str, items: &[&str], current: usize) -> El {
    let open = s.open_menu == Some(menu);
    let current_label = items.get(current).copied().unwrap_or("");

    row()
        .key(menu.key())
        .h(30.0)
        .w_full()
        .px(9.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .border(1.0, if open { p.accent } else { p.border })
        .fill(p.input)
        .focusable(true)
        .role("combobox")
        .label(format!("{}：{}", label, current_label))
        .hover(p.hover)
        .on_press(move |s: &mut App| {
            s.open_menu = if s.open_menu == Some(menu) { None } else { Some(menu) };
        })
        .child(
            text(current_label.to_string())
                .font(BODY)
                .color(p.text)
                .grow(1.0)
                .max_lines(1)
                .a11y_hidden(),
        )
        .child(chevron(p, open))
}

/// 下拉框展开后的浮层：贴触发器的下沿弹出，下面放不下就翻到上面去，长列表在浮层内部滚动。
///
/// 必须挂在 `view()` 根节点上（`anchored*` 不参与裁剪，挂在侧栏里会被侧栏的裁剪矩形切掉）。
pub fn dropdown_menu(
    p: &Pal,
    menu: Menu,
    items: &[&str],
    current: usize,
    width: f32,
    pick: Rc<dyn Fn(&mut App, usize)>,
) -> El {
    let mut list = col().w_full().padding(3.0).gap(1.0);
    for (i, item) in items.iter().enumerate() {
        let sel = i == current;
        let f = pick.clone();
        list = list.child(
            el()
                .h(28.0)
                .w_full()
                .px(8.0)
                .center_y()
                .radius(4.0)
                .fill(if sel { p.accent_soft() } else { Color::TRANSPARENT })
                .hover(if sel { Color::TRANSPARENT } else { p.hover })
                .press(p.press)
                .focusable(true)
                .role("option")
                .label(item.to_string())
                .checked(sel)
                .on_press(move |s: &mut App| {
                    f(s, i);
                    s.open_menu = None;
                })
                .child(
                    text(item.to_string())
                        .font(BODY)
                        .color(if sel { p.accent } else { p.text })
                        .max_lines(1)
                        .a11y_hidden(),
                ),
        );
    }

    col()
        .key("dropdown-menu")
        .w(width)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(p.panel)
        .border(1.0, p.border)
        .shadow(8.0, 20.0, Color::BLACK.alpha(0.35))
        .anchored_fit(menu.key(), Side::Bottom, Align::Start, 4.0)
        .anchored_round()
        // 进场：从触发器方向滑出 4pt 并轻微放大，同时淡入；收起时反向退场。
        // 用 Rune 的 presence 过渡（默认 SETTLE 弹簧），不是硬切。
        .transition(
            Transition::offset(0.0, -4.0)
                .combined(Transition::scale(0.98))
                .springs(SpringPair::new(Spring::snappy(0.22, 0.0), Spring::snappy(0.16, 0.0))),
        )
        .child(
            col()
                .w_full()
                .min_h(0.0)
                .shrink()
                .scroll(ScrollSpec::default())
                .child(list),
        )
}

/// 点空白处收起下拉框用的全窗遮罩（几乎透明，只负责接收点击）
pub fn menu_scrim(p: &Pal, menu: Menu) -> El {
    el()
        .key("dropdown-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .anchored_backdrop(menu.key())
        .fill(p.bg.alpha(0.008))
        // 遮罩随列表一起淡入淡出
        .transition(Transition::opacity())
        .on_press(|s: &mut App| s.open_menu = None)
}

/// 单行文本输入。`label` 只用于无障碍名称（读屏软件念出来的内容），不显示。
///
/// 文本框自身就是那个文字节点，段落默认贴着内容区顶部排；只把高度定成 28 而不管留白，
/// 文字就会顶在上沿（看着像“没居中”）。这里把上下留白取成 (高度 − 行高) / 2，
/// 内容区正好等于行高，文字自然垂直居中。
pub fn input(p: &Pal, edit: &TextEdit, hint: &str) -> El {
    const H: f32 = 28.0;
    /// 13pt 字号 × 默认 1.25 行高
    const LINE_H: f32 = 13.0 * 1.25;
    text_input(edit, BODY)
        .h(H)
        .py((H - LINE_H) / 2.0)
        .px(8.0)
        .radius(5.0)
        .fill(p.input)
        .border(1.0, p.border)
        .color(p.text)
        .caret(p.accent, p.accent.alpha(0.22))
        .placeholder(hint.to_string(), p.dim.alpha(0.7))
        .label(hint.to_string())
        .single_line()
}

/// 只读单元格（表格里的拟合值 / 残差、反算结果）
pub fn readonly_cell(p: &Pal, value: String) -> El {
    el().h(28.0)
        .px(8.0)
        .center_y()
        .radius(5.0)
        .fill(p.readonly)
        .border(1.0, p.border.alpha(0.6))
        .child(text(value).font(BODY).color(p.text).max_lines(1))
}

/// 一行 “键 = 值”
pub fn kv(p: &Pal, key: String, value: String) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(text(key).font(SMALL).color(p.dim).w(110.0).max_lines(1))
        .child(text(value).font(BODY).color(p.text).grow(1.0))
}

/// R² 徽章：色块 + 文字 + 建议
pub fn badge(p: &Pal, label: String, color: [u8; 4], advice: &str) -> El {
    let c = rgba8(color);
    col()
        .gap(4.0)
        .px(10.0)
        .py(6.0)
        .radius(5.0)
        .fill(c.alpha(0.14))
        .border(1.0, c.alpha(0.35))
        .child(text(label).font(SMALL_MEDIUM).color(c).max_lines(1))
        .child(text(advice.to_string()).font(SMALL).color(p.dim))
}

/// 该按钮此刻是否显示“完成”闪动
pub fn is_done(s: &App, b: Btn) -> bool {
    s.flash == Some(b)
}

/// 灰色说明文字（可换行）
pub fn hint_text(p: &Pal, label: String) -> El {
    text(label).font(SMALL).color(p.dim).wrap()
}

