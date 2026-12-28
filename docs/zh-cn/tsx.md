# Rattle Native · TSX、组件与数据

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[快速入门](README.md)

## 在输入框之间共享状态

[Mirror](../../examples/mirror.tsx) 中的两个输入框绑定同一个字符串信号。编辑其中一个，另一个和下方文字也会同步更新。命令行可以通过固定的 `key` 指定控件。

```tsx
import { App, Button, Input, Text, signal } from "@rattlenative/core";

const word = signal("");

export default (
  <App title="Mirror">
    <Input key="first" bind={word} placeholder="First" />
    <Input key="second" bind={word} placeholder="Second" />
    <Text>Result • {word.value}</Text>
    <Button key="clear" onClick={() => word.clear()}>Clear</Button>
  </App>
);
```

```sh
./rattle-native inspect examples/mirror.tsx "@first=Hello" @clear
```

输出会先显示 `Result • Hello`，然后清空内容。在模块顶层声明信号。需要两队总分等派生值时，可以使用 `computed`。

## 编译 TSX 和 Tailwind

默认类型检查器是 `tsgo`。设置 `RTN_TS_ENGINE=tsrs` 即可试用 Rust 移植版。两者都会在构建时使用 Node.js。以下命令依次查看生成的 DSL、编译并打开编译产物。

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

使用静态字符串设置 `className`，在 [theme.css](../../tsx/theme.css) 中定义颜色。编译器会将支持的 Tailwind 类转换为原生样式，遇到不支持的类就会报错。运行时无需浏览器、JavaScript 或 GPUI。

在软件绘制窗口试用 [Tailwind 语义颜色](../../README.md#semantic-tailwind-colors)。两条命令都加上 `--theme-pair`，按 F6 即可切换背景、文字、按钮和输入框边框的配色。`bg-[#0f766e]` 等直接指定的颜色保持不变。

打开 [Studio notes](../../README.md#styled-controls-in-the-software-window)，试用 `@rattlenative/ui` 的 Button、Input、Card 和 Badge。加上 `--disabled=clear` 可预览禁用按钮。在标题输入框中粘贴多行文字即可看到输入错误提示和红色边框。

调整[布局示例](../../README.md#responsive-rows-and-measured-labels)的窗口大小，输入框会占用固定宽度按钮旁的剩余空间。用 `items-center` 让行内控件垂直居中，用 `justify-end` 靠右排列。加上 `--measure` 后，`w-fit` 会在构建时测量静态标签。动态文字请使用弹性宽度。

[田野笔记](../../examples/wrap.tsx)用 `flex-wrap` 在宽度不足时将按钮移到下一行。缩放前按 Shift+Tab，可以看到焦点跟随按钮移动。Text 可用 `truncate` 显示单行，或用 `line-clamp-1` 到 `line-clamp-6` 限制行数。软件渲染窗口会预留指定行数，超出部分以省略号显示，原文完整保留。

[旅行日志](../../examples/flex.tsx)演示如何让 Row 的子组件分配空间。`flex-1` 从零内容宽度开始，`grow` 从指定宽度开始，`shrink-0` 可保持徽章宽度。交互窗口会根据可用宽度测量设有 `h-auto` 的 Text。搭配 `line-clamp-4`，摘要会根据内容显示一到四行。

[迭代概览](../../examples/grid.tsx)使用 `grid-cols-1 sm:grid-cols-2 md:grid-cols-3`，窗口宽度达到 640 和 768 逻辑像素时，依次切换为两列和三列。达到 640 时，`sm:col-span-full` 让最后一张卡片独占一行。达到 768 时，`md:col-span-1` 让它与前两张并排。试着输入笔记再调整窗口大小，确认草稿和焦点都会保留。

在[团队工作区](../../examples/shell.tsx)输入近况，将窗口加宽到 768 逻辑像素。工具栏（`md:hidden`）会收起，侧边栏（`hidden md:flex`）会出现。点击 **Preview**，缩窄窗口后再点击 **Draft**，即可继续编辑。徽章使用 `hidden sm:block`，宽度达到 640 时才会显示。隐藏的控件不占空间，Tab 也会跳过它们。

运行[项目收件箱](../../examples/inbox.tsx)示例时，在[软件渲染窗口](../../README.md#styled-task-inbox)的启动命令中加上 `--demo-rows=10000`。搜索 `10000`，移除匹配的任务，然后在 **New task** 中输入 `Review 10000` 并按 Enter。按 F6 切换主题。列表用 `gap-3` 设置行间距，用 `item` 设置内边距和圆角。关闭窗口后不会保留更改。

在 `rattle-window` 命令中加上 `--scroll-area=queue`，即可让表单保持可见。先按 End，再点击搜索框。列表会显示第 10,000 条任务，无需滚回顶部就能搜索。

[任务浏览器](../../examples/streams.tsx)使用 `@rattlenative/core` 的 [ScrollArea](../../README.md#independent-lists-with-scrollarea) 分别包裹每个任务列表。用 `flex-1` 填满列内剩余空间，或用 `h-32` 设置固定高度。分别滚动两个面板，打开 **Summary** 再选择 **Back to lists**，各面板会根据稳定的 key 恢复位置。搜索只影响右侧，勾选结果则会同步到两边。

[图书浏览器](../../examples/book-grid.tsx)用 `ScrollArea` 包裹一个设置了 `paging="sqlite"` 的 `DataTable`。示例通过 `visibleRows` 在固定表头下显示八行。[软件渲染窗口](../../README.md#paged-books-with-scrollarea)每次都会复制十万条测试书目。点击书名或页数后，按 Enter 保存或 Esc 取消。用 **Undo** 和 **Redo** 撤销或重做已保存的更改。

在[学习记录](../../examples/session-grid.tsx)中，用[方向键](../../README.md#keyboard-navigation-in-a-paged-table)移动单元格焦点。按 Enter 编辑 **Minutes**，再按 Enter 保存。**Session ID** 为只读列。按 Tab 切换到搜索框，输入 `Day 07` 即可按隐藏的日期字段搜索。

点击表头可排序，拖动分隔线可调整相邻列宽。要[粘贴多格数据](../../README.md#sorting-and-pasting-a-range)，可用鼠标拖选或按 Shift 加方向键选择范围，再按 Ctrl+V。每行用制表符分隔各个值，依次对应选区内可编辑的列。按 Ctrl+Z 可整批撤销。

将焦点移到单元格后，按住 Shift 并按 Page Up、Page Down、Home 或 End 即可跨页选择。Ctrl+A 选中所有符合筛选条件的行。Ctrl+C 以 TSV 格式复制显示的列，包括只读列。超过 1,024 行或 1 MiB 时，剪贴板内容保持不变。一次最多可粘贴 32 行选中数据。

点击表头的 **−** 或按 Ctrl+H 可隐藏列。点击 **Show all** 或按 Ctrl+Shift+H 可恢复所有列。复制和粘贴都会跳过隐藏列。隐藏列也会移除该列的排序和筛选条件。

用九列的 [Project tracker](../../README.md#reordering-and-pinning-columns) 试试看。拖动表头或按 Ctrl+左／右方向键，可在同一区域内移动列。按 Ctrl+P 可以固定或取消固定当前列，左侧最多固定三列。按住 Shift 滚动鼠标滚轮，或拖动底部滚动条，即可按整列滚动。已选中的列即使滚出视图，复制时仍会包含在内。

演示窗口支持[保存布局与组合筛选](../../README.md#saving-a-layout-and-combining-filters)。重新打开同一示例时，会恢复列顺序、隐藏状态、固定列和列宽。按 Ctrl+Shift+R 可重置布局。搜索词、排序和筛选条件仅在当前会话中有效。

演示窗口会在后台执行搜索、排序和筛选。显示 **Loading…** 时，表格和记录数仍是上一次查询的结果。继续输入可替换正在执行的搜索，按 Esc 可取消。请等结果更新后再编辑行。

全局搜索会在停止输入 120 毫秒后开始。按 Enter 可跳过剩余等待时间。使用输入法时，请先确认候选文字。

连续按几次 Page Down，表格会沿着滚动方向预读数据。加载新页时，仍可用滚轮或导航键改变目标位置。按 Esc 可取消跳转。

按 End 再按 Page Up，可从筛选结果的末尾向前翻页。[分页性能测试](../../format/README.md#measuring-table-paging)会测量预取完成率和翻页等待时间。

[SQLite 分页分析工具](../../format/README.md#profiling-sorted-sqlite-pages)会测量排序查询返回第一行所需的时间，并记录表格为填满一页读取了多少条候选数据。

[数值筛选测试](../../format/README.md#measuring-numeric-filters)分别测量新连接首次应用数值条件和后续调整阈值的耗时，并用独立的 SQL 查询核对结果。

[首屏搜索测试](../../format/README.md#measuring-the-first-search-page)会检查全局搜索在什么情况下能复用计数时找到的记录来填充第一页。

按原始顺序搜索一到两个字符时，后台线程会检查每一行，只为首批匹配的数据构建完整的显示行。[短字符串搜索测试](../../format/README.md#measuring-short-searches)会比较启用和停用文本缓存时的搜索延迟与进程私有内存用量。缓存默认关闭。

[缓存策略对比](../../format/README.md#comparing-cache-policies)会测试首次搜索时建立、第二次搜索时建立，以及由 `auto` 根据数据行数、转为小写后的文本大小和缓存容量上限决定何时建立缓存。

[短字符串搜索压力测试](../../format/README.md#stress-testing-short-searches)涵盖长文本、隐藏列、连续编辑，以及缓存超出上限后的逐行扫描。

设置 `RTN_TABLE_TEXT_CACHE=incremental` 后，[实验性缓存](../../format/README.md#incremental-updates-after-a-save)可在保存、撤销或重做单个单元格的更改后，只更新受影响的数据行。

[批量测试](../../format/README.md#chunked-updates-after-a-paste)使用十万条数据对比 `RTN_TABLE_TEXT_CACHE=chunked` 与其他缓存更新策略，涵盖粘贴 32 行、撤销和重做。 `chunked` 模式将行 ID 和偏移量存入同一个数组。每个块最多包含 256 行，并使用独立的文本缓冲区。

[缓存对比测试](../../format/README.md#comparing-batch-cache-policies)涵盖长文本、混合字段和 8 MiB 预算边界。部分数据表只能采用其中一种缓存布局。

设置 `RTN_TABLE_TEXT_CACHE=adaptive` 可试用自适应缓存。系统优先使用分块布局，只有平坦布局符合预算时才改用平坦布局，两者都超出预算时直接扫描。默认行为保持不变。构建分块缓存时，后台线程会重复使用一个上限为 128 KiB 的临时缓冲区，扫描结束后即释放。

[数据行长度实验](../../format/README.md#row-length-distributions)比较平均长度相同、分布不同时，平坦和分块布局的内存用量与搜索时间。

[搜索与编辑实验](../../format/README.md#search-and-edit-histories)测量首次批量编辑时从平坦缓存切换到分块缓存的开销。只有测试版本会这样切换。

使用 `adaptive` 时，后台线程会[合并多次提交的更改](../../format/README.md#combining-committed-row-ids)，包括撤销和重做，最多更新 32 个不同的数据行。事务回滚会保留此前待更新的更改。累计到第 33 个不同的数据行时，系统会重新加载。

[缓存长时间测试](../../format/README.md#long-running-cache-sessions)在同一个表格会话中反复编辑、撤销、重做和更换读取连接，跟踪内存使用情况。添加 `--baseline` 可交换两个 `adaptive` 版本的运行顺序，逐次核对搜索时的缓存决策和预留字节数。

[读取连接内存测试](../../format/README.md#measuring-sqlite-reader-memory)会检查 SQLite 是否先关闭旧的读取连接，再打开新连接。

在 Linux 上，分页就绪时会立即通知窗口。[输入延迟测试](../../format/README.md#measuring-input-to-presentation)会与每 16 毫秒轮询一次的方式进行对比，测量从收到按键或鼠标滚轮事件到合成器呈现该页的时间。

[窗口缓存对比测试](../../format/README.md#comparing-cache-policies-in-a-window)会测量默认设置和 `adaptive` 的画面呈现延迟与私有内存用量，涵盖首次搜索、再次搜索、连续输入，以及粘贴 32 条记录、撤销并重做后的搜索。

[搜索次数测试](../../format/README.md#comparing-search-frequency)在独立窗口中分别执行一、二或三次短字符串搜索，对比默认设置、`second` 和 `adaptive`，并单独测试仅使用 FTS5 的场景。

[多窗口测试](../../format/README.md#measuring-memory-across-open-windows)比较打开 1、4、8、16 个窗口时的内存用量和搜索延迟。多窗口组会先关闭一半，再在其余窗口中搜索，最后确认所有测试进程均已退出。

[8 MiB 缓存上限测试](../../format/README.md#testing-the-8-mib-cache-limit)使用多语言文本，验证分块存储、平坦存储、超限后回退到扫描以及关闭窗口后的内存用量。其中一组数据转换为小写后多出 1 个字节，刚好让分块分配超出上限。

[分配器测试](../../format/README.md#measuring-retained-allocator-pages)会检查缓存构建失败后是否已释放所有块，并分别测量 Rattle 仍在使用的分配量、SQLite 内存用量以及各分配器可释放的私有内存页。

[内存释放实验](../../format/README.md#timing-a-single-release-on-cache-overflow)会在缓存超限后归还一次闲置内存，测量首次和后续搜索的延迟与内存用量。

[编译版本对比](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery)分别测量释放内存与编译差异的影响，并验证分块构建失败后，下次搜索能改用平坦缓存。

[搜索工作线程实验](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build)验证缓存构建失败后，只有在当前快照的后续搜索都需要扫描时，才释放一次闲置内存。如果还能改用平坦缓存，就保留内存以供重建。

[多窗口并发测试](../../format/README.md#concurrent-window-searches-under-memory-pressure)让四个或八个窗口同时搜索，分别测量正常状态和内存压力下的内存用量及画面呈现延迟。

[不同内存上限下的重复搜索测试](../../format/README.md#repeated-searches-at-different-memory-limits)沿用相同的八窗口环境，每个窗口连续搜索九次，比较三种内存额度与未设软上限时的表现。

[固定内存额度测试](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance)比较两种数据量在 2、4、8 个窗口下的搜索表现，并核对读取器是预估超限而跳过缓存，还是在构建缓存时才达到上限。

[首次搜索诊断](../../format/README.md#diagnosing-the-first-search)先重复运行相同的二进制文件来测量耗时波动，再用单独的计时版本分析 SQLite 读取、缓存构建和内存释放各阶段。

[SQLite 扫描方式对比](../../format/README.md#comparing-sqlite-scan-plans)先核对结果顺序、字段验证和取消行为，再测量全表扫描后排序的开销。

[仅排序命中数据的实验](../../format/README.md#sorting-only-matching-rows)比较三种读取方式，并检查大量命中和缓存复用对扫描的影响。

[位置位图实验](../../format/README.md#dense-searches-with-a-position-bitmap)测试大量命中时的搜索和首页顺序，并核对十万条数据的内存用量。

[三段采样实验](../../format/README.md#selecting-a-scan-with-three-samples)检查首次搜索何时能一次扫描就建好缓存，以及估算错误时读取器如何处理。

按住 Shift 点击列标题或按 Ctrl+Shift+S，依次添加排序列、反转方向或移除排序。数字表示优先级。按住 Ctrl 点击列标题，或在单元格按 Ctrl+F，即可筛选该列。输入部分文本或整数比较式（如 `>=14`），按 Enter 应用。每行须满足全部条件。提交空值可移除单个条件，退出编辑器后按 Ctrl+Shift+F 可清除所有列筛选。

## 用键盘操作组件

在[多层菜单示例](../../examples/layers.tsx)中体验对话框内的菜单，或在[搜索示例](../../examples/search.tsx)中按 Ctrl+K 打开命令面板。这些带有预设样式的组件来自 `@rattlenative/ui`。

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab 和 Shift+Tab 可以切换焦点。使用方向键高亮选项，按 Enter 确认。Escape 会关闭最上层，并保留对绑定字段的修改。如果希望点取消时放弃更改，请用单独的信号保存草稿。

## 连接 Rust 和 SQLite

[项目规划示例](../../examples/planner.tsx)通过 `model` 和 `relation` 将任务关联到项目和标签。用 `query` 配合 `lookup` 显示项目名称，同时保留每个任务的 ID。

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

使用 `request` 调用带类型的 Rust 命令，用 `requestRow` 操作指定记录。修改 Rust 数据结构后，运行 `./rattle-native bindings` 重新生成 TSX 类型。重新打开同一个数据目录即可查看已保存的记录。

## 用 DataTable 分页

请使用新的示例目录。[可写入的示例](../../examples/table.tsx)会加载八本书，[分页浏览器](../../examples/paged.tsx)会读取同一数据库。要尝试下面的两列布局，只需替换浏览器中的表格。

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

点击列标题可依次切换升序、降序和原始顺序，值相同的记录保持原始顺序。Page Up 和 Page Down 可以跨页选择。滚轮只会滚动内容，`bind` 中的 ID 不会改变。

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

设置 `paging="sqlite"` 后，由 SQLite 对所有数据进行筛选和排序。`count` 返回匹配的总记录数。运行时为每张表格保留 `visibleRows` 条记录（1 到 32，默认 8）。子串搜索和较大的偏移量仍可能导致大量扫描。

使用 `persist` 或 `model` 存储数据。分页集合支持分页表格和 `count`。列表、图表及其他聚合运算请使用默认的内存模式。外部程序写入后，请重新打开查看器。

### 编辑单元格

各列默认为只读。可为单个源字段添加 `editable: true`。ID 和关联查询引入的字段保持只读。文本限单行，UTF-8 编码后最多 512 字节。数字必须为 64 位有符号整数。

运行 `./rattle-native demo-paging`，双击书名或页数，也可以将焦点移到某一行后按 F2。按 Enter 或点击单元格外部即可保存。按 Tab 会先保存，再移到同一行的下一个可编辑字段。按 Esc 放弃当前草稿。验证失败时，可以直接更正标红的值，或按 Esc 取消。

以下命令会在临时数据库中修改编号为 1 的书，再搜索新书名。应该只会找到一本书，页数为 543。

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![编辑器保留输入错误的页数，方便更正](../paged-edit.png)

### 批量粘贴、撤销和重做

图书示例用 `required: true` 拒绝空白书名，并通过 `maxLength: 120` 将书名限制在 120 个 Unicode 码点以内。文本仍受 512 字节限制。页数设置为 `min: 1` 和 `max: 5000`，包含上下限。

将焦点移到某一行，按 Ctrl+V 粘贴以制表符分隔的数据。每行从左到右依次填入可编辑列，跳过 ID 和作者。每行的列数必须相同，且整批数据都要位于已加载的范围内。验证失败或数据库写入出错时，整批数据都不会保存。

退出文本编辑后，按 Ctrl+Z 撤销整批保存，按 Ctrl+Y 或 Ctrl+Shift+Z 重做。运行时保留最近 32 次保存记录，重新加载或退出后清空。保存新更改会清除重做记录。以下 Bash 示例会粘贴三行数据，然后撤销并重做。

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![第 2 行的页数无效，之前保存的数据均保持不变](../paged-batch.png)

运行 `./rattle-native bench-paging --edits`，比较十万条图书记录在启用和停用 FTS5 时粘贴、撤销及重做的延迟。每种场景都使用 `out/` 下的独立临时数据库。预热 4 次后采样 40 次，CSV 以毫秒列出中位数和第 95 百分位数，不含初始化和绘制。在 Linux 上，RSS 是各批次之间采样的整个进程的常驻内存量，单位为 KiB。运行队列百分比估算等待 CPU 调度的时间占比。

**桌面写入队列（实验功能）**。运行 `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` 即可使用临时数据试用。默认仍为同步保存。使用 `run` 打开 SQLite 分页表格时，队列最多容纳 8 个操作，包含正在处理的操作，队列已满时会提示。编辑、粘贴、撤销和重做按顺序执行，每次提交成功后才更新表格。其他输入可能需要等到队列清空。

关闭窗口时会等待已接受的写入完成。写入失败时，窗口会保持打开并取消后续排队的操作。按 Ctrl+S 仅重试失败的操作，或按 Esc 确认错误并返回草稿。处理完毕后可再次关闭窗口。

### 边输入边搜索

运行 `./rattle-native demo-paging` 并输入 `Rust`。琥珀色下划线表示文本尚未应用。停止输入 120 毫秒后，后台线程会以只读方式查询 SQLite。按 Enter 可跳过剩余等待时间。继续输入会取消上一次搜索。表格和记录数会一起更新，查询失败时保留原来的筛选条件和结果。

| 等待查询 · 十万本书 | 已应用 · 两万条结果 |
| --- | --- |
| ![等待查询 · 十万本书](../filter-pending.png) | ![已应用 · 两万条结果](../filter-applied.png) |

供宿主命令或列表新增操作读取的输入框仍同步更新，`inspect`、排序和滚动也同步执行。基准测试中的 `deferred_edit` 测量提交输入所需的时间，`longest_poll_per_search` 记录每次搜索中耗时最长的一次 `poll_filters` 调用。两者都不代表等待结果的总时间。

### 按查询结果的位置选择

第一条命令从示例书目中筛选出两万本书，按页数排序，再依次选中最后一条和第一条记录。`@catalog:index:0` 会选中当前排序下的第一条结果。要按 ID 选择某本书，可以在它符合筛选条件时使用 `@catalog:select:104`。

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

第二条命令测量搜索、相邻翻页和交替按 Home、End 的运行时间。结果以微秒显示中位数和第 95 百分位数，不含初始化和绘制。相邻翻页会从当前加载的记录继续查询。跨越多页时仍可能扫描大量数据。

### 使用 FTS5 创建书目索引

请使用支持 FTS5 trigram 的 SQLite。先关闭浏览器，再为上面的八本书创建索引。最后两条命令可以单独运行，分别用于搜索多语言书名和比较同一批十万条记录在创建索引前后的性能。

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

输出中的 `search FTS5 trigram` 表示本次搜索使用了索引。搜索文本转为小写后，至少需要三个 Unicode 字符才能使用索引匹配连续子串。引号、`*` 和 `OR` 均按原文搜索。较短的词和包含关联字段的查询会逐条匹配。

首次运行 `index` 即可启用索引。之后通过 Rattle Native 插入、修改或删除单条记录时，索引会在同一事务中同步更新。替换整个集合仍会处理所有行。

外部程序写入后，受影响集合的索引会失效。重新打开分页查看器后，桌面程序只会在后台重建失效的索引。重建期间或失败后仍可逐行搜索。`inspect` 会跳过修复，也可以手动运行 `index` 重建全部索引。

以下示例会在包含十万本书的临时目录中模拟外部修改。在窗口中输入 `Repaired`，应该只看到编号为 502 的书。

```sh
./rattle-native demo-paging --repair
```

## 打包界面

运行 `cargo build --locked`，将 `target/debug/rattle-native` 和编译产物复制到已安装原生库的兼容桌面环境。在两个文件所在的目录运行 `./rattle-native run tailwind.tsx.rshb`。

[快速入门](README.md)
