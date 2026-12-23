# RSH2 / RSH4 / RSH5 / RSH6 / RSH16 契约与 Rattle 窗口

R3 支持可调整大小的 Linux 窗口、键盘焦点、部分样式和单行表单。Rust 仍为默认运行时。UTF-8 输入最多 4 MiB，每行一条记录，字段用空格分隔，数字为十进制 u32。标题与标签最多 512 字节，保留内部空格，不可全为空白。

| 记录顺序 | 规则 |
| --- | --- |
| `version count title` | 1–128 个状态，从 0 开始。 |
| `Q name "text"`, `G name 0`, `G name 1` | RSH4、RSH5、RSH6 和 RSH16 在样式与键之前最多声明 128 个名称唯一的文本或标志信号，每条最多 512 字节。 |
| `Y selector property=value …` | RSH6 和 RSH16，在键和节点前声明。命名规则逐项覆盖基础样式。 |
| `K key name` | 可选。键和名称均唯一，键必须出现在快照中。名称最多 512 字节，用点分隔非空的字母、数字、下划线或连字符片段。 |
| `N R`、`N C`、`N T text`、`N V number`、`N B label` | 行、列、文本、状态值、按钮。索引从 0 开始，最多 64 × count 个节点。 |
| `N I name placeholder`, `N L template` | RSH4 / RSH5 / RSH6 / RSH16 · 单行输入框和包含 `{name}` 的标签。 |
| `N X name label` | RSH16 复选框直接切换标志的 0 和 1。 |
| `S key:parent:index …` | 每个状态依次对应一份前序快照，含 1–64 个节点。父节点为根 0 或仍打开的容器，最多嵌套 16 层。键非零且在快照内唯一，跨状态类型固定。索引必须存在，V 等于状态编号。 |
| `E from slot to op …` | 源状态与目标状态均存在。每个按钮位置恰有一条边或一个清空或新增操作，位置从 0 开始，其他节点不可有边。 |
| `A from slot clear name` | RSH4 / RSH5 / RSH6 / RSH16 · 清空文本信号并同步更新所有绑定。 |

每个目标位置用 `.` 保留、`Mkey:parent` 移动或 `Pkey:parent:index` 写入。所有移动都读取原树，操作数决定新长度。结果必须等于目标快照，优先保留，其次移动。加载失败以 2 退出，不输出首帧。`invalid:` 表示内容错误，`unsupported:` 表示超出子集，包括其他版本、未支持的属性与存储。不会回退到 Rust。

## 内存列表

Studio checklist 支持实时筛选，Reading queue 演示双行标签。每份列表默认上限为 128 条。新增时去除首尾空白，成功后清空草稿。草稿为空白或列表已满时保留原值。ID 按新增顺序递增，删除后不复用。

搜索会去除首尾空白，转换为小写后匹配子串。上下移动仅交换相邻的可见行，计数包含隐藏行。按下和松开鼠标时目标 ID 不同会取消点击。行首可放标签、复选框或最多四行的标签列，后面最多三个按钮。可编辑完成状态。暂不支持任务改名和持久化。

RSH5 · `J name`, `N U name filter`, `W …`, `A from slot push name draft`, `{name.open}`, `{name.done}`

```sh
"$run/replay" draft=Map 2 draft=日記 2 query=map 7:1:toggle 5 < "$run/tasks.rshb"
```

## 虚拟列表

可选的 Rattle 测试入口接受 `--list-limit=N`（1 至 10,000）和多个 `--prime=ACTION`，在首帧前执行操作。命令行参数可能被其他进程读取，仅使用合成数据。将 `run` 设为 `run.sh` 输出的目录，以下命令会在内存中添加一万条任务。

列表保留完整滚动高度，只为可见或部分可见的固定高度行创建控件。Tab 可以跳到屏幕外的行。所有数据仍在内存中，查询改变时扫描并缓存匹配位置，滚动时复用。`--trace-viewport` 记录滚动位置、创建的单元格数和可见 ID。`--full` 对全部匹配行布局并完整重绘，供逐帧比较。`viewport.json` 中的单元格数仅反映布局工作量。

```sh
./runtime/rattle/build.sh
python3 -I tests/conformance/virtual.py "$run" --demo
```

## 只读 SQLite 分页实验

按下方说明准备环境，另需 SQLite 开发文件、FTS5 trigram 和 Cargo 的 `sqlite` 离线依赖。运行 `nice -n 15 ./tests/conformance/paged.sh`，在 `out/paged.*` 查看 `results.txt`、逐页记录和 `versions.txt`。测试只编译一次 [TSX 示例](../tests/conformance/paged.tsx)。Rust 创建表和索引，Python 写入十万条合成数据，独立核对两端的记录数、位置、索引使用情况、ID、书名和作者。

[分页缓存](../runtime/rattle/paging/src/cache.rt)最多保留三个可见范围。显示 8 行时最多保留 24 行，另有暂存区和 SQLite 缓冲区，此数字不代表进程内存用量。更改筛选文本会回到开头。读取失败或数据库版本发生变化时停止输出新画面。查询过短或索引不可用时，同步逐行匹配 Unicode 文本。测试使用写入端提供的索引格式。

独立的无窗口程序默认支持示例中的只读 RSH24 Book 表格，可见范围为 1–32 行。常规加载器、窗口和默认值保持不变。纯缓存测试由 Bazel 检查，SQLite 程序使用 `--unproved` 链接。

## 可选的原生 Book 表格窗口

准备好 Linux POC 依赖、SQLite、Sway、wtype、grim 和 ImageMagick，运行 `nice -n 15 ./tests/conformance/paged.sh --window`。[测试](../tests/conformance/paged_window.py)在隔离的 Wayland 显示环境中，使用已建索引的合成数据库副本启动[窗口](../runtime/rattle/paging/window.rt)，保存局部和完整重绘截图、像素哈希、两端状态与更新区域。要在自己的桌面预览，请分别将输出的 Evidence 和 Window evidence 路径设为 `run` 和 `window`。

```sh
"$window/desktop" "$run/paged.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")"
```

单击行或用上下键选择。滚轮、Page Up、Page Down、Home 和 End 滚动时保留选中 ID。单击搜索框或按 Tab 获取焦点。文本从末尾添加，Backspace 删除一个字素，Esc 取消组字或清空筛选。只有已提交的文本会改变结果，仍匹配的选中行会回到可见范围。日志包含查询文本和可见行，仅限合成数据。独立测试窗口默认为只读，使用 `--unproved` 链接。

输入时先显示草稿，停止输入 120 毫秒后，[后台搜索](../runtime/rattle/paging/filter.rt)会通过独立的只读连接查询。显示 `Searching…` 时，记录数和数据行仍对应上一次成功的查询。更改草稿或选中行会取消旧请求。更新前会检查请求序号和数据库版本。显示 `Search failed` 时恢复查询文本并保留原数据。关闭窗口时取消搜索，等后台线程结束后再释放 SDL 资源。启动、普通滚动和无窗口重放仍同步执行。

`--window` 包含[交错操作测试](../tests/conformance/filter_window.py)。测试版使用相同的 Rattle 目标文件，通过 C 回调暂停扫描或延迟返回结果，验证连续输入、过期结果、选择变化、取消、锁库失败与重试、显示前外部写入及搜索中关闭窗口。锁库和写入仅在合成数据库副本上执行。各场景的截图和 `events.log` 位于 `$window` 下，人为暂停的时间无法用于评估性能。

## 在测试副本中编辑单元格

仅用合成数据运行 `nice -n 15 ./tests/conformance/paged.sh --edit`。将输出的 `Evidence` 和 `Window evidence` 路径分别赋给 `run` 和 `window`。[编辑器](../runtime/rattle/paging/cell.rt)需要[可编辑示例](../tests/conformance/editable.tsx)，每次启动都要指定尚未创建的目录。源数据库以只读方式打开，所有写入都在标有 `TEST COPY` 的副本上进行。

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-1"
```

双击 Title 或 Pages，也可以单击后按 Enter。输入会替换原值，Enter 保存，Esc 取消，关闭窗口会丢弃草稿。书名必须是非空白的单行文本，最多 120 个 Unicode 码位。页数须为 1 到 5000 的整数。ID 和作者只读。

[保存](../runtime/rattle/paging/sqlite/write.rt)时，同一个同步事务会更新 SQLite 和 FTS5，并准备筛选后的数据页。提交成功后才更新界面。数据行可能不再匹配查询，选中的 ID 仍会保留。如果数据库忙，回滚后会保留草稿，解锁后按 Enter 即可重试。[回滚测试](../tests/conformance/editable.py)和[窗口测试](../tests/conformance/cell_window.py)覆盖单元格和批量编辑。窗口测试还需要 `wl-copy` 和 `wl-paste`，两者均在隔离的 Wayland 桌面运行。

### 粘贴、撤销和重做

退出单元格编辑模式，选中可见行后按 Ctrl+V。每行填写书名，可在书名后加上 Tab 和页数。各行列数须一致。粘贴从 Title 开始，跳过 Author，范围不能超出可见行。示例一次显示八行。字段验证失败时会指出首个错误的行 ID 和字段，整批都不会保存。

Ctrl+Z 撤销一批，Ctrl+Shift+Z 或 Ctrl+Y 重做。单元格保存和批量粘贴共用最近 32 条操作记录。撤销和重做都按原始 ID 操作，并重新选中首行 ID，即使该行被筛选隐藏也一样。只有成功提交新更改才会清除可重做的记录。关闭窗口后历史会清空，副本保留已保存的值。

### 可选的后台写入

测试窗口默认同步保存。在新副本目录后添加 `--async-writes` 可启用[写入队列](../runtime/rattle/paging/queue.rt)，需要串行化模式的 SQLite 连接。后台线程按顺序处理命令，窗口保留上一次提交的画面。包括正在执行的命令在内，最多接受八条，超出时拒绝新增。每次排队的粘贴操作都保留当时的剪贴板文本和可见行 ID。如果目标行已离开可见范围，该次粘贴就会失败。导航可能需要等到队列清空后才执行。

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-2" --async-writes
```

使用 `--async-writes` 时，后台线程先保存结果，再发送专用的 SDL 事件。只有窗口线程能取走结果，重复通知不会重复应用。如果写入期间 250 ms 内没有事件，窗口会检查是否遗漏通知。如需对照旧版的 8 ms 轮询，请将 `--async-writes` 换成 `--poll-writes`。

关闭窗口时会等待已接受的写入。写入失败会取消后续命令和关窗请求。按 Ctrl+S 仅重试失败的命令，按 Esc 关闭提示并返回尚未保存的单元格草稿。处理完毕后可再次关闭窗口。[窗口测试](../tests/conformance/write_window.py)另用测试版本在 COMMIT 前暂停，检查执行顺序、回滚和关窗等待。暂停时间不用于性能测量。

### 测量写入延迟

在 Linux 上安装窗口测试所需工具后，运行 `nice -n 15 ./tests/conformance/paged.sh --bench`。[测试程序](../tests/conformance/write_timing.py)在隔离的 Wayland 桌面上使用十万条带 FTS5 索引的合成图书数据，每轮创建新副本。一个循环会粘贴八行书名和页数，再依次撤销、重做、撤销。`single` 等每次数据更新后才发送下一键，`burst` 一次发送四键。每种模式和节奏各运行四轮，每轮预热四个循环，再测量 25 个循环。

[测量程序](../tests/conformance/write_timing.c)与常规窗口使用相同的 Rattle 目标文件。`summary.csv` 中的 `dispatch_us` 是按键在 SDL 队列中的等待时间。`first_us` 计算每组输入到首次画面响应的时间，可能只有保存提示。`data_us` 计算各键到已提交数据行更新的时间，`group_us` 则算到整组最后一次数据更新。`transaction_us` 从 BEGIN IMMEDIATE 到 COMMIT，包含索引更新和数据页准备。画面测量终点为 SDL 更新接口返回，不含物理屏幕延迟。RSS 是整个进程的常驻内存，单位为 KiB。

每组比较同步写入（`sync`）、8 ms 轮询（`poll`）和 SDL 事件通知（`queued`）。`postcommit_us` 记录 COMMIT 返回到 SDL 完成提交更新数据行的时间。`safety_timeouts` 是包括预热在内的后备检查次数。

`trials.csv` 记录每组测试的主机负载。如果任一轮 CPU 空闲率低于 50%、CPU 压力超过 10%，或窗口与写入线程的调度等待时间合计超过总耗时的 5%，三种模式都会重跑。`events.csv` 保留所有测量事件，摘要仅统计通过负载检查的组别。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-journals`，在合成数据副本上比较默认的 `DELETE` 回滚日志与 `TRUNCATE`、`PERSIST`。三者都使用 SDL 通知和相同的 SQLite 同步设置。`trials.csv` 记录实际设置和关闭后的日志大小。保留的日志可能含有旧值。只有测试程序会切换模式。`--edit` 还会在各模式下阻止 COMMIT，检查回滚、FTS5 和重试。

两种测量都将事务拆分为 BEGIN、刷新页面以外的 SQL 准备、数据行更新、显式 FTS5 操作、页面刷新、COMMIT 和其他耗时。`commit_us` 包含 SQLite 延后执行的工作。`slowest.csv` 收录每种模式和节奏通过负载检查后最慢的 20 笔事务，可逐笔比较各阶段耗时。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-io` 可重复日志比较，只有副本的写入连接会使用[测试 VFS](../tests/conformance/commit_io.h)。需要 Linux 上 SQLite 的 `unix` VFS 和第 3 版文件接口。`db_sync_us` 和 `journal_sync_us` 分别是 COMMIT 期间主数据库和日志的 `xSync` 耗时。CSV 还记录同步次数、写入耗时与成功写入的字节数、删除或截断日志的耗时，以及剩余时间 `commit_other_us`。这些分项已包含在 `commit_us` 中，不含事务中较早的写入。VFS 调用耗时包含调度等待，无法据此推断设备延迟或断电时的数据完整性。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-wal`，比较 DELETE 和自动 checkpoint 阈值为 1,000 页、100 页的 WAL。每个副本的写入连接都会核对 `synchronous=FULL`。WAL 模式下，日志字段测量 WAL 文件。`checkpoints.csv` 按 COMMIT 是否回写主数据库分组，无法统计未回写页面的 checkpoint 尝试。`trials.csv` 记录关窗前后的 WAL 大小和从请求关窗到进程退出的时间。

[恢复测试](../tests/conformance/wal_recovery.py)使用 1,000 页阈值，涵盖读者持有旧快照、SQLite 否决撤销事务、撤销提交前后进程突然退出，以及 Rust 和 Rattle 重新打开同一数据库。这里只模拟进程中断。外部连接完成 TRUNCATE checkpoint 后，即使数据行未变，`data_version` 也可能改变，导致撤销被拒绝。测试用 `LIMIT` 标记并核对防覆盖检查仍有效。数据库打开期间需保留 WAL 和共享内存文件。常规运行时保持原有日志设置。

运行 `nice -n 15 ./tests/conformance/paged.sh --wal-check` 可单独验证恢复和写入冲突，无需打开窗口或测量性能。需要支持 `sqlite3.Connection.serialize` 的 Python 3.11 或更高版本。`guard.csv` 中的 `control` 沿用原写入流程，`pin` 在两次写入之间保留读取快照，`late` 让外部连接先完成 TRUNCATE 再获取快照。外部连接分两次提交修改和还原后，整个数据库可能逐字节相同。测试确认撤销操作仍会拒绝覆盖。

只有[测试程序](../tests/conformance/wal_probe.c)会额外保留快照。它会阻塞 TRUNCATE，仍可能错过刚提交后的 checkpoint。对比 `idle-control.csv` 和 `idle-pin.csv` 可查看编辑器空闲时，外部连接提交 64 次、每 16 次执行一次 PASSIVE checkpoint 的 WAL 文件大小变化。测试还确认编辑器关闭后可完成 TRUNCATE。

同一命令还会生成 `managed.csv` 和 `cycles.csv`。前者比较单独执行 checkpoint、外部回滚和外部提交后的 PASSIVE 与 RESTART。后者每组执行 163 次编辑（一次粘贴与 81 对撤销、重做），比较有无读取方持有旧快照的情况。另一条连接执行 checkpoint，遇到锁定不等待。编辑器保留原有快照检查，不额外保留读取快照。

请同时查看 `busy`、`frames` 和 `copied`。PASSIVE 返回 `busy=0` 时，仍可能有帧尚未写回。其他写入方持有锁时，即使所有帧都已写回，RESTART 仍可能返回 `busy=1`。这两组测试等编辑器退出才执行 TRUNCATE，如果被读取方阻塞，则在其释放快照后重试一次。其他工具在编辑期间截断 WAL 仍可能触发前述 `LIMIT`。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-passive`，比较 DELETE、WAL 自动 checkpoint（1,000 页）与 WAL [测试用后台线程](../tests/conformance/passive_worker.h)（`walbg`）的异步写入队列。三者均使用 FULL。后台模式关闭副本写入连接的自动 checkpoint，每新增 1,000 个 WAL 帧就请求 PASSIVE，检测到 WAL 复用时重新计数。请求可以合并，阈值不限制文件大小。

三个不计时的窗口测试在每次成功提交后发出请求，验证撤销和重做排队时关闭窗口、粘贴被否决后重试，以及旧读取事务阻塞 TRUNCATE。关闭时先等待后台工作结束并关闭写入连接，再尝试 TRUNCATE。测试程序释放读取事务后重试。计时期间的负载检查包括后台线程的调度等待。`trials.csv` 的 `bg_*` 包含预热，`events.csv` 的 `checkpoint_write` 只统计写入连接在 COMMIT 期间对主数据库的写入。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-hybrid`，比较 WAL 自动写回（`wal1000`）、后台写回（`walbg`）和混合模式（`walhybrid`）。混合模式在 50 毫秒内没有新提交时在后台执行 PASSIVE。当 WAL 累积到 1,500 帧时，写入线程也会在 COMMIT 后执行 PASSIVE，耗时计入事务测量。若 WAL 继续增长，每新增 1,000 帧才重试一次。这些实验参数无法保证文件大小上限。

`idle/idle.csv` 和 `stale-reader/idle.csv` 分别记录没有旧快照和读取方持有旧快照时，每次快捷键操作后的写回进度。关闭窗口时跳过尚未到期的空闲计时器，等待已开始的工作。两项混合模式测试都使用 Linux pidfd 退出通知生成 `close.csv`。每个中位数涵盖四轮，两种输入节奏各两轮。可选的 150 毫秒停顿发生在关闭请求之前，不计入耗时。之前的测试通过轮询检测进程退出，关闭时间不宜直接比较。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-async-hybrid`，比较 `walbg`、`walhybrid` 和 `walasync`。在 `walasync` 中，1,500 帧阈值和空闲 50 毫秒触发的写回都由同一后台线程处理。写入线程无需等待写回完成，关闭窗口时仍会等待后台工作结束。`trials.csv` 中的 `high_runs` 记录后台阈值写回次数，`high_blocked` 记录忙碌或未完成的次数，`high_overlap` 记录后台线程在登记完成之前已观察到新提交的次数。

`gaps.csv` 中三组额外对照各执行 116 次编辑，每 16 次暂停输入至少 150 毫秒并核对数据行和 FTS5。`gaps-*/boundaries.csv` 记录每段最后一次提交的 WAL 帧数与暂停后的文件大小。复用帧时文件大小可能保持不变。这三组不计入延迟统计。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-backpressure`，比较 `walasync`（不等待）、`walwait4`（4 毫秒）和 `walwait10`（10 毫秒）。只有高水位请求后的下一次写入可能在 BEGIN IMMEDIATE 前等待。后台写回一旦返回，即使忙碌或未全部写回，写入线程也会继续。以单调时钟计算的期限到达时也会继续。界面线程不参与此等待，关闭窗口时仍会等待后台工作结束。

等待已计入 `begin_us` 和 `transaction_us`。`events.csv` 中正数的 `ticket` 表示对应的写回请求。若有请求但 `backpressure_us` 为零，表示后台工作已完成。`timeout` 记录是否超时。调度可能使实际唤醒时间晚于期限。`trials.csv` 包含预热。两种等待模式还会在关闭测试中暂停后台工作，确认撤销只超时一次，重做能继续执行。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-adaptive`，比较不等待、固定 10 毫秒上限和 `waladaptive`。自适应模式首次达到 1,500 帧时不等待。只有上一次高水位写回已全部完成，且 WAL 没有复用迹象又增加 1,000 帧时，下一次写入前才最多等待 10 毫秒。帧数下降就重置判断。上一次写回仍在进行或未全部写回时不等待。

每轮的 `decisions.csv` 记录自适应模式在高水位时的决定。测试程序重放帧数，核对哪些写入可以等待。不计时的 `stalled` 对照组会暂停第一次满足等待条件的写回，直到 116 次编辑全部完成。测试确认只超时一次，并在恢复后台工作前检查数据行和 FTS5。这项策略无法保证 WAL 大小上限。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-soak`，在同一个 `waladaptive` 窗口中对十万条合成图书数据的新副本执行一万次事务。共十轮，每轮连续编辑 600 次，搜索并清除筛选，再分四组各编辑 100 次，组间至少暂停 150 毫秒。写入期间，另一个只读连接在同一份快照中核对数据行与 FTS5。第 3、8 轮各额外保留旧快照 1,000 次提交，释放后检查 WAL 是否复用，关闭后验证数据库完整性。

`spans.csv` 在 50 个区段结束时记录 RSS、私有内存、WAL 帧数、文件大小和主机负载。复用 WAL 时文件可能保持原大小。前 16 次编辑用于预热，后续全部保留在 `events.csv`。`summary.csv` 按操作节奏和旧快照状态汇总延迟。CPU 空闲低于 50%、CPU 压力超过 10%，或界面、写入和写回线程合计调度等待超过 5% 的区段会被排除，不会为此重跑。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-reclaim`，用全新的合成数据副本比较三种 WAL 策略。每种策略轮换顺序运行三次，每次编辑 1,000 次。第 201 到 600 次提交期间保留旧快照，并验证搜索、撤销与重做、FTS5、写入端的 `data_version` 和关闭流程。三组使用相同的自适应后台写回机制。

- `retain` 保留 WAL 供复用，关闭时再回收。
- `idle` 每编辑 100 次并空闲至少 150 毫秒后，通过测试专用按键，让窗口线程使用原写入连接尝试 TRUNCATE。如果读取端仍占用快照，就等下一个空闲区段再试。
- `limit` 将写入端的 `journal_size_limit` 设为 32 MiB。SQLite 复用 WAL 时可缩小文件，使用中的帧仍可能超过这个实验阈值。

`spans.csv` 记录空闲回收前后的文件长度 `wal_bytes`、`idle_bytes`，以及由文件系统块计算的 `allocated_bytes`。`ui_checkpoint_us` 单独记录窗口线程回收的耗时。`events.csv` 中的 `journal_truncate_us` 计入 COMMIT，摘要只统计实际截短文件的样本。延迟比较只采用三组都通过主机负载检查的对应区段。正式日志设置不变。

运行 `nice -n 15 ./tests/conformance/paged.sh --bench-limits`，在四份新副本上依次各编辑一万次。先测试无回收阈值的 `retain`，再将写入端的 `journal_size_limit` 分别设为 16、32、64 MiB。每次都在第 2,001 至 3,000 次和第 7,001 至 8,000 次编辑期间保留读取快照。阈值在复用 WAL 时生效，使用中的 WAL 仍可超过阈值。

各组的 `recovery.csv` 记录释放快照后首次观察到帧数下降的提交。`truncate_to` 是 SQLite VFS 成功截短文件时指定的字节数。`spans.csv` 分开记录文件长度与实际分配空间，`trials.csv` 统计所有截短操作。延迟摘要排除预热，只采用四组都通过负载检查的对应区段。各策略按固定顺序各运行一次，微小的时间差异仍需复验。

运行 `nice -n 15 ./tests/conformance/paged.sh --recover-limit`，在隔离的 Wayland 显示环境中测试 32 MiB 自适应策略。测试保留读取快照直到 WAL 超过阈值，再释放快照并等待后台线程写回所有帧。下一个操作是粘贴八行或撤销该次粘贴。每种操作各有一次正常关闭对照，以及五个进程中断点，分别在 COMMIT 前、写入首个新 WAL 帧时、截短文件前、截短文件后，以及 COMMIT 返回但界面尚未收到结果时。

测试保留中断时的数据库、WAL 和共享内存文件。Rust 和 Rattle 分别首次打开独立副本，核对搜索结果、十万条数据和全部 FTS5 索引项，并与独立重建的索引比对。`recovery.csv` 记录中断点、文件大小、界面收到的完成次数和两边的恢复结果。`old` 代表原始图书，`new` 代表粘贴后的内容。本次测试的 SQLite 版本在截短文件前就能恢复此次变更。仅凭界面未收到成功通知，无法判定重试是否安全。测试期间操作系统持续运行，未模拟断电，也未恢复内存中的撤销历史。

运行 `nice -n 15 ./tests/conformance/paged.sh --retry-check`，验证无窗口的图书编辑重试机制。只有新建的合成数据副本含测试表。Rattle 测试程序取得 SQLite 写入锁后，核对操作 ID、预期序号和完整请求。测试专用的 C 包装函数将编辑器内层的 BEGIN 转为保存点，原有的 COMMIT 一次提交操作记录、数据行和 FTS5 变更。重发相同请求会返回先前的结果，撤销游标保持不动。同一 ID 搭配不同内容，或新请求使用过期序号，都会被拒绝。

`recovery.csv` 涵盖粘贴、撤销、重做在提交遭否决及 COMMIT 前后进程中断的情形。历史丢失后，尚未提交的撤销或重做无法继续。实验会无限期保留完整请求文本，假设所有写入端使用相同协议，未启用自动重试。`trials.csv` 和 `summary.csv` 比较四组通过负载检查的配对测试，每种模式每次执行 416 个操作，延迟排除前 16 个。操作记录的空间包含唯一索引，测量需要 SQLite `dbstat`。测试使用 WAL、FULL 同步、32 MiB 复用阈值和 SQLite 自动写回，不含窗口绘制和自适应后台线程。

运行 `nice -n 15 ./tests/conformance/paged.sh --retention-check`，比较保留全部操作记录、保留最近 128 条，以及删除已满 60 个模拟秒的记录。每批 32 个操作后和最后的空闲期结束时各清理一次，到期在清理时生效。三组都以原始基准序号作为操作 ID 的前缀。独立数据行保存最后提交和最后清理的序号，即使记录全部清空仍保留。重发已清理的请求会返回 `expired request`，不执行编辑，也无法再获取原始结果。

`recovery.csv` 涵盖清理期间的写入竞争、提交否决和进程中断。`sizes.csv` 分别记录操作记录、索引和序号状态占用的页面、全库可复用页面以及数据库文件长度。删除记录无法保证缩小文件或安全擦除。`summary.csv` 分别统计写入与清理耗时，每种策略采用三组各 512 个操作。阈值和模拟时钟仅用于测试副本。

运行 `nice -n 15 ./tests/conformance/paged.sh --schedule-check`，比较单个无窗口 Rattle 写入进程的同步和延迟清理。每次清理仅保留最近 128 条中按模拟时钟计算未满 60 秒的记录。同步模式每 32 条先清理再回复。延迟模式先回复已提交的编辑，合并待清理工作，等到 5 毫秒没有输入，或自上次清理累计写入 128 条时执行。两种模式都会在关闭时完成剩余清理。限制在清理时生效，期间可能暂时超过 128 条。

两种模式交替先后顺序，统计四对有效结果，每种模式每轮写入 512 条。`events.csv` 记录从发出请求到收到回复的时间，包括等待上次清理的时间。`sweeps.csv` 记录触发原因和清理到的序号。`trials.csv` 记录条数峰值、主机负载和关闭耗时。`recovery.csv` 检查关闭时的清理失败。最后的计时事件和四次各 25 毫秒的实际输入间隔由测试程序提供，未包含图形窗口。

运行 `nice -n 15 ./tests/conformance/paged.sh --segment-check`，比较原有的延迟清理与每段最多清理 32、64 条的方式。每段在同一事务中删除记录并更新序号，段与段之间优先处理前台输入。两种分段模式的记录分别累计到 160、192 条时，必须先清完一段再处理下一次写入。关闭时清完所有已过期或超量的记录。中断后按最后提交的序号和模拟时间继续清理。每段提交前，仍可查询该段的重试结果。

三种策略按六种顺序运行，每轮各写入 512 条。`events.csv` 和 `summary.csv` 中的 `after_limit` 表示各策略强制清理后的下一个请求。`after_control_limit` 按对照组触发的位置比较三种策略，`after_any_limit` 取三组触发位置的并集，均排除刻意安排的输入停顿。`recovery.csv` 涵盖第二段提交被否决、提交前和提交后中断。阈值仅用于无窗口测试副本。

运行 `nice -n 15 ./tests/conformance/paged.sh --adaptive-retention-check`，在相同的 192 条上限下比较三种策略。`whole192` 一次清完符合条件的记录，`segment64` 每个事务最多清理 64 条，`adaptive192` 达到上限时先清理最多 64 条并检查输入，等到 5 毫秒没有输入或关闭时再一次清完剩余的过期或超量记录。完整清理后最多保留 128 条未满 60 个模拟秒的记录。这些设置只用于测试副本。

每种输入节奏都运行六种顺序，每轮写入 512 条，模拟时间相同。`continuous-*.csv` 没有安排停顿，`gapped-*.csv` 每批 32 条之间暂停 8 毫秒。用 `after_any_limit` 比较任一策略强制清理后的相同请求位置，用 `after_pause` 比较每次暂停后的第一条响应。最后的计时事件与关闭合并计时。将 `run` 设为 `Retry evidence` 输出的本地目录，运行 `python3 -I tests/conformance/verify_adaptive.py "$run"`，即可核对清理顺序、逐条比较十万条数据，并用本地构建的两个运行时验证索引查询。

## 重放

运行 `nice -n 15 ./tests/conformance/run.sh --regression` 可执行无窗口回归测试。流程先检查包重放与虚拟列表，再运行 `./tests/conformance/paged.sh --regression-check`，用合成数据副本检查分页、编辑、WAL 恢复、重试和操作记录清理。第二条命令也可以单独运行。两者遇到失败就停止，均不打开窗口，不等待主机负载降低，也不执行延迟测量。

离屏绘制前先运行 `cargo build --locked --no-default-features --features software-drawing --example rattle-frame` 以准备 Cargo 缓存。执行 `./tests/conformance/run.sh --software` 可验证包重放和绘制，跳过分页测试。完整回归也包含这项检查。Rattle 处理点击并计算重绘区域，独立的 Rust 进程执行绘图命令，逐帧比较局部与完整重绘的像素。结果目录中保留 `.draw` 命令和 `.ppm` 图像。详见[支持范围与示例](../README.md#offscreen-drawing-driven-by-rattle)。

按照 [SDL3 交互窗口说明](../README.md#interactive-software-window) 构建 `rattle-window`。运行 `./tests/conformance/run.sh --software-window`，在隔离的 Wayland 桌面上对比鼠标操作后的窗口截图与离线回放结果，并确认关闭窗口后 Rattle 进程正常退出。

请安装 `wtype` 模拟键盘输入。测试覆盖 Tab 和 Shift+Tab 切换焦点、Enter 和空格键激活按钮、按 Escape 或窗口失焦时清除焦点，以及调整窗口大小后的布局和点击区域。

[虚拟列表示例](../README.md#virtual-list-demo) 使用 `--demo-rows=10000` 在内存中创建一万条测试任务。可用滚轮、Page Up、Page Down、Home 或 End 滚动。仅对可见单元格进行布局，焦点按任务 ID 跟踪，滚出屏幕后仍会保留。关闭窗口后不保存更改。

将软件绘制窗口缩小到 320 × 420，查看[响应式列表和控件状态](../README.md#responsive-rows-and-control-states)。列表宽度不足 480 个逻辑像素时，操作按钮会移到任务下方。鼠标悬停或按下时，按钮和复选框会变色。筛选后的第一项不能上移，最后一项不能下移。禁用的按钮颜色变浅，仍可用 Tab 聚焦。输入有误的字段会显示红框。

启动软件绘制窗口时加上 `--theme=dark` 即可使用深色，也可以在编辑时按 F6 切换[浅色和深色主题](../README.md#light-and-dark-themes)。切换时会保留选区、输入法组字、撤销记录和滚动位置。应用包中明确指定的颜色优先。每个新窗口默认使用浅色。

在 Mirror 和 TSX 任务列表中试用[文本输入和实时搜索](../README.md#text-input-and-live-search)。单行输入框最多接受 512 个 UTF-8 字节。拖动鼠标或按住 Shift 配合左右方向键选择文本，Ctrl+A/C/X/V 分别用于全选、复制、剪切和粘贴。确认输入后才会同步其他字段或筛选任务。独立的 Wayland 测试使用测试输入法和 `wl-clipboard`。

只有一个 `push` 按钮使用草稿时，在 **New task** 中按 Enter 即可提交。输入法正在组词时，Enter 由输入法处理。草稿为空或仅含空白字符、列表已满时，窗口会显示提示并保留草稿。Ctrl+Z 可撤销文本编辑，Ctrl+Y 或 Ctrl+Shift+Z 可重做。每个绑定值保留最近 100 次编辑，成功提交或点击清除按钮后重置。撤销文本编辑不会删除已添加的任务。

每次推送和提交拉取请求时，[GitHub Actions](../.github/workflows/headless.yml) 会分开执行源码检查和完整的无窗口回归测试。回归任务先校验[预览版工具链](https://github.com/RattleNative/rattle-native/releases/tag/ci-rattle-3237c1496bb7-1)的 SHA-256，再解压并运行上述测试、依赖编译器的 Rust 测试和 TSX 集成测试。性能测试仍需手动运行。Bazel 可以复用推送到 `main` 并通过测试的构建产物。拉取请求只能读取缓存。命中缓存后仍会运行全部测试。

完整流程输出的第一个目录中有 `results.txt`，记录各阶段的输出路径。`Retry evidence` 指向的目录中有五份独立的 `recovery.csv`，成功后会生成 `regression.json`，涵盖 30 个恢复用例和三种对照。若需测量性能，请在主机空闲时另行执行上面的各项命令，例如 `./tests/conformance/paged.sh --adaptive-retention-check`。

按[构建说明](../README.md#quick-start)与 [POC 说明](../poc/pure-rattle/docs/zh-cn.md)准备 x86-64 Linux、Node.js 依赖、Python 3 和离线 Cargo 缓存。在根目录执行 `./tests/conformance/run.sh --window`，省略 `--window` 可只运行无窗口测试。将第一个输出目录设为 `run`，可用 `./tests/conformance/window.sh "$run"` 重放，或自行打开窗口。

```sh
./runtime/rattle/build.sh
./out/rattle-window/desktop < "$run/counter.rshb"
./out/rattle-window/desktop < "$run/board.rshb"
./out/rattle-window/desktop < "$run/styled.rshb"
./out/rattle-window/desktop < "$run/mirror.rshb"
./out/rattle-window/desktop < "$run/form.rshb"
./out/rattle-window/desktop < "$run/tasks.rshb"
./out/rattle-window/desktop < "$run/queue.rshb"
```

每份源文件只编译一次。两端用相同字节核对 Studio tally、变体和 Board 的键、父节点、文本、按钮与状态。各端分别比较局部更新与完整重绘，字号和间距可以不同。窗口初始为 600 × 420、缩放 1，布局溢出、缺字或包含 NUL 时停止。输出保留版本、摘要、JSON、截图和链接记录。

SDL 借用 Cairo 像素，使用其行跨度与当前像素高度，先释放借用表面再释放图像。文本传入 UTF-8 字节长度，字体、布局和绘图上下文在绘制后释放。编译器内含用 Rust 构建的 AnTT。Bazel 检查无窗口程序契约，窗口独立链接使用 `--unproved`，有限测试无法证明完全等价。

窗口测试还需安装 `wtype` 和 `wl-clipboard`。Tab 和 Shift+Tab 按节点顺序循环移动焦点，Enter 或空格键激活按钮，Escape 清除焦点。按钮换列后焦点仍跟随键移动。窗口要求至少 380 × 420，在缩放 1 下测试了 400 × 420、600 × 420 和 800 × 520。调整大小会重建像素缓冲区和点击区域。

## 编辑与滚动

Mirror 的两个输入框共享同一个值。输入法预编辑文本仅在当前输入框中带下划线显示，确认后才同步更新。Escape 可取消预编辑。左右键、Home、End、Backspace 和 Delete 按 Pango 确定的光标边界操作。单行限 512 个 UTF-8 字节，输入控制字符或超限时保留原值。

阅读记录表单可用滚轮和 Page Up/Down 滚动。Tab 会将焦点移入可见区域。窗口默认不记录字段内容，仅对测试数据使用 `--trace-fields`。隔离的 Wayland 测试通过 SDL 验证预编辑、取消和提交，未测试特定输入法的候选词库。暂不支持多行编辑和持久化。

单击定位光标，拖动选择文本。按住 Shift 单击或使用方向键左右、Home、End 可扩展选择范围。Ctrl+A 全选，Ctrl+C 复制，Ctrl+X 剪切，Ctrl+V 粘贴。剪切前先确认复制成功。剪贴板为空、含换行或粘贴后超限时保留原文和选区。预编辑期间暂停剪贴板快捷键，取消预编辑后恢复选区。测试仅使用隔离的 Wayland 剪贴板。

| 选择器 | 支持的属性 |
| --- | --- |
| canvas, marker | bg |
| title | color, weight, size |
| text, value, button | bg, color, weight, size, radius |
| row | gap |
| column | padding, gap, bg, radius |
