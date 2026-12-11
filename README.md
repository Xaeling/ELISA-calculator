# ELISACalc 回归/拟合计算程序

用 **Rune**（Anomaly 的 Rust 原生 UI 框架，专为「让 AI 直接写 UI」设计）复刻「ELISA Calc」的桌面拟合工具：左侧选模型 / 数据转换 / 功能入口，右侧录入 X（浓度/剂量）与 Y（反应值），一键拟合、看曲线、看方程、反算浓度、复制结果。

> 本版为纯 GUI 程序（Windows 下 **不弹黑色控制台窗口**）。UI 层已从 Slint 迁移到 Rune，见 [§2.1](#21-关于从-slint-迁到-rune)。

## 1. 功能

### 主界面功能入口（对应你给的界面草图）
| 按钮 | 作用 |
|---|---|
| **数据输入(E)** | 回到数据表，录入 X、Y；显示每行的 Y 拟合值与残差 |
| **回归方程(R)** | 查看拟合方程、参数、ED50/IC50、R²/SSE/RMSE、完整残差表与可复制的结果文本 |
| **由Y计算X** | 输入反应值 Y，反算浓度/剂量 X（解析反解优先，非单调模型会列出所有解） |
| **由X计算Y** | 输入 X，预测反应值 Y（超出数据范围会提示“属外推”） |

### 回归/拟合模型（10 种）
| 模型 | 表达式 |
|---|---|
| 直线回归 | Y = a + b·X |
| 二次曲线回归 | Y = a0 + a1·X + a2·X² |
| 三次曲线回归 | Y = a0 + a1·X + a2·X² + a3·X³ |
| Logit-log 直线回归 | ln[p/(1-p)] = a + b·log10(X)，输出 ED50/IC50 |
| Logistic 曲线拟合 1（四参数） | Y = D + (A-D)/[1 + (X/C)^B] |
| Logistic 曲线拟合 2（五参数） | Y = D + (A-D)/[1 + (X/C)^B]^G |
| Logistic 曲线拟合 3（指数四参数） | Y = D + (A-D)/[1 + e^(-B·(X-C))] |
| Hill 曲线拟合 | Y = Bottom + (Top-Bottom)·X^n/(k^n + X^n) |
| 指数曲线拟合 | Y = a·e^(b·X) + c |
| 三次样条插值 | 自然边界分段三次多项式，严格过每个数据点 |

### 数据转换（X 列、Y 列各自独立）
不转换、对数[2 为底]、对数[10 为底]、平方、平方根、指数、倒数。

### 其它
扣除本底（可填多个空白孔读数取均值）、拟合曲线绘制（X 轴可切对数坐标）、逐点拟合值与残差、结果一键复制（arboard）、Excel 两列整块粘贴导入、非法数据自动剔除并提示、帮助窗口。

## 2. 目录结构

```
elisa-calc-rs/
├── Cargo.toml
├── build.rs            # 只做图标：生成 .ico 并作为 exe 资源嵌入（不再编译 Slint）
├── build/icon.rs       # 纯 Rust 光栅化 + 手写 ICO/PNG 容器
├── README.md
├── dist/               # 发布产物：exe + 使用说明 + zip（见 §3.6）
├── docs/screenshots/   # README 与发布说明用的界面截图
├── ui/
│   ├── assets/         # MiSans 中文字体（编进 exe，界面与导出图共用）
│   └── main.slint      # 【历史】旧版 Slint 界面，保留作对照，不参与编译
├── vendor/rune/        # Rune 源码（pinned 到固定 commit），见 §2.1
└── src/
    ├── main.rs         # 入口：AppSpec（标题/尺寸/字体/poll）+ rune::run
    ├── app.rs          # 应用状态 App + 全部交互动作（拟合、反算、导出、剪贴板）
    ├── ui/
    │   ├── mod.rs      # 布局：标题栏 / 左侧操作栏 / 内容区 / 状态栏
    │   ├── widgets.rs  # 基础控件：按钮、复选框、下拉框、输入框、徽章
    │   ├── pages.rs    # 三个页面：数据输入、回归方程、Y⇄X 反算
    │   ├── plot.rs     # 曲线绘图（Shape 矢量图元）
    │   └── theme.rs    # 深/浅色色板
    ├── models.rs       # 10 种模型、参数命名、多起点初值、反函数求解
    ├── fitting.rs      # Householder QR 最小二乘、Levenberg-Marquardt、自然三次样条
    ├── transform.rs    # X/Y 列转换
    ├── export.rs       # 结果图排版 → JPEG/PNG（不依赖窗口）
    └── theme.rs        # 【历史】旧版 Slint 配色，保留作对照
```

拟合算法与 UI 完全解耦，`cargo test` 可直接验证。
