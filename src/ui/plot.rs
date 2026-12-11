//! 曲线绘图：用 `Shape` 画网格、坐标框、拟合曲线和实测点，刻度文字用绝对定位的 `text`。
//!
//! 旧版是 Slint 画布 + 逐像素坐标；这里是同一套坐标（500×280、左 58、右 486、上 12、下 262），
//! 只是改成矢量图元：网格/坐标框用 `line`，曲线用 `stroke`，实测点用 7×7 的 `rect`。

use rune::{Align, El, LineCap, Shape, canvas, el, text};

use super::theme::Pal;
use super::widgets::CAPTION;
use crate::app::{App, PLOT_B, PLOT_H, PLOT_L, PLOT_R, PLOT_T, PLOT_W};

pub fn plot_area(s: &App, p: &Pal) -> El {
    let mut stack = el().size(PLOT_W, PLOT_H).key("plot");

    if let Some(plot) = &s.plot {
        let mut sh = Shape::new().view_box(PLOT_W, PLOT_H);
        for (x, _) in &plot.xticks {
            sh = sh.line([*x, PLOT_T], [*x, PLOT_B], 1.0, LineCap::Butt, p.grid);
        }
        for (y, _) in &plot.yticks {
            sh = sh.line([PLOT_L, *y], [PLOT_R, *y], 1.0, LineCap::Butt, p.grid);
        }
        sh = sh
            .line([PLOT_L, PLOT_T], [PLOT_R, PLOT_T], 1.0, LineCap::Butt, p.frame)
            .line([PLOT_L, PLOT_B], [PLOT_R, PLOT_B], 1.0, LineCap::Butt, p.frame)
            .line([PLOT_L, PLOT_T], [PLOT_L, PLOT_B], 1.0, LineCap::Butt, p.frame)
            .line([PLOT_R, PLOT_T], [PLOT_R, PLOT_B], 1.0, LineCap::Butt, p.frame);
        if plot.curve.len() >= 2 {
            sh = sh.stroke(plot.curve.clone(), 2.0, p.curve);
        }
        for d in &plot.dots {
            sh = sh.rect([d[0] - 3.5, d[1] - 3.5, 7.0, 7.0], p.dot);
        }

        stack = stack.child(
            el()
                .size(PLOT_W, PLOT_H)
                .fill(p.plot_bg)
                .radius(6.0)
                .border(1.0, p.border)
                .clip_rounded(6.0)
                .child(canvas(sh).size(PLOT_W, PLOT_H)),
        );

        for (y, label) in &plot.yticks {
            let at = (y - 8.0).clamp(PLOT_T - 4.0, PLOT_B - 12.0);
            stack = stack.child(
                text(label.clone())
                    .font(CAPTION)
                    .color(p.dim)
                    .w(50.0)
                    .align(Align::End)
                    .max_lines(1)
                    .absolute(2.0, at),
            );
        }
        for (x, label) in &plot.xticks {
            stack = stack.child(
                text(label.clone())
                    .font(CAPTION)
                    .color(p.dim)
                    .w(66.0)
                    .align(Align::Center)
                    .max_lines(1)
                    .absolute((x - 33.0).max(0.0), PLOT_B + 3.0),
            );
        }
    } else {
        stack = stack
            .child(
                el()
                    .size(PLOT_W, PLOT_H)
                    .fill(p.plot_bg)
                    .radius(6.0)
                    .border(1.0, p.border),
            )
            .child(
                text("录入数据后点击『回归/拟合』，曲线会画在这里")
                    .font(CAPTION)
                    .color(p.dim)
                    .w(PLOT_W)
                    .align(Align::Center)
                    .absolute(0.0, PLOT_H / 2.0 - 6.0),
            );
    }
    stack
}
