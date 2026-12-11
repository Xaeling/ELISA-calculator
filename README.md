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

### 2.1 关于「从 Slint 迁到 Rune」

Rune 的模型只有两件事，没有属性系统、没有 `.slint` 文件、没有代码生成：

```rust
fn view(s: &App, cx: &mut Cx<App>) -> El   // 只读状态，现场拼出一整棵元素树
el().on_press(|s: &mut App| s.do_fit())     // 事件里直接改状态，下一帧重新生成
```

所以迁移的做法是：

| 旧（Slint） | 新（Rune） |
|---|---|
| `ui/main.slint` 里的 ~1900 行界面 + 几十个属性 | `src/ui/` 的 `view()` 函数 |
| `ui.set_xxx(...)` 把结果推给界面 | 结果写进 `App` 的字段，视图自己读 |
| 属性动画（`animate`） | `.motion()` / `.press_scale()` / 按钮“完成”闪动（`poll` 计时） |
| `Flickable` 表格 | `.scroll(ScrollSpec::default())` |
| 自绘 `Path` 曲线 | `Shape`（`line` / `stroke` / `rect`）+ `canvas()` |
| 无边框窗口 + `win32.rs` 子窗口子类化（居中、八向缩放） | Rune 的 `Titlebar`：自绘标题栏，缩放/贴边/系统菜单仍走系统，HiDPI 自适应 |

同时**删掉**了 `slint` / `slint-build` 两个依赖：界面不再由 `.slint` 编译生成。
`build.rs` 保留下来，但只剩一个职责 —— 把 `build/icon.rs` 生成的多尺寸 `.ico` 嵌进 exe 资源（id = 1），
启动时 `rune::set_app_icon_resource(1)` 让标题栏、任务栏、Alt+Tab 都用它（不嵌就只能显示 Windows 默认图标）。
`src/win32.rs`、`ui/main.slint`、`src/theme.rs` 不再被 `mod` 引用，留在仓库里只作历史对照。

`vendor/rune` 是 Rune 源码的一份离线副本（去掉示例、站点与 CI），原因见 [§3](#3-构建与运行)。

**有意保留的行为差异**（Rune 没有对应机制，或做了更直接的替代）：

- **窗口外框**：自绘标题栏（`Titlebar::new(38.0)` + `ui::title_bar`）。系统标题栏被拿走，标题栏由我们画：左侧程序名与副标题、右侧状态；按住空白处拖动窗口、双击最大化/还原、右键弹系统窗口菜单、Alt+Space 都还是系统的（`.window_drag()` 只声明"这块能拖"）。**缩放仍是系统窗口边框**：八向热区、Aero Snap、贴边布局都保留（`WM_NCHITTEST` 实测四边与四角都返回对应的 `HT*`），最小化 / 最大化 / 关闭三个按钮由 Rune 画在标题栏右端，`Cx::chrome_insets().trailing` 告诉视图要留多宽。
- **下拉框**：真正的下拉浮层 —— 点开后在触发器正下方弹出，盖在页面内容上、下面放不下会自动翻到上面，长列表在浮层内部滚动，点空白处或按 Esc 收起（`anchored_fit` + 全窗遮罩，挂在根节点所以不会被侧栏圆角裁剪）。展开时浮层自上滑入 4pt、从 0.98 缩放到 1 并淡入，收起反向播放，遮罩同时淡入，箭头同步翻转。
- **导航**：原来的「由 Y 算 X」「由 X 算 Y」两个入口合成一个【由函数计算】，进去仍是左右两列并排（左列由 Y 反算 X，右列由 X 算 Y）。
- **按钮反馈**：`✓` 绿色闪动 1.2 秒（`poll` 计时），取代 Slint 版的「收缩 → 旋转加载 → 对勾」三段动画；拟合本身是毫秒级，转圈反而像卡住。
- **帮助**：改成贴着【帮助】按钮向上弹出的浮层（`anchored_fit` + 遮罩，同上），不再是塞在侧栏底部的内联块 —— 内联块在窗口不高时会把侧栏撑出边框。
- **Ctrl+V**：只在焦点不在输入框时接管为「整列导入」；停在某个单元格里时，粘贴归单元格自己（这是 Rune 的键路由：先给焦点控件，未消费才到 `on_key`）。

### 2.2 界面预览

截图由 Rune 的无头渲染直接产出（`cargo run -- --scene fit --snap out.png`），不是拼图：

| 数据输入 | 拟合完成 |
|---|---|
| ![数据输入](docs/screenshots/1-data-input.png) | ![拟合完成](docs/screenshots/2-fit-result.png) |

| 回归方程（深色） | 回归方程（浅色） |
|---|---|
| ![回归方程](docs/screenshots/3-equation.png) | ![浅色主题](docs/screenshots/4-light-theme.png) |

| 由函数计算（Y→X / X→Y 两列） | 导出的曲线图片 |
|---|---|
| ![反算](docs/screenshots/5-calc.png) | ![导出示例](docs/screenshots/6-export-sample.jpg) |

### 2.3 下拉框

下拉框是真的浮层：贴触发器下沿弹出、盖住页面内容，窗口底部放不下时自动翻到上方，
长列表在浮层里滚动。点选项后即收起；点空白处或按 Esc 也会收起。

![下拉框](docs/screenshots/7-dropdown.png)

展开/收起带过渡（`Transition::offset(0, -4) ⊕ scale(0.98)`，弹簧 0.22 s / 0.16 s，
遮罩 `Transition::opacity()`，箭头用 `rotate_motion` 翻转）。下面是从点击到落定的四帧：

![下拉框展开动画](docs/screenshots/8-dropdown-anim.png)

> 这几帧不是手拼的：`--script` 里写一次 `{"t":0.60,"type":"click","key":"menu-model"}`，
> 再在不同 `--at` 时刻各截一张。注意 Rune 的入场动画只在**由输入引发的提交**里播放，
> `poll` 里改状态属于“没人要求的提交”，会按瞬间提交处理（要动画得显式 `tx.animated()`），
> 所以用初始就展开的 `menu` 场景连拍多帧会得到完全相同的图。

数据页右上角那个蓝色按钮是「粘贴 / 导入数据」，和 Ctrl+V 走同一条 `apply_table_paste()`。

可用的场景名：`data`（默认空表）、`fit`、`equation`、`calc`、`export`（跑到导出为止）、
`menu`（展开模型下拉框）、`menu-res`（展开导出分辨率下拉框，检查是否翻到上方）、
`help`（打开帮助浮层）。
`--theme light|dark` 指定外观，`--size 1280x900` 指定窗口尺寸。

### 2.4 帮助浮层

贴着侧栏底部的【帮助】向上弹出，点空白处 / 点「关闭」/ 按 Esc 收起，窗口再矮也不会溢出侧栏：

![帮助浮层](docs/screenshots/9-help.png)

## 3. 构建与运行

需要 Rust 1.99+（Rune 的 `rust-version`）、VS 2022 C++ 生成工具（MSVC 链接器）与联网拉取 crate：

```bash
cd elisa-calc-rs
cargo build --release     # 编译（首次要编 wgpu/parley 等，约 8~15 分钟）
cargo run --release       # 直接运行
cargo test                # 拟合算法 / 粘贴解析的单元测试
```

Windows 双击 `target\release\elisa-calc-rs.exe` 即可，**不会弹出控制台窗口**。
产物是**单个 exe 文件**，可拷贝到任意电脑直接运行（免安装、绿色）。详见下一节。

### 为什么 `vendor/rune` 是源码而不是 git 依赖

Rune 官方用法是 git 依赖 + 同仓库的 path patch：

```toml
rune = { git = "https://github.com/anomalyco/rune", rev = "<commit>" }
[patch.crates-io]
winit = { git = "https://github.com/anomalyco/rune", rev = "<commit>" }
# … sctk-adwaita / wgpu-hal / naga / accesskit / parley_engine
```

Rune 的 `winit`、`wgpu-hal`、`naga`、`accesskit` 都是打过补丁的 fork，缺一不可。这套写法有两个现实问题：

1. 构建机没有 `git` 时，cargo 的 libgit2 拉取会长时间卡住（本机就是这种情况，最后用临时 MinGit 才验证通过）；
2. `crates.io` 上的版本一旦漂移，patch 的版本号就可能对不上，构建变成看运气。

所以这里把那一份固定 commit 的源码放进了 `vendor/rune/`（去掉 `examples/`、`www/`、`demo/`、CI 与平台工程，只留 `crates/`、`vendor/`、`themes/`），
`Cargo.toml` 里改成同仓库的相对路径 patch —— **不联外网、不要 git，也能复现**。

注意两点：

- `vendor/rune/rust-toolchain.toml` 已被删除。它钉的是 `1.99.1` 并附带 `wasm32` target，
  会让 rustup 在每次构建时尝试下载 wasm 目标（本机表现为“编译卡死”）。删掉后走本机默认工具链。
- 首次编译前建议 `set CARGO_PROFILE_DEV_DEBUG=0`（PowerShell: `$env:CARGO_PROFILE_DEV_DEBUG="0"`）。
  某些带 C 源码的依赖（`stacker`）在 `-Z7` 调试信息下会让 `cl.exe` 报 `D8050`，关掉调试信息即正常。

### 关于“不显示黑色运行框”
`src/main.rs` 第一行：

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```

- `cargo run --release` / 直接运行 exe：无控制台；
- `cargo run`（debug）：保留控制台，方便看日志；
- 若你希望 debug 也不出现控制台，把上面一行改成 `#![windows_subsystem = "windows"]`。

## 3.5 单文件免安装发布

### 它到底是不是“一个文件”？

是。`cargo build --release` 只产出 `target\release\elisa-calc-rs.exe` 一个文件：

- **界面就是 Rust 代码**：`src/ui/` 里的 `view()` 生成元素树，没有 `.slint` 文件、没有构建期代码生成，也没有运行时要读的外部 UI 文件；
- **字体已内嵌**：`ui/assets/MiSans-*.ttf` 用 `include_bytes!` 打进 exe（界面与导出图片共用，不依赖本机装了什么中文字体）；
- **不写注册表、不装服务、无安装目录**：纯绿色程序，拷到 U 盘或桌面就能跑。

需要留意的只有“动态依赖”两件事：

| 依赖 | 是否需要处理 |
|---|---|
| Windows 系统 DLL（kernel32 / user32 / gdi32 / d3d11 / dxgi / bcrypt 等） | 否，Win10/11 自带 |
| VC++ 运行库（vcruntime140.dll、msvcp140.dll） | **需要处理**，见下 |

默认情况下 MSVC 工具链会动态链接 VC++ 运行库，目标机若没装过 VC Redist 就会报“找不到 vcruntime140.dll”。本工程已自带 `.cargo/config.toml` 把它们静态链接进去，所以**默认构建的 exe 可以直接丢到没装任何东西的电脑上运行**。

### 构建命令

```bash
# MSVC 工具链（rustup 在 Windows 上的默认选择）
cargo build --release
# → target\release\elisa-calc-rs.exe   单文件，可直接拷走
```

若你用的是 GNU 工具链：

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# → target\x86_64-pc-windows-gnu\release\elisa-calc-rs.exe
```

### 验证是否真的“零外部依赖”

方式一（VS 自带）：

```powershell
dumpbin /dependents target\release\elisa-calc-rs.exe
```

方式二：用 [Dependencies](https://github.com/lucasg/Dependencies) 打开 exe 看依赖树。

只要列表里全是 `C:\Windows\System32\...` 的系统 DLL，没有 `vcruntime140.dll` / `msvcp140.dll` / `libgcc_*.dll` / `libstdc++*.dll`，就是真正的单文件。最稳妥的验证：把 exe 单独拷进一个干净的虚拟机跑一次。

### 体积

Slint 默认同时编入 Skia 与 femtovg 渲染后端，release 后 exe 量级在**十几 MB**（不同版本略有出入）。本工程已开启 `lto = true`、`codegen-units = 1`、`strip = true` 做瘦身。

如果确实在意体积，可以只保留一个渲染后端（把 `Cargo.toml` 的 slint 依赖改为关闭默认特性再挑一个，`feature` 名称请以 `cargo add slint@1.18.1 --dry-run` 或 [Slint Cargo 文档](https://docs.rs/slint/1.18.1/slint/)核对为准）：

```toml
slint = { version = "1.18.1", default-features = false,
          features = ["std", "backend-winit", "renderer-femtovg"] }
```

### 其他注意事项

- **杀软误报**：Rust 静态链接的大型 exe 偶尔被 Windows Defender 误判。若被拦截，用 `cargo build --release` 的干净产物 + 代码签名可基本避免。
- **老机器无 GPU**：Slint 会自动回退到软件渲染；如需强制软件渲染，运行前设环境变量 `SLINT_BACKEND=software`。
- **不联网**：程序不访问网络，剪贴板与文件都在本地完成。

### 可选：界面深浅色

界面没有“风格包”可换（Rune 只有一套原生绘制），配色由左侧【主题】下拉框控制：
**跟随系统 / 浅色 / 深色**。深色值写在 `src/ui/theme.rs` 的 `Pal::new(true)`，改品牌色只改这一处。

### 剪贴板依赖
“复制”按钮使用 `arboard`。如果不需要，删除 `Cargo.toml` 里的 `arboard = "3.4"`，并把 `src/main.rs` 中 `on_copy_result` 内的剪贴板三行改为只提示即可（回归方程页本来就可以手动 Ctrl+C）。

## 3.6 发布包（`dist/`）

`cargo build --release` 之后把产物归拢到 `dist/`：

```
dist/
├── elisa-calc-rs.exe              # 29.7 MB，单文件，界面字体与图标都已在里面
├── 使用说明.txt                   # 给最终用户的一页说明（运行、输入、模型、导出、卸载）
└── elisa-calc-rs-0.1.0-win64.zip  # 上面两个文件的压缩包（约 15 MB）
```

几点说明：

- **图标**：`build.rs` 把 `build/icon.rs` 生成的多尺寸 `.ico`（16～256 px）作为资源 `id = 1` 嵌进 exe，
  `main.rs` 启动前调 `rune::set_app_icon_resource(1)`。资源管理器、任务栏、Alt+Tab 显示的都是它。
- **运行库**：exe 不导入 `VCRUNTIME140.dll` / `MSVCP140.dll`，没装 VC++ 运行库的机器也能直接双击；
  实测在这台机器上 5 秒内出窗口、常驻内存约 100 MB。
- **截图工具只在 debug 版**：Rune 的 `--snap` / `--scene` / `--tree` 被 `cfg(any(feature="tooling", feature="hot", debug_assertions))` 挡住，
  release 里编译掉了（否则每个发布包都多带一套调试入口）。要复现 §2.2 的截图，用 `cargo run`（debug）。

## 4. 使用要点

1. 【数据输入(E)】里录入 X、Y（支持 `1.5e-3` 这类科学计数法）；也可在 Excel 里选中数据复制 → 在【数据输入】页点右上角的【粘贴 / 导入数据】**或直接按 Ctrl+V**，程序立刻读剪贴板并自动解析填表（不弹窗、不用再点“解析”）。**行数自动扩展**：表格行数 = max(解析行数, 20) + 3，粘贴 100 行也不会丢任何数据。
2. 处理顺序固定为：**扣除本底 → X/Y 列转换 → 拟合**。转换非法的行（如负数取对数、0 取倒数）会被剔除并在结果区提示。
3. Logit-log、Logistic 1/2、Hill 要求 X > 0（内部有对数/幂运算）；三次样条要求 X 严格递增且无重复值。
4. 非线性模型（Logistic / Hill / 指数）采用多起点 Levenberg-Marquardt，自动取残差平方和最小的解，一般无需手动给初值。
5. 【由Y计算X】对二次、三次、样条这类非单调模型会扫描全区间并列出**全部解**；若提示未找到解，说明该 Y 不在曲线值域内。
6. 【复制】把模型、参数、R²、残差表整套文本放进剪贴板，可直接贴回 Excel。

### 粘贴导入：一步到位

- **点按钮**：先在 Excel / 网页里选中数据复制 → 回到【数据输入】页点右上角的【粘贴 / 导入数据】，程序直接用 `arboard` 读剪贴板、立即解析并填表，**全程不弹窗**。
- **按 Ctrl+V**：在【数据输入】页、且光标**不在**某个单元格里时按 Ctrl+V，效果与点按钮一致（`AppSpec::on_key` 里收的全局键；停在单元格内时 Ctrl+V 交给输入框自己粘贴）。
- 两种入口共用同一条 `apply_table_paste()`，解析规则、状态栏提示、行数扩展都一样。

## 5. 单元测试覆盖

- 直线/三次多项式系数还原、样条严格过点；
- 三参数指数、四参数 Logistic（C、B）、Hill（ED50 k）、Logit-log（ED50/IC50）的参数还原；
- 反算：直线/四参数/Hill/指数的往返一致性，以及二次曲线求根的“双解”验证；
- 各转换的合法/非法输入处理。

> **以下 5.5–5.19 是迁移前的 Slint/Win32 实现笔记**，保留下来是为了解释「为什么当时这么干」（响应式属性、`PopupWindow`、`Path` 图标、Win32 无边框窗口、`slint::Timer` 轮询系统主题……）。
> Rune 版对应的做法在 §2.1 的表里；已经失效的机制（`ui/main.slint`、`win32.rs`、`src/theme.rs`）都不再参与编译
> （`build.rs` 仍在用，但只剩“把 .ico 嵌进 exe”这一件事，与界面无关）。

## 5.5 界面配色与双主题（深色 / 浅色，跟随系统）

Rune 版只有一张色板 `src/ui/theme.rs` 的 `Pal`，`Pal::new(dark)` 一次性给出整套颜色
（窗口底、面板、输入框、描边、正文/次级文字、强调色、绘图区底/网格/曲线/实测点…）。
视图代码只引用 `p.xxx`，不写死颜色；`App::theme_mode` 是「跟随系统 / 浅色 / 深色」，
`dark` 由 `App::is_dark(cx.system_dark())` 算出来 —— 系统深浅色由 Rune 自己上报，
不需要自己读注册表，也不需要定时器轮询。

> 一个容易踩的坑：Rune 的 `Color` 通道是**线性光**，`Color { r: 0.086 }` 不是 sRGB 的 `#16`。
> 所以 `theme::rgb(0x16191f)` 内部用 `color::extended_srgb_decode` 把 sRGB 解码成线性值，
> 否则深色主题会被整体提亮成灰（第一版截图就是这个症状）。

### “跟随系统”是怎么实现的（历史：Slint 版）

不依赖 `Palette.color-scheme = ColorScheme.unknown`（它只在部分 Slint 风格下生效），
而是**由 Rust 主动查询系统设置**：

| 平台 | 检测方式 |
|---|---|
| Windows | `reg query HKCU\...\Themes\Personalize /v AppsUseLightTheme`（`0` = 深色）；调用时带 `CREATE_NO_WINDOW`，不会闪黑框 |
| macOS | `defaults read -g AppleInterfaceStyle`，含 `Dark` 即深色 |
| Linux | `gsettings get org.gnome.desktop.interface gtk-theme` |

Slint 版启动时应用一次，之后用 `slint::Timer` **每 1.5 秒轮询**；Rune 版由 `Cx::system_dark()` 直接给。
（检测失败时保持上一次结果，不会来回跳。）

- **左侧面板「界面主题」下拉**：跟随系统 / 浅色 / 深色。手动选浅色或深色时，会同时把
  `Palette.color-scheme` 同步给原生控件（`LineEdit`/`TextEdit`），避免原生控件与自绘面板配色不一致；
- **自绘控件**（按钮、复选框、下拉框）的前景色/背景色/悬停色/禁用色全部走 `Theme` 令牌，两套主题下都保证对比度；
- **绘图区**配色也随主题切换（网格线、曲线、散点、坐标轴文字）；
- 想微调配色，只改 `global Theme` 里对应令牌的两组色值即可。

### 下拉框（现代样式）

`DropDown` 为自绘组件，风格与整体界面统一：

- 圆角 6px 边框，展开时边框变强调色、箭头翻转为向上；
- 弹出面板：圆角 8px + 1px 边框 + **投影**（`drop-shadow-*`）浮层效果；
- 选项行 32px：悬停高亮、选中项左侧 3px 强调色竖条 + 右侧对勾、文字变强调色；
- **箭头与对勾用 `Path` 自绘**，不使用 `▾`/`✓` 等字符 —— 避免系统字体缺字形时显示成小方块。

> 提示：若换风格（环境变量 `SLINT_STYLE=fluent/material/cupertino/cosmic/native`），
> 自绘部分不受影响，原生控件的观感会随风格变化。

## 5.8 批量反算：由 Y 算 X / 由 X 算 Y（表格化）

左侧【由Y计算X】【由X计算Y】两个按钮对应的页面，是**两张独立的数据表格**（默认各 20 行）：

| 列 | 说明 |
|---|---|
| No. | 行号 |
| 输入列 | Y（或 X），可编辑 |
| 结果列 | X（或 Y），只读 |
| 备注 | 提示信息，如「超出数据范围，属外推」「共 2 个解：…」「未找到解」 |

**功能按钮**

- **批量计算**：一次性算完所有填写了输入的行；
- **从剪贴板粘贴**：直接从 Excel 复制一列 Y 或 X 值粘进来。**行数自动扩展**（粘 100 个就给 103 行，不会丢数据）。若剪贴板是两列（Tab 或逗号分隔），自动取第一列；
- **复制结果**：把结果列复制成「**每个值一行**」的纯文本 —— 粘贴到 Excel 会自动排成一列；
- **+ 增加 5 行 / 清空**。

**多解的处理**：非单调模型（二次、三次、样条）由 Y 反算可能有多解。结果列给出第一个解（便于直接复制成数值列），**备注列列出全部解**；若 Y 不在曲线值域内，备注提示「未找到解」。

> 说明：结果列设为 `read-only`，仅作展示；输入列用 `edited` 回调回写到 Rust 端的 model，
> 保证 Slint 的 `for` 循环能正确刷新。

## 5.10 绘图区与导出图片

### 界面绘图区

- 画布 **500×280**（横向扁矩形，比早期的正方形更省地方；`ui/main.slint` 画布 `Rectangle` 与 `src/main.rs` 的 `PLOT_W/PLOT_H` 必须一致）；
- **实测点标记为正方形**（`border-radius: 0`），拟合曲线为红色折线；
- **导出相关控件在画布右侧**的独立面板（250px）：格式下拉 + 【导出曲线图片】按钮 + 说明。

### 坐标轴刻度

- **X 轴 50 一格**，**Y 轴 0.5 一格**（`src/main.rs` 的 `X_STEP`/`Y_STEP`，导出图在 `src/export.rs`）；
- 用 `models::axis_ticks(min, max, step, max_lines)` 按整数索引生成，避免浮点累加误差；
- 数据跨度过大导致格数超过 40 时，自动把步长放大 10 倍；
- **X=0 的点不再被剔除**：只有 Logit-log 依赖 `log10(X)`、X=0 无定义才剔除；Logistic(1/2/3)、Hill、指数在 X=0 处均有定义，零点照常参与拟合（测试 `zero_x_is_kept_for_hill` / `zero_x_is_kept_for_logistic`）。

### 导出图片（支持 HD / 2K / 4K / 8K）

侧边面板新增【分辨率】下拉：

| 选项 | 图片宽度 | 典型输出（10 行信息） | 内存占用 |
|---|---|---|---|
| HD | 1920 px | 1920×2000（3.8 MP） | ~15 MB |
| 2K | 2560 px | 2560×2667（6.8 MP） | ~26 MB |
| **4K（默认）** | 3840 px | 3840×4001（15.4 MP） | ~59 MB |
| 8K | 7680 px | 7680×8001（61.5 MP） | ~235 MB |

**关键点是“矢量级重绘”，不是位图拉伸**：所有图元（文字、线段、方块、曲线）
都按坐标程序化绘制，版面常量定义在「基准坐标系」（宽 860）里，实际输出时整体乘
`scale = 目标宽度 / 860`。因此 4K/8K 下线条依旧是 1 物理像素级锐利，文字由
`ab_glyph` 按放大后的字号重新栅格化。

```rust
let s = target_w as f64 / BASE_W;      // 4K → 4.465
let px = |v: f64| v * s;               // 长度缩放
let fz = |v: f32| v * s as f32;        // 字号缩放
```

- 换行（wrap）在**基准坐标系**里测量完成，保证不同分辨率下断行位置一致；
- 有像素总量保护（上限 96 MP），极端情况会自动降低倍率而不是耗尽内存；
- 8K 编码（尤其 PNG）可能需要数秒，状态栏会先提示“正在生成…”。

其余：内容含标题、模型公式、曲线图、**图例**、**拟合方程**、参数、ED50/IC50、
`n/SSE/RMSE/R²`、数据转换与本底说明、导出时间；格式 **JPEG（质量 95）/ PNG（无损）**，
保存在 exe 所在目录，状态栏显示完整路径；中文依赖系统字体，缺失时回退英文。

## 5.12 无边框窗口、Fluent 标题栏按钮与原生拖拽缩放

`no-frame: true` 隐藏原生标题栏，标题文字与右上角三个窗口按钮**全部自绘**；
而「窗口在哪、多大、是否最大化、边缘能不能拖」这类系统级行为，交给 Windows 自己
（`src/win32.rs`，手写 FFI，不引入任何 crate）。

一句话分工：**外观与点击归 Slint，几何与缩放归 Win32。**

### 5.12.1 右上角三个按钮：Fluent / WinUI 3 风格

自绘的 `CaptionButton`（`ui/main.slint`）按 Windows 11 标题栏的规格来做：

| 顺序 | 命中区 | 常态 | 悬停 | 字形（10×10 Path） |
|---|---|---|---|---|
| 最小化 | 46×32 | 透明 | 半透明浅底 | 一条横线 |
| 最大化 / 还原 | 46×32 | 透明 | 半透明浅底 | 单个方框 / 两个方框叠放（按 `win-maximized` 自动切换） |
| 关闭 | 46×32 | 透明 | **红底 `#c42b1c` + 白字形** | ✕ |

配色令牌集中在 `Theme`（`cap-glyph / cap-hover / cap-pressed / cap-close-hover /
cap-close-pressed / cap-close-glyph`），深色浅色主题各取一套。

**布局与「高度对齐」**：标题行固定 34px 高，三个按钮

```
x: parent.width - 138px / -92px / -46px     // 3×46 右对齐
y: (34 - 32) / 2 = 1px                       // 按钮中线 17
```

标题文字用 `height: 100%` + `vertical-alignment: center`，中线同样落在 17px
—— 所以**按钮与左侧文字的垂直中线严格重合**，不靠"看起来差不多"。
按钮 `y` 写成 `(parent.height - 32px)/2` 而不是常量，是为了标题行高度将来变化时仍然对齐。

逐个绝对定位（而不是塞进 `HorizontalLayout`）：布局容器会给子项加约束，
命中区可能被压缩/拉伸；绝对定位能保证命中区恰好 46×32，和系统标题栏一致。

### 5.12.2 打开即居中：按「工作区」而不是「屏幕」

`center_on_work_area()` 取 `MonitorFromWindow(MONITOR_DEFAULTTONEAREST)` →
`GetMonitorInfoW` 的 **`rcWork`**，再用 `SetWindowPos` 把窗口摆到工作区正中。
`rcWork` 是**已经扣掉任务栏**（以及 Win11 顶部/侧边停靠条）的矩形，所以
1080p + 48px 任务栏的机器上，`y = (1032 - 860)/2 = 86`，不是 `(1080 - 860)/2 = 110`。
多显示器时按窗口当前所在的那块屏幕居中，不是永远回主屏。

### 5.12.3 原生八向缩放（保留自绘按钮的前提）

Slint 没有边缘缩放 API，winit 又对无边框窗口去掉了 `WS_THICKFRAME` 并用
`WM_NCCALCSIZE` 把客户区撑满整窗 —— 于是 `DefWindowProc` 的默认命中测试永远返回
`HTCLIENT`，边缘既没有缩放光标，也拖不动。

做法是**子类化窗口过程，只接管 `WM_NCHITTEST`**：

1. 样式补 `WS_THICKFRAME` + `SWP_FRAMECHANGED`（外观不变，客户区仍由 winit 撑满，
   DWM 还会顺带给上投影）；
2. `SetWindowLongPtrW(GWLP_WNDPROC, subclass_proc)`，其余消息一律
   `CallWindowProcW(原过程, …)` 转发回去 —— 对 winit 完全透明；
3. `hit_test_edge()` 按 `GetWindowRect` + `GetDpiForWindow` 换算 **8 DIP** 的边框带，
   返回 `HTLEFT / HTTOPRIGHT / …`，系统随即进入原生缩放循环（和拖原生窗口边框一模一样，
   平滑、不抖、不闪）。最大化时返回 0（`IsZoomed`），避免把最大化窗口拖变形。

三个「不踩过就不知道」的坑：

| 坑 | 现象 | 原因与解法 |
|---|---|---|
| 用 `GetWindowLongPtrW(GWLP_WNDPROC)` 取原过程 | 读到 **0**，子类化直接放弃，边缘拖不动 | winit 用的是**窗口类**过程，从没设置过实例过程。0 时要退到 `GetClassLongPtrW(GCLP_WNDPROC)` 拿类过程再链式调用 |
| 在 `ui.show()` 之后立刻 `setup()` | 找不到窗口，既没居中也没缩放 | `show()` 只是标记可见，**真正的 HWND 在事件循环第一次迭代才创建**。改成 8ms 短定时器重试，装好即停（仍在首帧之前，看不到"先出现在别处再跳过去"） |
| 顶部缩放带盖住右上角按钮条 | 点"关闭"最上面几像素变成纵向缩放 | 顶部 8px 带在**按钮条那 138px**范围内让位给客户区（右边框、右上角仍保留，落在按钮右侧 11px 留白里） |

### 5.12.4 最大化 / 还原：不要信 `slint::Window::is_maximized()`

winit 后端下这个值会滞后：系统侧（Win+Up、双击标题栏、Aero 贴边）改了状态，
Slint 层可能还没刷新 —— 于是"最大化后再点一下按钮"读到仍是"未最大化"，
又发了一次"最大化"，**看起来像按钮失灵**。

所以统一用 Win32 的权威状态：

```rust
win32::is_zoomed(title)        // IsZoomed(hwnd) != 0
win32::toggle_maximize(title)  // ShowWindow(SW_RESTORE / SW_MAXIMIZE)
```

`ShowWindow` 走系统路径，winit 收到 `WM_SIZE` 后重排布局，`WM_NCCALCSIZE` 也会把
客户区裁到 `rcWork` —— 最大化后客户区正好铺满工作区，不留标题栏/边框的空隙；
`root-box` 的圆角同时从 12px 切成 0（最大化时不该有圆角）。
界面的 `win-maximized` 属性由三处同步：按钮点击后立刻回写、首帧 setup 成功后回写、
以及 1500ms 主题轮询里兜底对齐（用户用系统快捷键改变状态时也能跟上）。

### 拖动移动：为什么必须用「屏幕位移」而不是「窗口内位移」

Slint 的 `TouchArea` 只能给出**鼠标在窗口内的坐标** `M`。若用
`ΔM = M − M0` 移动窗口，由于 `M = S − W`（S 为鼠标真实屏幕位置、W 为窗口位置），
于是 `ΔM` 本身依赖 `W` → `W` 与 `ΔM` 互相拉扯 → 表现为拖动时持续抖动/闪烁。

**关键洞察**：鼠标的真实屏幕位置 `S = W + M × scale` 在某一瞬间是确定的，
用屏幕位移即可消掉对 `W` 的依赖：

```
按下：记录 W0，以及 S0 = W0 + M0 × scale
移动：算 S = W + M × scale，取 ΔS = S − S0
      新窗口位置 W = W0 + ΔS
```

`ΔS` 与目标位置无关 → 无循环 → 平滑不闪，**且跨平台**（不需要 Win32）。
`win32.rs` 里另留了 `start_drag()` / `start_resize()`（`SendMessageW(WM_NCLBUTTONDOWN,
HTCAPTION / HT…)`）作为系统原生拖动/缩放的备用入口，当前走的是上面的 Slint 方案。

### 已知限制

- 窗口能缩放，但内部布局是「固定尺寸 + 居中」：表格列、绘图画布仍是固定像素
  （画布 500×280 与 `src/main.rs` 的 `PLOT_W/PLOT_H` 一致），窗口拉宽后两侧留白变大，
  而不是等比放大内容；
- 顶部 8px 边框带会让「贴着窗口最上沿按下」变成纵向缩放（与原生窗口行为一致）；
- 双击标题栏切换最大化由自绘拖动区处理，Win+Up / Win+Down 等系统快捷键也生效。

### 导出清晰度

影响观感的三个因素，都已处理：

| 因素 | 处理 |
|---|---|
| 分辨率 | 支持 HD / 2K / **4K（默认）** / 8K，整体等比重绘（非位图拉伸） |
| 曲线折线感 | **按输出宽度重新采样曲线**：界面只用 260 点，导出 4K 时曲线横跨数千像素会出现折线，这里按「绘图区物理宽度 × 2」重采样（上限 20000 点） |
| 压缩伪影 | JPEG 质量由 95 提到 **98**，减少文字与曲线边缘的振铃伪影；也可直接选 PNG（无损） |

线段描边用圆盘序列，步长按「半径的一半」推进，保证相邻圆盘充分重叠（否则
高分辨率下会出现串珠状断续），边缘做 1 物理像素羽化。

## 5.13 交互动效

### 按钮：点击反馈（收缩 → 旋转加载 → 成功对勾 → 恢复）

时序与实现：

| 阶段 | 时长 | 实现 |
|---|---|---|
| 收缩成圆形 | 300ms | `animate width, height, x, y, border-radius { duration: 300ms; easing: spring(0.45); }` |
| 旋转加载 | 直至完成 | 12 个点按相位依次亮暗形成旋转彗尾 |
| 成功对勾 | — | 绿色实心 + 白色 ✓ |
| 恢复原状 | 完成后 1s | Rust 侧 `Timer::single_shot` 清除 done |

- **弹簧曲线**用 Slint 内置的 `spring(bounce)`（`bounce ∈ [-1,1]`），
  取 0.45 —— 释放时有轻微超调回弹，符合物理手感；
- **按压反馈**：`sq = pressed ? 0.96 : 1.0` 作用在宽高上（居中补偿 x/y），
  配合 **`inner-shadow-*`**（Slint 1.18 的原生内阴影）制造按下去的深度感，
  释放时由同一条 spring 曲线回弹超调；
- **旋转指示器**：Rectangle **没有旋转属性**，所以不能用 `rotation-angle`。
  改为「12 个点 + 相位推进」：每个点亮度 = `1 - 相位滞后`，随时间依次点亮，
  视觉上就是旋转彗尾。时间轴用 `animation-tick()`（不需要 Rust 定时器）；
- 指示器放在 `if root.busy:` 内 —— **不忙时不创建**，避免常驻重绘开销。

Rust 侧调度（`with_feedback`）：

```rust
set_busy(true);
Timer::single_shot(300ms, || {           // 等收缩动画播完再干活
    let ok = task();                     // 同步耗时任务
    if ok { set_done(true); }            // 成功 → 对勾
    set_busy(false);
    Timer::single_shot(1s, || set_done(false));  // 1 秒后恢复
});
```

> 说明：拟合、8K 导出等任务是同步执行的，执行期间界面会短暂无响应
> （收缩动画已播完，不影响观感）。若需要完全不卡顿，可把这些任务移到后台线程。

带反馈的按钮：【回归/拟合】【复制】【批量计算 X】【批量计算 Y】【导出曲线图片】。

### 按压动画：覆盖所有可点击控件

| 控件 | 压缩比 | 额外反馈 |
|---|---|---|
| `MyButton`（全部按钮） | 0.96 | 内阴影 + spring 超调回弹 |
| `DropDown`（下拉框头部） | 0.97 | 内阴影 + spring 回弹 |
| `MyCheckBox`（复选框方框） | 0.88 | 内阴影 + spring 回弹 |

统一做法：控件本体 `background: transparent`，可见形状交给内部 `body`
承担，通过 `body.width/height = 尺寸 × sq` 并补偿 `x/y` 居中实现缩放；
`animate` 用 `spring(0.5)`，释放时自然产生轻微超调。

### 下拉弹窗：展开状态以 `PopupWindow.is-open` 为准

**现象**：连续点箭头时，第 3 次点击没反应，第 4 次才重新唤出下拉面板。

**原因**：早期版本用 `global DdState { open-id }` 手工记录“谁在展开”。但
“点弹窗外部”的关闭是 Slint 自己做的，UI 侧收不到任何通知，而且那次点击
不会下传给箭头（被弹窗那层输入层吃掉）。于是 `open-id` 一直停在“已展开”，
第 3 次点击走了 `if (open) close()` 分支 —— 对已经关闭的弹窗再调一次
`close()`，视觉上就是“没反应”；到第 4 次才落到 `show()` 分支。

**修复**：Slint 1.18 的 `PopupWindow` 自带 `is-open`，运行时在所有关闭路径
（点击外部、选中选项、程序 `close()`、Esc、失焦）都会把它同步回 `false`，
并且官方文档的用途就是“在弹窗打开时旋转 ComboBox 的箭头”。因此：

```slint
// DropDown 组件内
property <bool> open: pop.is-open;   // 唯一状态源
ta := TouchArea {
    clicked => { if (pop.is-open) { pop.close(); } else { pop.show(); } }
}
```

配套删除：`global DdState`、`in property <int> dd-id`、`MyButton` /
`MyCheckBox` / 各输入框 `edited` 里的 `DdState.open-id = -1` 复位语句，以及
`root-box` 底层那个只用于复位状态的全屏 `TouchArea`（它其实永远收不到
“点空白关弹窗”的点击 —— 那次点击已经被弹窗自己吞掉了）。

要点：

- 展开状态**不要在 UI 里另存一份**，否则任何“Slint 静默关闭弹窗”的路径都会让它变脏；
- `close-policy: close-on-click` 时，点弹窗外部的那次点击**只用于关弹窗**，
  不会继续传给下面的控件，所以“关掉弹窗后想顺手点中某个按钮/另一个下拉框”
  需要再点一次 —— 这是 PopupWindow 的固有行为，除非改用窗口内自绘浮层，
  否则无法合并成一次点击。

### 图标一律用 Path 绘制，不用字符

字符类“图标”（`✓` `▾` `×`）在部分字体里**没有对应字形**，会渲染成小方块。
现已全部改为 `Path` 绘制：

| 位置 | 原来 | 现在 |
|---|---|---|
| 复选框对勾 | `Text { text: "✓" }` | `Path { commands: "M 3 13 L 9.5 19.5 L 21 6" }` |
| 下拉箭头 | `▾` | `Path`（展开时翻转） |
| 删除行叉号 | `Text { text: "×" }` | `MyButton { x-icon: true }` → `Path` |
| 成功对勾 | — | `Path`（白色 ✓） |

`MyButton` 新增 `x-icon: bool` 属性，启用后隐藏文字、改用 Path 画叉。


### 卡片：流动渐变描边 + 呼吸弥散背光

`FancyCard` 组件（用于反算页两张卡、帮助弹窗内容区）：

- **描边**：一条 3 倍宽的渐变带在卡片内水平循环平移，中间被内容层遮住，
  只露出 2px 边缘 —— 因为 Rectangle 无法旋转，用「渐变平移」实现等效的
  **旋转渐变描边**效果；渐变首尾同色，循环无缝。
- **背光**：卡片底部一个圆角矩形，用 `drop-shadow-blur` 做**动态模糊**，
  模糊半径与 y 偏移随 `animation-tick()` 呼吸（三角波 `0→1→0`，不依赖 sin）。

两者都由 `animation-tick()` 驱动，无需 Rust 定时器；
组件提供 `fx: false` 可关闭动画（省电 / 低性能机器）。

## 5.14 R² 上标渲染与可信度标识

### 上标 ² 显示为小方块的问题

`²`（U+00B2）在 simhei / 微软雅黑 等常见中文字体里**没有字形**，直接渲染
会得到小方块（缺字形回退）。解决办法：**不依赖字体，自己画** —— 在
`Canvas::text` / `text_w` 中识别 Unicode 上标/下标字符，改用
**0.62 倍字号 + 基线上移 0.40 倍**绘制。

```rust
fn sup_base(ch: char) -> Option<char> {
    match ch {
        '\u{00B2}' => Some('2'),   // ²
        '\u{00B3}' => Some('3'),   // ³
        // …覆盖 ⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ
        _ => None,
    }
}
```

排版侧同步处理：`text_w()` 对上标按缩小后的字号计算宽度，因此换行（wrap）
位置也正确。

### R² 可信度分级

按免疫分析（ELISA）常规质控习惯划分，界面与导出图**同步显示**：

| R² | 等级 | 徽章 | 颜色 | 含义 |
|---|---|---|---|---|
| ≥ 0.99 | High | 可信度高 | 绿 `#108a50` | 拟合优度良好，可用于反算 |
| 0.95 ~ 0.99 | Mid | 可信度中等 | 橙 `#c4740c` | 建议检查离群点或换模型 |
| < 0.95 | Low | 可信度低 | 红 `#be2d2d` | 不建议用于反算 |

- **界面**：统计行右侧显示圆角徽章（含 R² 数值），淡入出现；下方一行同色提示语；
- **导出图**：统计行右侧画同色徽章，信息区追加一条建议语，颜色与徽章一致；
- **插值模型例外**：三次样条的 R² 恒为 1，不代表拟合优度，此时**不显示徽章**，
  只保留原提示「该模型为插值…R² 恒为 1」。

徽章配色集中在 `export.rs`（`BADGE_*_BG` 常量），界面通过
`r2_colors()` 取同一组值，保证两处一致。

新增单元测试：`r2_grade_thresholds`、`r2_badge_colors_are_distinct`、
`superscript_chars_map_to_base`、`superscript_narrows_measured_width`、
`text_with_superscript_does_not_panic`。

## 5.15 圆角窗口

`Window` 元素**不支持** `border-radius`，所以圆角要靠「透明窗口 + 圆角容器裁剪」：

```slint
export component MainWindow inherits Window {
    background: transparent;      // 四角透出桌面

    root-box := Rectangle {
        x: 0; y: 0; width: 100%; height: 100%;
        border-radius: 12px;
        clip: true;               // 关键：裁掉四角
        background: Theme.win-bg;
        border-width: 1px;
        border-color: Theme.border;

        VerticalLayout { x: 0; y: 0; width: 100%; height: 100%; padding: 10px; ... }
    }
}
```

两个必须注意的点：

1. **`Rectangle` 不是布局容器**，子元素不会自动填充 —— 内层的
   `VerticalLayout` 必须显式写 `width: 100%; height: 100%`，否则会退化到
   preferred size、整个布局塌掉；
2. 遮罩 `dd-shield` 也要放进 `root-box` 内，才能被圆角裁剪。

> 若所在平台/后端不支持窗口透明（四角发黑），把 `Window.background` 改回
> `Theme.win-bg` 即可退化成方角窗口，内部 UI 不受影响。

## 5.16 外侧框线对齐

原先「视图区」有外框而下方「绘图区」没有，底部一大块内容裸着，视觉上不齐。
现在统一为同一套外框（`1px` / `Theme.border` / 圆角 `4px`）：

| 区域 | 外框 |
|---|---|
| 左：功能入口与控制 | 有 |
| 右上：数据 / 方程 / 反算 | 有 |
| 右下：绘图区 + 侧边导出面板 | **新增** |

同时去掉了画布与侧边面板遗留的 `y: 2px` 偏移（那是早期为躲边框加的 hack），
改由外层 `HorizontalLayout` 统一居中，顶边严格对齐。

## 5.17 导出面板的提示文案

原则：**静态说明越少越好，结果反馈要明确**。

- 删除了原来的长句「含图例、拟合方程、参数与 R²；按分辨率重新绘制，
  4K/8K 依然锐利。图片保存在程序所在目录。」—— 这些内容在帮助里已有，
  堆在面板底部只是噪音；
- 保留「坐标：X 轴 50 一格，Y 轴 0.5 一格」（与当前刻度设置强相关，有用）；
- **导出成功后**在按钮下方出现一个着重标注的块：

```slint
if root.export-saved-show: Rectangle {
    background: Theme.ok-soft;      // 柔和绿底
    border-color: Theme.ok-solid;   // 绿色边框
    // ✓ 已保存到程序所在目录
    // <文件名>
}
```

用带底色 + 强调色边框 + `Path` 对勾，比一行灰字显眼得多；
文件名从 `path.file_name()` 取，只显示文件名（完整路径仍在状态栏）。

Rust 侧：导出成功设置 `export-saved-show/name`；**导出失败或清除数据/重新拟合时
主动清掉**，避免上一次的成功提示误导用户。

## 5.18 界面字体：内嵌 Mi Sans（不依赖系统安装）

字体文件放在 `ui/assets/`，**编译期打进二进制**，运行时不读任何字体文件：

```
ui/assets/MiSans-Regular.ttf    1.6 MB   → 界面 + 导出图
ui/assets/MiSans-Demibold.ttf   1.6 MB   → 界面 font-weight:700
```

### 三个接入点

| 位置 | 做法 |
|---|---|
| 界面 | `ui/main.slint` 顶部 `import "assets/MiSans-Regular.ttf";` 与 Demibold 同上，Slint 编译器内嵌 |
| 界面族名 | `default-font-family: "MiSans, Mi Sans, Microsoft YaHei, …"` |
| 导出图 | `src/export.rs`：`const EMBEDDED_MISANS: &[u8] = include_bytes!("../ui/assets/MiSans-Regular.ttf");` |

`build.rs` 里本来就有 `cargo:rerun-if-changed=ui/assets/*.ttf`（现在保留），改字体会自动重编译。

### 为什么要子集化

完整 Mi Sans 单字重 **7.7 MB**；两个界面字重 + 导出副本 ≈ 24 MB。
子集化后单份 **1.6 MB**，exe 只增大约 **5 MB**。

字集：ASCII + Latin-1 + 常用科技符号 + CJK 标点/全角 + **GB2312 全部汉字
（6763）** + 少量 GBK 常见字，共 **7436 字形**。
生僻字由 `default-font-family` 的 fallback 链回退系统字体兜底 → **不会变方块**。

需要扩字集：改 `tools/fonts/build_font_subset.py` 里的字符集后重跑即可。

### 两个关键坑

1. **不要用 `--obfuscate-names`**：pyftsubset 该选项会把字体名混淆成乱码
   （实测变为 `.\x7f`），导致 `default-font-family: "MiSans"` 匹配不上、字体不生效。
2. **两个字重必须统一族名**：Mi Sans 各字重原生的 family 是独立的
   （`MiSans Demibold`、`MiSans Heavy` …）。必须把 name 表改成
   `family="MiSans"` + `usWeightClass=400/600`，否则 `font-weight: 700`
   只会由引擎**合成**粗体，中文字形观感明显变差。

### 许可

Mi Sans 由小米发布。**请自行确认其使用条款符合你的分发/商用场景。**


## 5.19 一步到位的剪贴板粘贴（按钮直读 + Ctrl+V 接管）

目标是「少一次点击、少一个弹窗」：原来点【粘贴 / 导入数据】会弹出一个 620×460 的
`PopupWindow`，里面再放输入框 + 【从剪贴板粘贴】+【解析填充】三步。现在整块弹窗已经删掉。

### 两条入口，一条实现

| 入口 | 触发链 |
|---|---|
| 点【粘贴 / 导入数据】 | `clicked` → `root.paste-from-clipboard()` → Rust `on_paste_from_clipboard` → `arboard` 读剪贴板 → `apply_table_paste` |
| 在【数据输入】页按 Ctrl+V | Win32 子类化过程 `WM_KEYDOWN` 截获 → `clipboard_text()` 读剪贴板 → `looks_like_table()` 通过 → `slint::invoke_from_event_loop` 抛回事件循环 → `ui.invoke_paste_block()` → `on_paste_block` → `apply_table_paste` |

两条路最后都落到 `parse_table_text()` + `fill_table()`，所以状态栏提示、行数扩展、
`clear_results()` 的行为完全一致，不会出现“点按钮和按快捷键结果不一样”的割裂感。

### 解析规则（`parse_table_text`）

1. **分隔符**按优先级尝试：制表符 → 分号 → 逗号 → 任意空白（Excel 复制出来的就是制表符）。
2. **空行丢弃**；每行取前两列，多余列忽略（除下面第 4 条的序号列）。
3. **X 必须是数值**；Y 允许为空（单列导入），给了就必须是数值。不满足的行计入 `skipped`。
   → 这就是**表头自动跳过**的实现：`X\tY`、`浓度\tOD` 这类行不是数值，自然被跳过，并在状态栏如实报告「跳过 N 行」。
4. **序号列自动丢弃**：每行都≥3 列、且首列正好是 `1,2,3…` 时丢掉首列（Excel 里带 “No.” 列的常见格式）。
5. **单列数据**整列填进 X、Y 留空，状态栏明示「单列，已填入 X 列」——避免用户以为程序“只填了一半”。

### Ctrl+V 为什么必须在 Win32 层拦

Slint 1.18 的 `TextInput` 在自身 `key-pressed` 里对 `StandardShortcut::Paste` **自己消费**
（`paste_clipboard` → `insert(text)`），而且焦点元素先收到事件、之后才向上冒泡，
所以 `FocusScope::key-pressed` 根本拦不住；公开 API 也没有窗口级按键钩子。
结论：只能在窗口过程里提前吞掉按键。

本程序 `src/win32.rs` 本来就为无边框窗口子类化了窗口过程（`GCLP_WNDPROC` → `subclass_proc`
→ `CallWindowProcW` 链式转发），正好是现成落点：

```rust
if msg == WM_KEYDOWN && wparam == VK_V && GetKeyState(VK_CONTROL) < 0 && CURRENT_VIEW == 0 {
    if let Some(text) = clipboard_text() { if looks_like_table(&text) { cb(text); return 0; } }
}
```

两个实现细节值得记住：

- **窗口过程里不能直接调 Slint**（不是 UI 线程），必须 `slint::invoke_from_event_loop` 抛回去；
  同时 `return 0` 把按键吞掉，Slint 收不到就不会把整段文本塞进当前单元格。
- `CURRENT_VIEW` 由 Rust 侧 `set_view()` 同步写入（`on_set_view` 里同时 `ui.set_view(v)` +
  `win32::set_current_view(v)`），**只在 view 0（数据输入）接管**；反算页的单元格粘贴仍走 Slint 原生行为。

### 什么情况「不接管」（`looks_like_table`）

判据刻意保守，宁可交还给单元格粘贴，也不要误吞用户想粘进单个格子里的内容：

- 单行且**没有制表符** → 不接管（保护「往单元格粘一个数」，以及「本底」输入框支持 `0.1,0.2,0.3` 这种写法）。
- 否则要求**最后一个非空行整行都是数值**：普通文字段落几乎不可能满足。
- 通过时才读剪贴板；真正的中文段落、说明文字不会被抢走。

### 另外改掉的一处：视图切换走回调

原来 UI 里有 4 处 `root.view = n` 直接赋值，这样 Rust 侧不知道当前页。
现在统一改成 `root.set-view(n)` + `on_set_view`，Rust 在同一个回调里同步 `CURRENT_VIEW`，
这就是 Ctrl+V “只在该接管的地方接管”的开关。

### 多实例 / 残留进程：为什么窗口查找必须限定「本进程」

这一条是实测踩出来的，非常隐蔽：`setup()` 原来用 `FindWindowW(null, 标题)` 按标题找窗口。
如果此时机器上还有**另一个同名实例**（比如上一次启动的进程没退干净、或用户同时开了两个），
第二次启动拿到的是**别人的 HWND**，而 `SetWindowLongPtrW` 跨进程是无效的：

- 子类化静默失败（读回 `GWLP_WNDPROC` 得 0），Ctrl+V 接管、边缘缩放、最大化判定**全部失灵**；
- 表面上程序一切正常（Slint 自己照常画界面、照常收键），所以极难发现；
- 排查手法：在 `subclass_proc` 里临时把 `msg` 写进临时文件——**一条日志都没有**，
  就说明过程根本没进消息链；再看 `GetWindowThreadProcessId(hwnd)` 的 PID 与本进程不同，即定位。

现在改成 `EnumWindows` + `GetWindowThreadProcessId`，只挑 **PID 属于自己 + 标题完全一致**的
顶层窗口；缓存句柄失效时也会再校验一次 PID。这样开几个实例都互不干扰。

### 顺带修掉的一个 bug：「复制结果」复制了输入列

反算页的 `copy_calc_results` 原来取的是 `CalcRow` 的 `r.1`，而 `CalcRow` 的字段顺序是
`(no, input, output, note)` —— `r.1` 是**用户输入的 Y**，`r.2` 才是算出来的 X/Y。
于是「复制结果」把输入值又复制了一遍（状态栏还写着“已复制 4 个X值”）。
现在改为过滤并复制 `r.2`（空结果行跳过）。

本轮新增的用例（`src/main.rs` / `src/win32.rs` 末尾的 `mod tests`）：

- `parse_table_text`：两列 TSV 带表头（表头计入“跳过”）、单列只填 X、三列自动丢序号列、
  逗号/分号/空格分隔、科学计数法、纯文字一行都不接受；
- `looks_like_table`：单个数值不接管、单行逗号列表不接管、两行/一列数值接管、
  普通中文段落不接管。

> 现状：`cargo test` **38 个用例全绿**。迁移后一度有 3 个断言失败，查下来都是测试自身写错了，已修正
> （模型没改）：
> `four_pl_recovers_parameters` / `hill_recovers_ed50` 对 `params` 里**已经是实际值**的 C、k 又做了一次 `exp()`
> （`exp(50)=5.18e21`、`exp(30)=1.07e13` 正是当初报出来的数）；`r2_grade_thresholds` 则与它自己的注释
> （“非有限值按最低处理”）矛盾，把 `+∞` 期望成 `High`，改为 `Low` 并补了 `-∞` 用例。
