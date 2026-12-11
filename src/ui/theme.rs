//! 配色：把旧版 Slint 主题（深色底 + 蓝色强调）映射成 Rune 的颜色表。
//!
//! Rune 自带 `tok::theme()` 的原子 token，但 ELISACalc 有自己的品牌色（深蓝灰底、
//! `#0b6bd8/#4a9eff` 强调色、绘图区暗底、红色曲线），所以这里用一张显式色板，
//! 并复用它给控件、表格和绘图统一上色。

use rune::color::extended_srgb_decode;
use rune::Color;

/// 0xRRGGBB -> 不透明 Color。
///
/// Rune 的 `Color` 三个通道是**线性光**（渲染时再编码回 sRGB），所以十六进制要按 sRGB 解码，
/// 否则深色会被整体提亮成灰（第一版快照就是这么翻车的）。
pub fn rgb(hex: u32) -> Color {
    let ch = |shift: u32| extended_srgb_decode(((hex >> shift) & 0xff) as f32 / 255.0);
    Color { r: ch(16), g: ch(8), b: ch(0), a: 1.0 }
}

/// `[u8; 4]`（R,G,B,A，来自 export 模块的配色）-> Color
pub fn rgba8(c: [u8; 4]) -> Color {
    Color {
        r: extended_srgb_decode(c[0] as f32 / 255.0),
        g: extended_srgb_decode(c[1] as f32 / 255.0),
        b: extended_srgb_decode(c[2] as f32 / 255.0),
        a: 1.0,
    }
}

/// 当前外观下的整套颜色
#[derive(Clone, Copy)]
pub struct Pal {
    /// 窗口底色
    pub bg: Color,
    /// 面板 / 卡片底
    pub panel: Color,
    /// 输入框、下拉面板底
    pub input: Color,
    /// 强调用浅底（悬停、选中项）
    pub tint: Color,
    /// 分隔线与描边
    pub border: Color,
    /// 正文
    pub text: Color,
    /// 次级文字
    pub dim: Color,
    /// 强调色
    pub accent: Color,
    /// 成功 / R² 优
    pub ok: Color,
    /// 警告 / R² 一般
    pub warn: Color,
    /// 失败 / R² 差
    pub bad: Color,
    /// 绘图区底
    pub plot_bg: Color,
    /// 网格线
    pub grid: Color,
    /// 坐标框
    pub frame: Color,
    /// 拟合曲线
    pub curve: Color,
    /// 实测点
    pub dot: Color,
    /// 悬停底
    pub hover: Color,
    /// 按下底
    pub press: Color,
    /// 按钮主色上的文字
    pub on_accent: Color,
    /// 只读字段底（比输入框略深/略浅）
    pub readonly: Color,
}

impl Pal {
    pub fn new(dark: bool) -> Pal {
        if dark {
            Pal {
                bg: rgb(0x16191f),
                panel: rgb(0x1f242c),
                input: rgb(0x12161c),
                tint: rgb(0x263241),
                border: rgb(0x39414d),
                text: rgb(0xe8ecf3),
                dim: rgb(0xa2adbd),
                accent: rgb(0x4a9eff),
                ok: rgb(0x63d297),
                warn: rgb(0xf0ad4e),
                bad: rgb(0xff7a7a),
                plot_bg: rgb(0x101319),
                grid: rgb(0x333b45),
                frame: rgb(0x39414d),
                curve: rgb(0xff6b6b),
                dot: rgb(0x5aa9ff),
                hover: rgb(0xffffff).alpha(0.04),
                press: rgb(0xffffff).alpha(0.08),
                on_accent: rgb(0xffffff),
                readonly: rgb(0x1a1f26),
            }
        } else {
            Pal {
                bg: rgb(0xeff2f6),
                panel: rgb(0xffffff),
                input: rgb(0xffffff),
                tint: rgb(0xe3edfb),
                border: rgb(0xc4cbd6),
                text: rgb(0x1a2029),
                dim: rgb(0x5a6472),
                accent: rgb(0x0b6bd8),
                ok: rgb(0x0a7a4a),
                warn: rgb(0xa35a00),
                bad: rgb(0xd32020),
                plot_bg: rgb(0xffffff),
                grid: rgb(0xdde2e9),
                frame: rgb(0xc4cbd6),
                curve: rgb(0xd32020),
                dot: rgb(0x1e5ac8),
                hover: rgb(0x000000).alpha(0.04),
                press: rgb(0x000000).alpha(0.08),
                on_accent: rgb(0xffffff),
                readonly: rgb(0xf4f6f9),
            }
        }
    }

    /// 半透明强调底（选中项 / 徽章）
    pub fn accent_soft(&self) -> Color {
        self.accent.alpha(0.14)
    }
}
