// 构建脚本，只做一件事：把程序图标编译进 exe。
//
//   1. 用 build/icon.rs（纯 Rust 光栅化 + 手写 ICO/PNG 容器）生成图标，不依赖外部素材；
//   2. Windows 下把 ICO 作为资源嵌入 exe（资源 id = 1）；
//   3. src/main.rs 启动前调用 rune::set_app_icon_resource(1)，窗口标题栏 / 任务栏 / Alt+Tab 都用它。
//
// 旧的 Slint 代码生成已移除（界面由 src/ui/ 的 Rune 视图层直接绘制）。

#[path = "build/icon.rs"]
mod icon;

use std::path::PathBuf;

fn main() {
    // 内嵌字体走 include_bytes!，改动字体文件后要重新编译
    for f in [
        "ui/assets/MiSans-Regular.ttf",
        "ui/assets/MiSans-Demibold.ttf",
    ] {
        println!("cargo:rerun-if-changed={}", f);
    }
    println!("cargo:rerun-if-changed=build/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    // PNG（64px）：非 Windows 平台的窗口图标备选；Windows 用 ICO 资源即可
    let png = out_dir.join("appicon.png");
    if let Err(e) = icon::write_png(&png, 64) {
        panic!("生成 appicon.png 失败：{}", e);
    }

    if target_os == "windows" {
        let ico = out_dir.join("appicon.ico");
        if let Err(e) = icon::write_ico(&ico) {
            panic!("生成 appicon.ico 失败：{}", e);
        }
        let rc = out_dir.join("appicon.rc");
        let esc = ico.display().to_string().replace('\\', "\\\\");
        std::fs::write(&rc, format!("1 ICON \"{}\"\n", esc)).expect("写入 appicon.rc 失败");
        // embed-resource 2.5 的 compile 自行 panic 报错，无需处理返回值
        embed_resource::compile(&rc, embed_resource::NONE);
    }
}
