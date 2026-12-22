# Pure Rattle Desktop

这个独立实验用 Rattle 显示一个 600 × 420 的多语言窗口。单击 **Add one** 使计数加一，关闭窗口后计数清零。它不读写应用数据，也不经过 TSX 或原有的 Rust 运行时。

在 x86-64 Linux 桌面上准备 Bash、C 编译器、pkg-config、SDL3、PangoCairo 和 Cairo 开发文件以及 Noto Sans CJK 字体。默认使用已完成自举的 `../rattle/rattle`，其中应有 `build/rattle` 和 `build/stage5`。也可以用 `RATTLE_ROOT` 指定绝对路径。从仓库根目录运行以下命令。

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

运行 `./poc/pure-rattle/test.sh` 会启动隔离的 Wayland 会话。还需要 Sway、grim、wayland-scanner、Wayland 客户端开发文件、binutils、Python 3 和 ImageMagick 7。如果找不到协议文件，请将 `POINTER_XML` 设为 `wlr-virtual-pointer-unstable-v1.xml` 的绝对路径。

测试检查缺失字形、按钮外单击、两次递增和正常关闭。截图、日志和链接信息保存在 `out/pure-rattle/test.*`。画面差异应限于 452 × 114 的计数区域，SDL 后端可能更新更大范围。

编译器内含用 Rust 构建的 AnTT。应用使用 Rattle 标准库，通过 C ABI 调用原生库，只用 C 读取 SDL 事件联合体。独立链接需要 `--unproved`，该实验未经形式化证明。符号检查无法确定所有间接依赖的实现语言。
