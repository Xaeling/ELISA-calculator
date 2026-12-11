//! 三个页面：数据输入、回归方程、Y⇄X 反算。
//!
//! 旧版 Slint 用 `if root.view == N` + 一堆属性来驱动；这里改成三个普通函数，
//! 由 `view()` 按 `App::view` 选一个调用，页面内部直接读 `App` 的字段。

use rune::{Align, Color, El, LineCap, ScrollSpec, Shape, canvas, col, el, row, text};

use super::theme::Pal;
use super::widgets::{
    CAPTION, MEDIUM, MONO, SMALL, badge, button, input, is_done, kv, link_button, readonly_cell,
    section, small_button,
};
use crate::app::{App, Btn};

/// 数值列宽
const NUM_W: f32 = 132.0;

/// 空行提示 / 说明文字
fn hint(p: &Pal, label: String) -> El {
    text(label).font(SMALL).color(p.dim).wrap()
}

 /// ---------------- 数据输入 ----------------

pub fn page_data(s: &App, p: &Pal) -> El {
    let header = row()
        .w_full()
        .h(26.0)
        .gap(6.0)
        .center_y()
        .padding(6.0)
        .radius(4.0)
        .fill(p.tint)
        .child(cell("No.", 34.0, p))
        .child(cell("X（浓度/剂量）", NUM_W, p))
        .child(cell("Y（反应值）", NUM_W, p))
        .child(cell("Y 拟合", 0.0, p).grow(1.0))
        .child(cell("残差", 0.0, p).grow(1.0))
        .child(el().w(24.0));

    let mut table = col().w_full().gap(4.0).child(header);
    for (i, r) in s.rows.iter().enumerate() {
        let line = row()
            .w_full()
            .h(32.0)
            .gap(6.0)
            .center_y()
            .key(format!("row-{i}"))
            .child(text((i + 1).to_string()).font(SMALL).color(p.dim).w(34.0).align(Align::End))
            .child(
                input(p, &r.x, "X")
                    .w(NUM_W)
                    .on_edit(move |s: &mut App| &mut s.rows[i].x),
            )
            .child(
                input(p, &r.y, "Y")
                    .w(NUM_W)
                    .on_edit(move |s: &mut App| &mut s.rows[i].y),
            )
            .child(readonly_cell(p, r.fit.clone()).grow(1.0))
            .child(readonly_cell(p, r.resid.clone()).grow(1.0))
            .child(icon_x(p).on_press(move |s: &mut App| s.remove_row(i)));
        table = table.child(line);
    }

    col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text("数据输入")
                        .font(super::widgets::TITLE)
                        .color(p.text)
                        .max_lines(1),
                )
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(format!("{} 行", s.rows.len()))
                                .font(CAPTION)
                                .color(p.dim)
                                .max_lines(1),
                        )
                        .child(
                            button(
                                p,
                                "粘贴 / 导入数据",
                                true,
                                true,
                                is_done(s, Btn::Paste),
                            )
                            .on_press(|s: &mut App| s.paste_table_from_clipboard()),
                        ),
                ),
        )
        .child(hint(
            p,
            "在 Excel 里选中 X、Y 两列复制，点右上角『粘贴 / 导入数据』或直接按 Ctrl+V；拟合后自动出现 Y 拟合与残差。".to_string(),
        ))
        .child(table)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(small_button(p, "+ 5 行").on_press(|s: &mut App| s.add_rows()))
                .child(link_button(p, "清空数据", true).on_press(|s: &mut App| s.clear_all())),
        )
}

fn cell(label: &str, w: f32, p: &Pal) -> El {
    let t = text(label.to_string()).font(CAPTION).color(p.dim).max_lines(1);
    if w > 0.0 { t.w(w) } else { t.grow(1.0) }
}

fn icon_x(p: &Pal) -> El {
    let shape = Shape::new()
        .view_box(12.0, 12.0)
        .line([3.5, 3.5], [8.5, 8.5], 1.4, LineCap::Round, p.dim)
        .line([8.5, 3.5], [3.5, 8.5], 1.4, LineCap::Round, p.dim);
    el()
        .size(24.0, 24.0)
        .center()
        .radius(4.0)
        .hover(p.hover)
        .press(p.press)
        .focusable(true)
        .role("button")
        .label("删除该行")
        .child(canvas(shape).size(12.0, 12.0))
}

/// ---------------- 回归方程 ----------------

pub fn page_equation(s: &App, p: &Pal) -> El {
    let mut body = col().w_full().padding(14.0).gap(10.0);

    if s.result.is_none() {
        body = body
            .child(
                text("回归方程")
                    .font(super::widgets::TITLE)
                    .color(p.text)
                    .max_lines(1),
            )
            .child(hint(
                p,
                "还没有结果：先在【数据输入】录入数据，再点左侧『回归/拟合』。".to_string(),
            ));
        return body;
    }

    let meta = s.meta.as_ref();
    let name = meta.map(|m| m.name.clone()).unwrap_or_default();
    let model = s.model();

    body = body
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(if name.trim().is_empty() { "回归方程".to_string() } else { name })
                        .font(super::widgets::TITLE)
                        .color(p.text)
                        .max_lines(1),
                )
                .child(
                    text(model.label())
                        .font(CAPTION)
                        .color(p.dim)
                        .px(8.0)
                        .py(3.0)
                        .radius(4.0)
                        .fill(p.tint)
                        .max_lines(1),
                ),
        )
        // 方程
        .child(
            el()
                .w_full()
                .padding(12.0)
                .radius(4.0)
                .fill(p.tint)
                .border(1.0, p.border)
                .child(text(s.equation.clone()).font(MEDIUM).color(p.accent).wrap()),
        );

    if s.badge.is_some() || !s.stats.is_empty() {
        let mut stat = col().w_full().gap(6.0).child(section(p, "统计"));
        if !s.stats.is_empty() {
            stat = stat.child(
                el()
                    .w_full()
                    .padding(10.0)
                    .radius(4.0)
                    .fill(p.panel)
                    .border(1.0, p.border)
                    .child(text(s.stats.clone()).font(MONO).color(p.text).max_lines(2)),
            );
        }
        if let Some((label, color, advice)) = &s.badge {
            stat = stat.child(badge(p, label.clone(), *color, advice));
        }
        body = body.child(stat);
    }

    if !s.params.is_empty() {
        let mut ps = col().w_full().gap(4.0).child(section(p, "参数"));
        for (k, v) in &s.params {
            ps = ps.child(kv(p, k.clone(), v.clone()));
        }
        body = body.child(ps);
    }
    if !s.extras.is_empty() {
        let mut es = col().w_full().gap(4.0).child(section(p, "附加信息"));
        for (k, v) in &s.extras {
            es = es.child(kv(p, k.clone(), v.clone()));
        }
        body = body.child(es);
    }
    if !s.notes.is_empty() {
        body = body.child(
            el()
                .w_full()
                .padding(10.0)
                .radius(4.0)
                .fill(p.warn.alpha(0.10))
                .border(1.0, p.warn.alpha(0.35))
                .child(text(s.notes.clone()).font(SMALL).color(p.warn).wrap()),
        );
    }

    // 残差表
    if !s.table.is_empty() {
        let head = row()
            .w_full()
            .h(24.0)
            .gap(6.0)
            .center_y()
            .padding(4.0)
            .fill(p.tint)
            .radius(4.0)
            .child(cell("No.", 32.0, p))
            .child(cell("X", 0.0, p).grow(1.0))
            .child(cell("Y 实测", 0.0, p).grow(1.0))
            .child(cell("Y 拟合", 0.0, p).grow(1.0))
            .child(cell("残差", 0.0, p).grow(1.0));
        let mut tb = col().w_full().gap(2.0).child(section(p, "残差表")).child(head);
        for (i, (no, x, y, yh, r)) in s.table.iter().enumerate() {
            tb = tb.child(
                row()
                    .w_full()
                    .h(24.0)
                    .gap(6.0)
                    .center_y()
                    .padding(4.0)
                    .fill(if i % 2 == 0 { Color::TRANSPARENT } else { p.input })
                    .child(text(no.clone()).font(SMALL).color(p.dim).w(32.0))
                    .child(num(x.clone(), p))
                    .child(num(y.clone(), p))
                    .child(num(yh.clone(), p))
                    .child(num(r.clone(), p)),
            );
        }
        body = body.child(tb);
    }

    // 完整结果文本（可选中复制）
    let toggle = if s.show_result_text { "收起完整结果文本" } else { "展开完整结果文本" };
    body = body.child(
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(link_button(p, toggle, false).on_press(|s: &mut App| {
                s.show_result_text = !s.show_result_text
            }))
            .child(
                link_button(p, "复制结果", false).on_press(|s: &mut App| s.copy_result()),
            ),
    );
    if s.show_result_text {
        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .radius(4.0)
                .fill(p.readonly)
                .border(1.0, p.border)
                .child(text(s.text.clone()).font(MONO).color(p.text).wrap().selectable(true)),
        );
    }
    body
}

fn num(value: String, p: &Pal) -> El {
    text(value).font(SMALL).color(p.text).align(Align::End).grow(1.0).max_lines(1)
}

/// ---------------- Y ⇄ X 反算 ----------------

pub fn page_calc(s: &App, p: &Pal) -> El {
    let has = s.result.is_some();
    row()
        .w_full()
        .h(505.0)
        .padding(14.0)
        .gap(10.0)
        .child(calc_card(s, p, true, has))
        .child(calc_card(s, p, false, has))
}

fn calc_card(s: &App, p: &Pal, y_side: bool, has: bool) -> El {
    let rows = if y_side { &s.yx } else { &s.xy };
    let title = if y_side { "由 Y 计算 X" } else { "由 X 计算 Y" };
    let (in_label, out_label) = if y_side { ("输入 Y", "结果 X") } else { ("输入 X", "结果 Y") };

    let tool: &[(&str, fn(&mut App))] = if y_side {
        &[("批量计算", |s| s.do_yx_calc()), ("粘贴 Y 列", |s| s.paste_calc_rows(true))]
    } else {
        &[("批量计算", |s| s.do_xy_calc()), ("粘贴 X 列", |s| s.paste_calc_rows(false))]
    };

    let head = row()
        .w_full()
        .h(26.0)
        .gap(6.0)
        .center_y()
        .padding(6.0)
        .radius(4.0)
        .fill(p.tint)
        .child(cell("No.", 30.0, p))
        .child(cell(in_label, 0.0, p).grow(1.0))
        .child(cell(out_label, 0.0, p).grow(1.0))
        .child(cell("备注", 0.0, p).grow(1.0));

    let mut list = col().w_full().gap(3.0).child(head);
    for (i, r) in rows.iter().enumerate() {
        let line = row()
            .w_full()
            .h(30.0)
            .gap(6.0)
            .center_y()
            .key(format!("calc-{}-{i}", if y_side { "y" } else { "x" }))
            .child(text((i + 1).to_string()).font(SMALL).color(p.dim).w(30.0).align(Align::End));
        let line = if y_side {
            line.child(
                input(p, &r.input, "Y")
                    .grow(1.0)
                    .on_edit(move |s: &mut App| &mut s.yx[i].input),
            )
        } else {
            line.child(
                input(p, &r.input, "X")
                    .grow(1.0)
                    .on_edit(move |s: &mut App| &mut s.xy[i].input),
            )
        };
        list = list.child(
            line.child(readonly_cell(p, r.output.clone()).grow(1.0))
                .child(
                    text(r.note.clone())
                        .font(SMALL)
                        .color(if r.note.is_empty() { p.dim } else { p.warn })
                        .grow(1.0)
                        .max_lines(2),
                ),
        );
    }

    let mut tools = row().w_full().gap(8.0).center_y();
    for (label, f) in tool {
        tools = tools.child(small_button(p, label).on_press(*f));
    }
    if y_side {
        tools = tools.child(
            small_button(p, "复制 X 列").on_press(|s: &mut App| s.copy_calc_results(true)),
        );
    } else {
        tools = tools.child(
            small_button(p, "复制 Y 列").on_press(|s: &mut App| s.copy_calc_results(false)),
        );
    }
    tools = tools
        .child(small_button(p, "+ 5 行").on_press(move |s: &mut App| s.add_calc_rows(y_side)))
        .child(link_button(p, "清空", true).on_press(move |s: &mut App| s.clear_calc(y_side)));

    col()
        .grow(1.0)
        .h_full()
        .gap(8.0)
        .padding(10.0)
        .radius(4.0)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text(title.to_string()).font(MEDIUM).color(p.text).max_lines(1))
                .child(
                    text(if has { "已拟合" } else { "未拟合" })
                        .font(CAPTION)
                        .color(if has { p.ok } else { p.dim })
                        .max_lines(1),
                ),
        )
        .child(el().h(2.0).w_full().fill(if has { p.accent } else { p.border }))
        .child(tools)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(hint(
            p,
            if y_side {
                "填 Y（反应值）→ 得到 X（浓度/剂量）；也支持整列从 Excel 粘进来。".to_string()
            } else {
                "填 X（浓度/剂量）→ 得到 Y（反应值）；超出数据范围的会标注外推。".to_string()
            },
        ))
}