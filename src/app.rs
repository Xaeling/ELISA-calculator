//! 应用状态与业务逻辑：与 UI 完全解耦。
//!
//! Rune 的 UI 模型是「`&App` 只读 -> 生成元素树」+「鼠标/键盘事件里 `&mut App` 改状态」，
//! 所以这里把原来散落在 Slint 属性里的状态全部收进一个普通 struct：
//! 视图里只读它，回调里只改它，改完整棵树重新生成。

use rune::TextEdit;

use crate::export;
use crate::models::{self, FitResult, Model};
use crate::transform::Transform;

/// 当前页面
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// 数据输入
    Data,
    /// 回归方程
    Equation,
    /// 由 Y 算 X / 由 X 算 Y
    Calc,
}

/// 会带“完成”闪动的按钮
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    Fit,
    Copy,
    Export,
    Yx,
    Xy,
    Paste,
}

/// 展开中的下拉框（同一时刻只有一个）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Model,
    XTransform,
    YTransform,
    Theme,
    ExportFormat,
    ExportRes,
}

impl Menu {
    /// 触发器的元素 key：`anchored` 靠它找到下拉框该贴在哪
    pub fn key(self) -> &'static str {
        match self {
            Menu::Model => "menu-model",
            Menu::XTransform => "menu-x-tf",
            Menu::YTransform => "menu-y-tf",
            Menu::Theme => "menu-theme",
            Menu::ExportFormat => "menu-fmt",
            Menu::ExportRes => "menu-res",
        }
    }
}

/// 数据表的一行：X、Y 是可编辑输入，拟合值/残差是只读文本
pub struct Row {
    pub x: TextEdit,
    pub y: TextEdit,
    pub fit: String,
    pub resid: String,
}

impl Row {
    fn empty() -> Row {
        Row {
            x: TextEdit::new(""),
            y: TextEdit::new(""),
            fit: String::new(),
            resid: String::new(),
        }
    }

    fn from_pair(x: String, y: String) -> Row {
        Row {
            x: TextEdit::new(x),
            y: TextEdit::new(y),
            fit: String::new(),
            resid: String::new(),
        }
    }
}

/// 反算表格的一行
pub struct CalcRow {
    pub input: TextEdit,
    pub output: String,
    pub note: String,
}

impl CalcRow {
    fn empty() -> CalcRow {
        CalcRow { input: TextEdit::new(""), output: String::new(), note: String::new() }
    }
}

/// 导出图片需要、但 `FitResult` 里没有的元信息
pub struct Meta {
    pub name: String,
    pub model: Model,
    pub x_label: String,
    pub y_label: String,
    pub blank_note: String,
    pub log_x: bool,
    pub msgs: Vec<String>,
}

/// 绘图区已算好的坐标（逻辑像素，画布 500×280）
pub struct Plot {
    pub curve: Vec<[f32; 2]>,
    pub dots: Vec<[f32; 2]>,
    pub xticks: Vec<(f32, String)>,
    pub yticks: Vec<(f32, String)>,
}

/// 绘图区尺寸与边距（与旧版 Slint 画布一致）
pub const PLOT_W: f32 = 500.0;
pub const PLOT_H: f32 = 280.0;
pub const PLOT_L: f32 = 58.0;
pub const PLOT_R: f32 = PLOT_W - 14.0;
pub const PLOT_T: f32 = 12.0;
pub const PLOT_B: f32 = PLOT_H - 18.0;

/// 坐标轴格距：X 轴 50 一格，Y 轴 0.5 一格
const X_STEP: f64 = 50.0;
const Y_STEP: f64 = 0.5;
/// 默认表格行数
const DEFAULT_ROWS: usize = 20;
/// 导入/增加行后末尾额外保留的空行数
const TAIL_ROWS: usize = 3;
/// 反算表格默认行数
const CALC_ROWS: usize = 20;

pub struct App {
    pub view: View,
    pub data_name: TextEdit,
    pub model: usize,
    pub x_tf: usize,
    pub y_tf: usize,
    pub blank_on: bool,
    pub blank: TextEdit,
    pub log_x: bool,
    /// 0 = 跟随系统，1 = 浅色，2 = 深色
    pub theme_mode: usize,

    pub rows: Vec<Row>,

    pub result: Option<FitResult>,
    pub meta: Option<Meta>,
    /// 最近一次生成的完整结果文本（供“复制”）
    pub text: String,

    pub equation: String,
    pub stats: String,
    pub notes: String,
    /// R² 可信度徽章：(文字, 颜色, 建议)
    pub badge: Option<(String, [u8; 4], String)>,
    pub params: Vec<(String, String)>,
    pub extras: Vec<(String, String)>,
    /// 残差表：No. / X / Y实测 / Y拟合 / 残差
    pub table: Vec<(String, String, String, String, String)>,

    pub plot: Option<Plot>,

    pub yx: Vec<CalcRow>,
    pub xy: Vec<CalcRow>,

    pub fmt_idx: usize,
    pub res_idx: usize,
    pub export_saved: Option<String>,

    pub status: String,
    pub help_open: bool,
    pub open_menu: Option<Menu>,

    /// 按钮“刚才成功了”的闪动
    pub flash: Option<Btn>,
    pub flash_until: f64,
    pub now: f64,
    /// 是否把完整结果文本展开（回归方程页）
    pub show_result_text: bool,
    /// 已经同步给窗口的配色（0 跟随系统 / 1 浅色 / 2 深色），用来决定要不要调 Tx::set_color_scheme
    pub scheme_applied: i8,
}

impl Default for App {
    fn default() -> Self {
        App {
            view: View::Data,
            data_name: TextEdit::new("标准曲线"),
            model: 0,
            x_tf: 0,
            y_tf: 0,
            blank_on: false,
            blank: TextEdit::new(""),
            log_x: false,
            theme_mode: 0,
            rows: (0..DEFAULT_ROWS).map(|_| Row::empty()).collect(),
            result: None,
            meta: None,
            text: String::new(),
            equation: "（尚未拟合）".to_string(),
            stats: String::new(),
            notes: String::new(),
            badge: None,
            params: Vec::new(),
            extras: Vec::new(),
            table: Vec::new(),
            plot: None,
            yx: (0..CALC_ROWS).map(|_| CalcRow::empty()).collect(),
            xy: (0..CALC_ROWS).map(|_| CalcRow::empty()).collect(),
            fmt_idx: 0,
            res_idx: 2,
            export_saved: None,
            status: "就绪：录入 X（浓度/剂量）与 Y（反应值）后点击『回归/拟合』。".to_string(),
            help_open: false,
            open_menu: None,
            flash: None,
            flash_until: 0.0,
            now: 0.0,
            show_result_text: false,
            scheme_applied: -1,
        }
    }
}

impl App {
    // ---------------- 查询 ----------------

    pub fn model(&self) -> Model {
        Model::ALL.get(self.model).copied().unwrap_or(Model::Linear)
    }

    pub fn x_transform(&self) -> Transform {
        Transform::ALL.get(self.x_tf).copied().unwrap_or(Transform::None)
    }

    pub fn y_transform(&self) -> Transform {
        Transform::ALL.get(self.y_tf).copied().unwrap_or(Transform::None)
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.theme_mode {
            1 => false,
            2 => true,
            _ => system_dark,
        }
    }

    pub fn has_result(&self) -> bool {
        self.result.is_some()
    }

    // ---------------- 表格编辑 ----------------

    pub fn add_rows(&mut self) {
        for _ in 0..5 {
            self.rows.push(Row::empty());
        }
        self.status = "已增加 5 行。".to_string();
    }

    pub fn remove_row(&mut self, i: usize) {
        if self.rows.len() <= 1 || i >= self.rows.len() {
            return;
        }
        self.rows.remove(i);
        self.clear_results();
        self.status = "已删除该行，请重新拟合。".to_string();
    }

    pub fn clear_all(&mut self) {
        self.rows = (0..DEFAULT_ROWS).map(|_| Row::empty()).collect();
        self.clear_results();
        self.status = "已清除数据与结果。".to_string();
    }

    fn clear_results(&mut self) {
        self.result = None;
        self.meta = None;
        self.text.clear();
        self.equation = "（尚未拟合）".to_string();
        self.stats.clear();
        self.notes.clear();
        self.badge = None;
        self.params.clear();
        self.extras.clear();
        self.table.clear();
        self.plot = None;
        self.export_saved = None;
    }

    // ---------------- 拟合 ----------------

    pub fn do_fit(&mut self) {
        let model = self.model();
        let xtf = self.x_transform();
        let ytf = self.y_transform();
        let blank = if self.blank_on { parse_blank(&self.blank.text) } else { None };
        let name = self.data_name.text.clone();

        let mut msgs: Vec<String> = Vec::new();
        if self.blank_on && blank.is_none() {
            msgs.push("本底值为空或无法解析，本次未扣除本底。".to_string());
        }

        // 扣除本底 → 列转换
        let mut rows: Vec<(usize, f64, f64)> = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let sx = row.x.text.trim();
            let sy = row.y.text.trim();
            if sx.is_empty() && sy.is_empty() {
                continue;
            }
            if sx.is_empty() || sy.is_empty() {
                msgs.push(format!("第 {} 行 X 或 Y 为空，已跳过。", i + 1));
                continue;
            }
            let x: f64 = match sx.parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    msgs.push(format!("第 {} 行 X=\"{}\" 不是有效数字，已跳过。", i + 1, sx));
                    continue;
                }
            };
            let y: f64 = match sy.parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    msgs.push(format!("第 {} 行 Y=\"{}\" 不是有效数字，已跳过。", i + 1, sy));
                    continue;
                }
            };
            let y0 = y - blank.unwrap_or(0.0);
            let x2 = match xtf.apply(x) {
                Some(v) => v,
                None => {
                    msgs.push(format!(
                        "第 {} 行 X={} 无法进行“{}”转换，已剔除。",
                        i + 1,
                        models::fmt(x),
                        xtf.label()
                    ));
                    continue;
                }
            };
            let y2 = match ytf.apply(y0) {
                Some(v) => v,
                None => {
                    msgs.push(format!(
                        "第 {} 行 Y={} 无法进行“{}”转换，已剔除。",
                        i + 1,
                        models::fmt(y0),
                        ytf.label()
                    ));
                    continue;
                }
            };
            rows.push((i, x2, y2));
        }

        for row in &mut self.rows {
            row.fit.clear();
            row.resid.clear();
        }

        if rows.len() < model.min_points() {
            self.clear_results();
            self.status = format!(
                "有效数据点 {} 个，不足：“{}”至少需要 {} 个点。",
                rows.len(),
                model.label(),
                model.min_points()
            );
            return;
        }

        let data: Vec<(f64, f64)> = rows.iter().map(|(_, x, y)| (*x, *y)).collect();
        let Some(r) = models::fit(model, &data) else {
            self.clear_results();
            self.status = format!("拟合失败：{}", model.note());
            return;
        };

        for (i, x, y) in &rows {
            if let Some(v) = r.evaluator.eval(*x) {
                self.rows[*i].fit = models::fmt(v);
                self.rows[*i].resid = models::fmt(y - v);
            }
        }

        self.equation = r.equation.clone();
        self.params = r.params.iter().map(|(k, v)| (k.clone(), models::fmt(*v))).collect();
        self.extras = r.extra.clone();
        self.stats = format!(
            "n = {}    SSE = {}    RMSE = {}    R² = {:.6}",
            r.n,
            models::fmt(r.sse),
            models::fmt(r.rmse),
            r.r2
        );

        // R² 可信度标识：插值模型 R² 恒为 1，不代表拟合优度 → 不显示徽章
        self.badge = if model.is_interpolation() {
            None
        } else {
            let g = export::r2_grade(r.r2);
            let (_, bg) = export::r2_colors(g);
            Some((
                format!("{}  R² = {:.4}", export::r2_label(g, true), r.r2),
                bg,
                export::r2_advice(g, true).to_string(),
            ))
        };

        let mut note_lines = msgs.clone();
        note_lines.extend(r.notes.clone());
        if model.is_interpolation() {
            note_lines
                .push("该模型为插值（曲线严格通过每个数据点），R² 恒为 1，不用于评价拟合优度。".to_string());
        }
        self.notes = note_lines.join("  ");

        self.table = r
            .table
            .iter()
            .enumerate()
            .map(|(i, (x, y, yh))| {
                (
                    (i + 1).to_string(),
                    models::fmt(*x),
                    models::fmt(*y),
                    models::fmt(*yh),
                    models::fmt(y - yh),
                )
            })
            .collect();

        self.plot = Some(build_plot(&r, self.log_x));

        let text = self.result_text(&r, &msgs);
        self.text = text;
        self.meta = Some(Meta {
            name,
            model,
            x_label: xtf.symbol('X'),
            y_label: ytf.symbol('Y'),
            blank_note: match blank {
                Some(v) => format!("已扣除本底 {}", models::fmt(v)),
                None => "未扣除本底".to_string(),
            },
            log_x: self.log_x,
            msgs,
        });
        self.result = Some(r);

        self.status = format!(
            "拟合完成：{} 个数据点，模型 {}，R² = {:.6}",
            self.result.as_ref().map(|r| r.n).unwrap_or(0),
            model.label(),
            self.result.as_ref().map(|r| r.r2).unwrap_or(0.0)
        );
        self.mark_done(Btn::Fit);
    }

    fn result_text(&self, r: &FitResult, msgs: &[String]) -> String {
        let model = self.model();
        let xtf = self.x_transform();
        let ytf = self.y_transform();
        let blank = if self.blank_on { parse_blank(&self.blank.text) } else { None };

        let mut s = String::new();
        s.push_str("ELISACalc 回归/拟合计算结果\n");
        s.push_str(&format!("数据名称：{}\n", self.data_name.text));
        s.push_str(&format!("模型：{}\n", model.label()));
        s.push_str(&format!("公式：{}\n", model.formula()));
        s.push_str(&format!(
            "X 转换：{}；Y 转换：{}；扣除本底：{}\n",
            xtf.label(),
            ytf.label(),
            match blank {
                Some(v) => format!("是 ({})", models::fmt(v)),
                None => "否".to_string(),
            }
        ));
        s.push_str(&format!("拟合方程：{}\n", r.equation));
        for (k, v) in &r.params {
            s.push_str(&format!("  {} = {}\n", k, models::fmt(*v)));
        }
        for (k, v) in &r.extra {
            s.push_str(&format!("  {} = {}\n", k, v));
        }
        s.push_str(&format!(
            "统计：n = {}，SSE = {}，RMSE = {}，R² = {:.6}\n",
            r.n,
            models::fmt(r.sse),
            models::fmt(r.rmse),
            r.r2
        ));
        for m in msgs {
            s.push_str(&format!("提示：{}\n", m));
        }
        for m in &r.notes {
            s.push_str(&format!("提示：{}\n", m));
        }
        s.push_str("\nNo.\tX\tY实测\tY拟合\t残差\n");
        for (i, (x, y, yh)) in r.table.iter().enumerate() {
            s.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                i + 1,
                models::fmt(*x),
                models::fmt(*y),
                models::fmt(*yh),
                models::fmt(y - yh)
            ));
        }
        s
    }

    // ---------------- 复制 ----------------

    pub fn copy_result(&mut self) {
        let txt = if self.text.is_empty() { result_text_fallback(self) } else { self.text.clone() };
        if txt.is_empty() {
            self.status = "尚无结果可复制，请先拟合。".to_string();
            return;
        }
        if write_clipboard(&txt) {
            self.status = "结果已复制到剪贴板。".to_string();
            self.mark_done(Btn::Copy);
        } else {
            self.status = "复制失败：请到【回归方程(R)】页选中文本手动 Ctrl+C。".to_string();
        }
    }

    // ---------------- 粘贴导入 ----------------

    pub fn paste_table_from_clipboard(&mut self) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.get_text()) {
            Ok(t) if !t.trim().is_empty() => self.apply_table_paste(&t),
            Ok(_) => {
                self.status =
                    "剪贴板是空的：先在 Excel 里选中两列（X、Y）复制一下再点这里。".to_string()
            }
            Err(e) => self.status = format!("读取剪贴板失败：{}", e),
        }
    }

    pub fn apply_table_paste(&mut self, text: &str) {
        let (rows, skipped) = parse_table_text(text);
        if rows.is_empty() {
            self.status = "没解析出数据：请复制 X、Y 两列（Excel 里选中复制即可，支持制表符 / 逗号 / 分号 / 空格分隔）。".to_string();
            return;
        }
        let n = rows.len();
        let single_column = rows.iter().all(|r| r.1.is_empty());
        let total = self.fill_table(rows);
        let mut msg = format!(
            "已导入 {} 行{}，表格共 {} 行（行数已自动扩展）。",
            n,
            if single_column { "（单列，已填入 X 列）" } else { "（X、Y 两列）" },
            total
        );
        if skipped > 0 {
            msg.push_str(&format!("跳过 {} 行表头 / 非数值内容。", skipped));
        }
        self.status = msg;
        self.mark_done(Btn::Paste);
    }

    /// 用解析好的两列数据填充表格，返回表格最终行数
    fn fill_table(&mut self, mut rows: Vec<(String, String)>) -> usize {
        let total = rows.len().max(DEFAULT_ROWS) + TAIL_ROWS;
        while rows.len() < total {
            rows.push((String::new(), String::new()));
        }
        self.rows = rows.into_iter().map(|(x, y)| Row::from_pair(x, y)).collect();
        self.clear_results();
        total
    }

    // ---------------- 反算 ----------------

    pub fn do_yx_calc(&mut self) {
        let rows: Vec<(String, String, String, String)> = self
            .yx
            .iter()
            .map(|r| (r.input.text.clone(), r.output.clone(), r.note.clone(), String::new()))
            .collect();
        let mut filled = 0usize;
        let mut out: Vec<(String, String, String)> = Vec::new();
        for (input, _, _, _) in &rows {
            let t = input.trim();
            if t.is_empty() {
                out.push((input.clone(), String::new(), String::new()));
                continue;
            }
            let y: f64 = match t.parse() {
                Ok(v) => v,
                Err(_) => {
                    out.push((input.clone(), String::new(), "Y 不是有效数字".to_string()));
                    continue;
                }
            };
            let Some(r) = &self.result else {
                out.push((input.clone(), String::new(), "请先做回归/拟合".to_string()));
                continue;
            };
            let roots = models::solve_x(r, y);
            let (value, note) = if roots.is_empty() {
                (
                    String::new(),
                    format!(
                        "未找到解（Y 可能不在 [{}, {}] 值域内）",
                        models::fmt(r.domain.0),
                        models::fmt(r.domain.1)
                    ),
                )
            } else if roots.len() == 1 {
                (models::fmt(roots[0]), String::new())
            } else {
                let list: Vec<String> = roots.iter().map(|x| models::fmt(*x)).collect();
                (
                    models::fmt(roots[0]),
                    format!("共 {} 个解：{}", list.len(), list.join("，")),
                )
            };
            if !value.is_empty() {
                filled += 1;
            }
            out.push((input.clone(), value, note));
        }

        for (row, (input, value, note)) in self.yx.iter_mut().zip(out) {
            row.input.text = input;
            row.output = value;
            row.note = note;
        }

        if filled == 0 {
            self.status = "未算出结果：请检查 Y 列是否已填写且已完成拟合。".to_string();
            return;
        }
        self.status = format!(
            "已批量由 Y 计算 X（{} 行）。点『复制结果』可把 X 列粘到 Excel（自动成一列）。",
            filled
        );
        self.mark_done(Btn::Yx);
    }

    pub fn do_xy_calc(&mut self) {
        let rows: Vec<String> = self.xy.iter().map(|r| r.input.text.clone()).collect();
        let mut filled = 0usize;
        let mut out: Vec<(String, String, String)> = Vec::new();
        for input in &rows {
            let t = input.trim();
            if t.is_empty() {
                out.push((input.clone(), String::new(), String::new()));
                continue;
            }
            let x: f64 = match t.parse() {
                Ok(v) => v,
                Err(_) => {
                    out.push((input.clone(), String::new(), "X 不是有效数字".to_string()));
                    continue;
                }
            };
            let Some(r) = &self.result else {
                out.push((input.clone(), String::new(), "请先做回归/拟合".to_string()));
                continue;
            };
            let (value, note) = match r.evaluator.eval(x) {
                Some(v) => {
                    let note = if x < r.domain.0 || x > r.domain.1 {
                        "超出数据范围，属外推".to_string()
                    } else {
                        String::new()
                    };
                    (models::fmt(v), note)
                }
                None => (
                    String::new(),
                    "该 X 无法求值（可能不在定义域内，如 X ≤ 0）".to_string(),
                ),
            };
            if !value.is_empty() {
                filled += 1;
            }
            out.push((input.clone(), value, note));
        }

        for (row, (input, value, note)) in self.xy.iter_mut().zip(out) {
            row.input.text = input;
            row.output = value;
            row.note = note;
        }

        if filled == 0 {
            self.status = "未算出结果：请检查 X 列是否已填写且已完成拟合。".to_string();
            return;
        }
        self.status = format!(
            "已批量由 X 计算 Y（{} 行）。点『复制结果』可把 Y 列粘到 Excel（自动成一列）。",
            filled
        );
        self.mark_done(Btn::Xy);
    }

    pub fn paste_calc_rows(&mut self, y_side: bool) {
        let kind = if y_side { "Y" } else { "X" };
        let text = match arboard::Clipboard::new().and_then(|mut cb| cb.get_text()) {
            Ok(t) if !t.trim().is_empty() => t,
            Ok(_) => {
                self.status = "剪贴板内容为空。".to_string();
                return;
            }
            Err(e) => {
                self.status = format!("读取剪贴板失败：{}", e);
                return;
            }
        };
        let vals: Vec<String> = text
            .lines()
            .map(|l| {
                let l = l.trim();
                if l.contains('\t') {
                    l.split('\t').next().unwrap_or("").trim().to_string()
                } else if l.contains(',') {
                    l.split(',').next().unwrap_or("").trim().to_string()
                } else {
                    l.to_string()
                }
            })
            .filter(|v| !v.is_empty())
            .collect();
        if vals.is_empty() {
            self.status = "剪贴板中没有可用的数值。".to_string();
            return;
        }
        let table = if y_side { &mut self.yx } else { &mut self.xy };
        let keep = table.len().max(CALC_ROWS);
        let total = vals.len().max(keep) + 3;
        let filled = vals.len();
        *table = vals.into_iter().map(|v| CalcRow { input: TextEdit::new(v), output: String::new(), note: String::new() }).collect();
        while table.len() < total {
            table.push(CalcRow::empty());
        }
        let total = table.len();
        self.status = format!(
            "已从剪贴板导入 {} 个{}值（表格共 {} 行，行数已自动扩展），点『批量计算』。",
            filled, kind, total
        );
    }

    pub fn copy_calc_results(&mut self, y_side: bool) {
        let label = if y_side { "X" } else { "Y" };
        let table = if y_side { &self.yx } else { &self.xy };
        let vals: Vec<&str> =
            table.iter().filter(|r| !r.output.trim().is_empty()).map(|r| r.output.as_str()).collect();
        if vals.is_empty() {
            self.status = format!("{} 列暂无结果，请先批量计算。", label);
            return;
        }
        let text = vals.join("\n");
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
            Ok(_) => {
                self.status = format!(
                    "已复制 {} 个{}值到剪贴板（每行一个，粘贴到 Excel 会自动排成一列）。",
                    vals.len(),
                    label
                );
            }
            Err(e) => self.status = format!("写入剪贴板失败：{}", e),
        }
    }

    pub fn add_calc_rows(&mut self, y_side: bool) {
        let table = if y_side { &mut self.yx } else { &mut self.xy };
        for _ in 0..5 {
            table.push(CalcRow::empty());
        }
    }

    pub fn clear_calc(&mut self, y_side: bool) {
        let table = if y_side { &mut self.yx } else { &mut self.xy };
        *table = (0..CALC_ROWS).map(|_| CalcRow::empty()).collect();
        self.status = if y_side {
            "已清空『由 Y 计算 X』表格。".to_string()
        } else {
            "已清空『由 X 计算 Y』表格。".to_string()
        };
    }

    // ---------------- 导出 ----------------

    pub fn do_export(&mut self) {
        let fmt = if self.fmt_idx > 0 { export::ImgFormat::Png } else { export::ImgFormat::Jpeg };
        let ri = self.res_idx.min(export::RES_PRESETS.len().saturating_sub(1));
        let (target_w, res_name) = export::RES_PRESETS[ri];
        let scale = target_w as f64 / 860.0;

        let plot_px = (700.0 * scale).round() as usize;
        let dense = (plot_px * 2).clamp(260, 20000);

        let Some((r, meta)) = self.result.as_ref().zip(self.meta.as_ref()) else {
            self.status = "请先点击【回归/拟合】得到曲线，再导出图片。".to_string();
            return;
        };

        let mut notes: Vec<String> = Vec::new();
        notes.push(meta.blank_note.clone());
        // 导出图自己会印「模型 / 数据转换」两行，这里只放本次拟合的提示，避免重复
        notes.extend(meta.msgs.iter().cloned());
        notes.extend(r.notes.iter().cloned());

        let spec = export::ExportSpec {
            name: if meta.name.trim().is_empty() { "标准曲线".to_string() } else { meta.name.clone() },
            model: meta.model,
            equation: r.equation.clone(),
            params: r.params.iter().map(|(k, v)| (k.clone(), models::fmt(*v))).collect(),
            extras: r.extra.clone(),
            stats: format!(
                "n = {}    SSE = {}    RMSE = {}    R² = {:.6}",
                r.n,
                models::fmt(r.sse),
                models::fmt(r.rmse),
                r.r2
            ),
            x_label: meta.x_label.clone(),
            y_label: meta.y_label.clone(),
            notes,
            pts: r.table.iter().map(|(x, y, _)| (*x, *y)).collect(),
            curve: models::dense_curve(
                &r.evaluator,
                &r.table.iter().map(|(x, y, _)| (*x, *y)).collect::<Vec<_>>(),
                meta.model,
                dense,
            ),
            log_x: meta.log_x,
            scale,
            r2: if meta.model.is_interpolation() { None } else { Some(r.r2) },
        };

        self.status = format!(
            "正在生成 {} 图片（{}），分辨率较高时请稍候…",
            fmt.label(),
            res_name
        );

        match export::export_plot(&spec, fmt) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                self.export_saved = Some(name);
                self.status = format!(
                    "已导出 {} 图片（{}）：{}",
                    fmt.label(),
                    res_name,
                    path.display()
                );
                self.mark_done(Btn::Export);
            }
            Err(e) => {
                self.export_saved = None;
                self.status = format!("导出失败：{}", e);
            }
        }
    }

    // ---------------- 演示数据（截图 / 自测用） ----------------

    /// 填入一套 8 点的标准曲线数据并拟合（`--scene fit` 用）
    pub fn seed_fit(&mut self) {
        let xs = ["0", "1", "2", "5", "10", "20", "40", "80"];
        let ys = ["0.051", "0.182", "0.334", "0.742", "1.36", "2.51", "4.78", "9.12"];
        self.rows = xs
            .iter()
            .zip(ys.iter())
            .map(|(x, y)| Row::from_pair(x.to_string(), y.to_string()))
            .collect();
        while self.rows.len() < DEFAULT_ROWS {
            self.rows.push(Row::empty());
        }
        self.data_name.text = "IL-6 标准曲线".to_string();
        self.view = View::Data;
        self.do_fit();
    }

    /// 演示数据 + 停在回归方程页
    pub fn seed_equation(&mut self) {
        self.seed_fit();
        self.view = View::Equation;
        self.show_result_text = false;
    }

    /// 演示数据 + 两列反算样例，停在反算页
    pub fn seed_calc(&mut self) {
        self.seed_fit();
        self.view = View::Calc;
        for (row, y) in self.yx.iter_mut().zip(["0.25", "1.0", "2.0", "4.5", "8.0"]) {
            row.input.text = y.to_string();
        }
        for (row, x) in self.xy.iter_mut().zip(["0", "3", "7", "15", "60"]) {
            row.input.text = x.to_string();
        }
        self.do_yx_calc();
        self.do_xy_calc();
    }

    /// 演示数据 + 立刻导出一次图片（`--scene export` 自测导出链路）
    pub fn seed_export(&mut self) {
        self.seed_fit();
        self.do_export();
    }

    // ---------------- 按钮闪动 ----------------

    pub fn mark_done(&mut self, b: Btn) {
        self.flash = Some(b);
        self.flash_until = self.now + 1.2;
    }

    /// 每帧调用：清掉过期的“完成”闪动
    pub fn tick(&mut self, now: f64) -> bool {
        self.now = now;
        if self.flash.is_some() && now > self.flash_until {
            self.flash = None;
            return true;
        }
        false
    }
}

// ---------------- 无 UI 依赖的小工具 ----------------

fn result_text_fallback(_app: &App) -> String {
    String::new()
}

fn write_clipboard(text: &str) -> bool {
    match arboard::Clipboard::new() {
        Ok(mut cb) => cb.set_text(text.to_string()).is_ok(),
        Err(_) => false,
    }
}

/// 解析本底输入框（支持逗号/分号/空格分隔的多个读数，取均值）
fn parse_blank(s: &str) -> Option<f64> {
    let vals: Vec<f64> = s
        .split(|c: char| {
            c == ',' || c == ';' || c == ' ' || c == '\t' || c == '，' || c == '；'
        })
        .filter_map(|t| t.trim().parse::<f64>().ok())
        .collect();
    if vals.is_empty() {
        None
    } else {
        Some(vals.iter().sum::<f64>() / vals.len() as f64)
    }
}

/// 能否作为表格数值（兼容科学计数法、正负号、小数）
fn is_number(s: &str) -> bool {
    s.trim().parse::<f64>().is_ok()
}

/// 把一段文本解析成 (X, Y) 两列，返回 (行, 被跳过的行数)。
///
/// * 分隔符按优先级尝试：制表符 → 分号 → 逗号 → 任意空白；
/// * 空白行丢弃；表头行（如 `X\tY`）不是数值，自动跳过并计入「跳过行数」；
/// * 只有一列时整列填进 X，Y 留空；
/// * 三列且首列恰好是 `1,2,3…` 连续序号时自动丢掉序号列。
pub fn parse_table_text(text: &str) -> (Vec<(String, String)>, usize) {
    let mut raw: Vec<Vec<String>> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let cells: Vec<String> = if t.contains('\t') {
            t.split('\t').map(|c| c.trim().to_string()).collect()
        } else if t.contains(';') {
            t.split(';').map(|c| c.trim().to_string()).collect()
        } else if t.contains(',') {
            t.split(',').map(|c| c.trim().to_string()).collect()
        } else {
            t.split_whitespace().map(|c| c.trim().to_string()).collect()
        };
        raw.push(cells);
    }
    if raw.is_empty() {
        return (Vec::new(), 0);
    }

    let min_cols = raw.iter().map(|r| r.len()).min().unwrap_or(0);
    let drop_index = min_cols >= 3
        && raw
            .iter()
            .enumerate()
            .all(|(i, r)| r[0].parse::<i64>().ok() == Some(i as i64 + 1));

    let mut rows: Vec<(String, String)> = Vec::new();
    let mut skipped = 0usize;
    for r in raw {
        let cells: &[String] = if drop_index { &r[1..] } else { &r[..] };
        let x = cells.first().map(|s| s.as_str()).unwrap_or("").trim().to_string();
        let y = cells.get(1).map(|s| s.as_str()).unwrap_or("").trim().to_string();
        if x.is_empty() && y.is_empty() {
            continue;
        }
        if !is_number(&x) || (!y.is_empty() && !is_number(&y)) {
            skipped += 1;
            continue;
        }
        rows.push((x, y));
    }
    (rows, skipped)
}

/// 把拟合结果换算成 500×280 画布上的曲线、实测点与刻度
fn build_plot(r: &FitResult, want_log: bool) -> Plot {
    let use_log = want_log && r.table.iter().all(|(x, _, _)| *x > 0.0);
    let fx = |x: f64| if use_log { x.log10() } else { x };
    let ok = |x: &f64, y: &f64| x.is_finite() && y.is_finite() && (!use_log || *x > 0.0);

    let mut vx: Vec<f64> = Vec::new();
    let mut vy: Vec<f64> = Vec::new();
    for (x, y, _) in &r.table {
        if ok(x, y) {
            vx.push(fx(*x));
            vy.push(*y);
        }
    }
    for (x, y) in &r.curve {
        if ok(x, y) {
            vx.push(fx(*x));
            vy.push(*y);
        }
    }
    if vx.len() < 2 {
        return Plot { curve: Vec::new(), dots: Vec::new(), xticks: Vec::new(), yticks: Vec::new() };
    }

    let mut xmin = vx.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut xmax = vx.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut ymin = vy.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut ymax = vy.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if (xmax - xmin).abs() <= 0.0 {
        xmin -= 1.0;
        xmax += 1.0;
    }
    if (ymax - ymin).abs() <= 0.0 {
        ymin -= 1.0;
        ymax += 1.0;
    }
    let xr = xmax - xmin;
    let yr = ymax - ymin;
    xmin -= 0.05 * xr;
    xmax += 0.05 * xr;
    ymin -= 0.05 * yr;
    ymax += 0.05 * yr;

    let sx = |v: f64| {
        (PLOT_L as f64 + (v - xmin) / (xmax - xmin) * (PLOT_R - PLOT_L) as f64) as f32
    };
    let sy = |v: f64| ((PLOT_B as f64) - (v - ymin) / (ymax - ymin) * (PLOT_B - PLOT_T) as f64) as f32;

    let xtick = models::axis_ticks(xmin, xmax, X_STEP, 40);
    let ytick = models::axis_ticks(ymin, ymax, Y_STEP, 40);

    let curve: Vec<[f32; 2]> = r
        .curve
        .iter()
        .filter(|(x, y)| ok(x, y))
        .map(|(x, y)| [sx(fx(*x)), sy(*y).clamp(PLOT_T, PLOT_B)])
        .collect();

    let dots: Vec<[f32; 2]> = r
        .table
        .iter()
        .filter(|(x, y, _)| ok(x, y))
        .map(|(x, y, _)| [sx(fx(*x)), sy(*y)])
        .collect();

    let xticks = xtick
        .iter()
        .map(|v| {
            let label = if use_log { models::fmt(10f64.powf(*v)) } else { models::fmt(*v) };
            (sx(*v), label)
        })
        .collect();
    let yticks = ytick.iter().map(|v| (sy(*v), models::fmt(*v))).collect();

    Plot { curve, dots, xticks, yticks }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel 里连表头一起复制：表头被识别为「非数值」自动跳过
    #[test]
    fn paste_two_columns_tsv_with_header() {
        let (rows, skipped) = parse_table_text("X\tY\n0\t0.512\n1\t2.345\n2.5\t5.678\n");
        assert_eq!(skipped, 1);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], ("0".to_string(), "0.512".to_string()));
        assert_eq!(rows[2], ("2.5".to_string(), "5.678".to_string()));
    }

    /// 只复制了一列：整列进 X，Y 留空
    #[test]
    fn paste_single_column_fills_x_only() {
        let (rows, skipped) = parse_table_text("0.512\n2.345\n5.678");
        assert_eq!(skipped, 0);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], ("0.512".to_string(), String::new()));
        assert_eq!(rows[2].0, "5.678");
    }

    /// 带序号列（1,2,3…）：序号列自动丢掉
    #[test]
    fn paste_three_columns_drops_index_column() {
        let (rows, skipped) = parse_table_text("1\t0\t0.512\n2\t1\t2.345\n3\t2.5\t5.678");
        assert_eq!(skipped, 0);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], ("0".to_string(), "0.512".to_string()));
        assert_eq!(rows[2].0, "2.5");
    }

    /// 逗号 / 分号 / 空格都能当分隔符
    #[test]
    fn paste_other_separators() {
        let (a, _) = parse_table_text("0,0.512\n1,2.345");
        assert_eq!(a[1], ("1".to_string(), "2.345".to_string()));
        let (b, _) = parse_table_text("0;0.512\n1;2.345");
        assert_eq!(b[0], ("0".to_string(), "0.512".to_string()));
        let (c, _) = parse_table_text("0  0.512\n1   2.345");
        assert_eq!(c.len(), 2);
        assert_eq!(c[1].1, "2.345");
    }

    /// 科学计数法（数据处理里很常见）
    #[test]
    fn paste_scientific_notation() {
        let (rows, skipped) = parse_table_text("1.5e-3\t2.5E+2\n4e-2\t1.0");
        assert_eq!(skipped, 0);
        assert_eq!(rows[0], ("1.5e-3".to_string(), "2.5E+2".to_string()));
    }

    /// 纯文字（比如把一段说明粘进来）：一行都不接受，如实报告跳过数
    #[test]
    fn paste_rejects_non_numeric() {
        let (rows, skipped) = parse_table_text("浓度\tOD\nabc\tdef");
        assert!(rows.is_empty());
        assert_eq!(skipped, 2);
    }

    #[test]
    fn blank_parses_multiple_readings() {
        let mean = parse_blank("0.1,0.2,0.3").expect("三个读数应可解析");
        assert!((mean - 0.2).abs() < 1e-9, "均值应为 0.2，实际 {mean}");
        assert_eq!(parse_blank("   "), None);
    }
}
