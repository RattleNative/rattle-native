# Rattle Native · 快速入门

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native 是一个实验性的原生桌面应用框架。用 TSX 编写界面，由 Rattle 编译，再用 Rust 运行生成的 `.rshb` 文件。编译器在本地解析 `@rattlenative/core` 和 `@rattlenative/ui`。已有项目可以继续使用 `./rsh`、`rsh` 和 `rsh/ui`。

可以用 `./rtn` 代替 `./rattle-native`，两个命令接受相同的参数。配置优先读取 `RTN_*`。例如，只有未设置 `RTN_RENDERER` 时才会读取 `RSH_RENDERER`。

[TSX、组件与数据](tsx.md)

## 配置开发环境

在 x86-64 Linux 上，先在 `../rattle/rattle` 构建 Rattle，然后安装 Bazel 9.3.1、支持 2024 edition 的 Rust 工具链、Node.js、npm、`pkg-config` 以及 SDL3、Pango、Cairo 和 SQLite 的开发包。以下命令均在项目根目录运行。

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

启动脚本优先使用 `../rattle/rattle/build/bazel`，也可以通过 `BAZEL` 指定其他路径。首次构建可能需要几分钟。只有 TSX 需要 npm 包。打开窗口需要图形桌面和支持相应语言的字体。

## 运行第一个界面

使用 `./rattle-native` 调用项目中的脚本。没有图形环境时，只需运行第一条命令，即可查看初始状态和每次操作的结果。

```sh
./rtn inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![设计看板上有一张进行中的卡片](../board.png)

打开[看板](../../examples/board.rsh)，点击 **Finish**，卡片就会移到已完成列。第二次执行 `@toggle` 会将它移回原位。

## 编辑 TSX 界面

第一条命令会在[记分牌](../../examples/tailwind.tsx)上给 Violet 加两分、Mint 加一分。第二条命令会打开新窗口，并监听文件变化。

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

先加一分，再将 `bg-violet-100` 改为 `bg-amber-100` 并保存。背景色会改变，分数会保留。即使出现类型错误，仍可操作上次成功编译的界面。

## 浏览十万本书

安装 Python 3 后，任选一条命令运行。每条命令都会创建独立的 SQLite 临时数据库，退出时自动删除。第一条会打开[图书浏览器](../../examples/paged.tsx)，第二条可以直接在终端运行。

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

将焦点移到表格，按 End 查看最后八条记录。终端输出中可以找到 `page 99992..100000 of 100000 (8 resident)`。按页数排序后仍会选中 ID 100000，接着搜索 `099999` 就只剩一本书符合条件。

![最后八本书，已选中 ID 100000](../paged.png)

## Cargo 和 Bazel 依赖配置

Cargo 包和 Bazel 模块名称为 `rattle_native`。若要保留 `use rsh::…`，请在 `Cargo.toml` 的 `rsh` 依赖项中添加 `package = "rattle_native"`。要保留 `@rsh//…` 标签，请使用 `bazel_dep(name = "rattle_native", repo_name = "rsh")`，并更新覆盖配置中的模块名称。

启动脚本使用 `//compiler:rtnc`。现有脚本仍可构建 `//compiler:rshc`，在 `bazel-bin/compiler/rshc` 获得相同的编译器。

[依赖配置示例](../../README.md#cargo-and-bazel-dependencies)

## 验证更改

第一条命令会测试编译器和运行时。第二条会检查 TypeScript 类型、两种 TSX 引擎和示例。

```sh
./rattle-native test
npm test
```

运行 `cargo test --locked --no-default-features --features software-drawing` 可在不打开窗口的情况下检查文字裁剪。[绘图基准测试](../software-drawing.md)在首次绘制后固定滚动位置，测量重复重绘 18 像素宽区域的耗时。

[树更新证明](../../diff/proofs/Lib.antt)验证应用补丁后能否还原目标树。Rust 事件处理、绘制和 SQLite 查询另有测试。

[TSX、组件与数据](tsx.md)

## 许可证

Rattle Native 采用 [Apache 许可证 2.0 版](../../LICENSE)。
