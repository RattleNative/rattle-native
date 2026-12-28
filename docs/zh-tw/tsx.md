# Rattle Native · TSX、元件與資料

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[快速入門](README.md)

## 讓輸入框共用狀態

[Mirror](../../examples/mirror.tsx) 的兩個輸入框綁定同一個字串訊號。編輯其中一個，另一個和下方文字就會同步更新。命令列可透過固定的 `key` 指定元件。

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

輸出會先顯示 `Result • Hello`，再清空內容。訊號宣告放在模組最外層。需要兩隊總分等衍生值時，可使用 `computed`。

## 編譯 TSX 與 Tailwind

預設型別檢查器為 `tsgo`。設定 `RTN_TS_ENGINE=tsrs` 即可試用 Rust 移植版。兩者都會在建置時使用 Node.js。以下依序檢視產生的 DSL、編譯並開啟編譯檔。

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

用靜態字串設定 `className`，並在 [theme.css](../../tsx/theme.css) 定義顏色。編譯時會將支援的 Tailwind 類別轉成原生樣式，遇到不支援的類別就會報錯。執行時不需瀏覽器、JavaScript 或 GPUI。

在軟體繪圖視窗試用 [Tailwind 語意色彩](../../README.md#semantic-tailwind-colors)。兩個指令都加上 `--theme-pair`，按 F6 即可切換背景、文字、按鈕和輸入框邊線的配色。`bg-[#0f766e]` 等直接指定的色彩會維持原樣。

開啟 [Studio notes](../../README.md#styled-controls-in-the-software-window)，試用 `@rattlenative/ui` 的 Button、Input、Card 和 Badge。加上 `--disabled=clear` 可預覽停用按鈕。在標題欄位貼上多行文字，即可看到輸入錯誤提示和紅色邊框。

調整[排版範例](../../README.md#responsive-rows-and-measured-labels)的視窗大小，輸入框會填滿固定寬度按鈕旁的剩餘空間。用 `items-center` 讓列內元件垂直置中，用 `justify-end` 靠右排列。加上 `--measure` 後，`w-fit` 會在建置時量測靜態標籤。動態文字請保留彈性寬度。

[田野筆記](../../examples/wrap.tsx)用 `flex-wrap` 在寬度不足時把按鈕移到下一行。縮放前按 Shift+Tab，可以看到焦點跟著按鈕移動。Text 可用 `truncate` 顯示單行，或用 `line-clamp-1` 到 `line-clamp-6` 限制行數。軟體繪圖視窗會預留指定行數，超出部分以省略號顯示，原文完整保留。

[旅行日誌](../../examples/flex.tsx)示範如何讓 Row 的子元件分配空間。`flex-1` 從零內容寬度開始，`grow` 從指定寬度開始，`shrink-0` 可維持徽章寬度。互動視窗會依可用寬度量測設有 `h-auto` 的 Text。搭配 `line-clamp-4`，摘要會依內容顯示一至四行。

[衝刺概覽](../../examples/grid.tsx)使用 `grid-cols-1 sm:grid-cols-2 md:grid-cols-3`，視窗寬度達到 640 和 768 邏輯像素時，依序切換為雙欄和三欄。達到 640 時，`sm:col-span-full` 讓最後一張卡片獨占一列。達到 768 時，`md:col-span-1` 讓它與前兩張並排。試著輸入筆記再縮放視窗，確認草稿和焦點都會保留。

在[團隊工作區](../../examples/shell.tsx)輸入近況，將視窗加寬到 768 邏輯像素。工具列（`md:hidden`）會收起，側欄（`hidden md:flex`）會出現。點選 **Preview**，縮窄視窗後再點選 **Draft**，即可接續編輯。徽章使用 `hidden sm:block`，寬度達到 640 時才會顯示。隱藏的控制項不占空間，Tab 也會略過。

執行[專案收件匣](../../examples/inbox.tsx)範例時，在[軟體繪製視窗](../../README.md#styled-task-inbox)的啟動指令加上 `--demo-rows=10000`。搜尋 `10000`，移除符合的任務，接著在 **New task** 輸入 `Review 10000` 並按 Enter。按 F6 切換主題。清單用 `gap-3` 設定列距，用 `item` 設定內距和圓角。關閉視窗後不會保留變更。

在 `rattle-window` 指令加上 `--scroll-area=queue`，即可讓表單保持可見。先按 End，再點選搜尋欄。清單會顯示第 10,000 筆任務，無須捲回頂端就能搜尋。

[任務瀏覽器](../../examples/streams.tsx)用 `@rattlenative/core` 的 [ScrollArea](../../README.md#independent-lists-with-scrollarea) 包住各自的任務清單。用 `flex-1` 填滿欄內剩餘空間，或用 `h-32` 設定固定高度。分別捲動兩個面板，開啟 **Summary** 再選 **Back to lists**，各面板會依照固定的 key 恢復位置。搜尋只影響右側，勾選結果則會同步到兩邊。

[圖書瀏覽器](../../examples/book-grid.tsx)用 `ScrollArea` 包住一個設定了 `paging="sqlite"` 的 `DataTable`。範例用 `visibleRows` 在固定表頭下顯示八列。[軟體繪製視窗](../../README.md#paged-books-with-scrollarea)每次都會複製十萬筆測試書目。點選書名或頁數後，按 Enter 儲存或 Esc 取消。用 **Undo** 和 **Redo** 復原或重做已儲存的變更。

在[學習紀錄](../../examples/session-grid.tsx)中，用[方向鍵](../../README.md#keyboard-navigation-in-a-paged-table)移動儲存格焦點。按 Enter 編輯 **Minutes**，再按 Enter 儲存。**Session ID** 為唯讀欄位。按 Tab 切換到搜尋框，輸入 `Day 07` 即可依隱藏的日期欄位搜尋。

點選表頭可排序，拖曳分隔線可調整相鄰欄寬。要[貼上多格資料](../../README.md#sorting-and-pasting-a-range)，可用滑鼠拖選或按 Shift 加方向鍵選取範圍，再按 Ctrl+V。每列以定位字元分隔各個值，依序對應選區內可編輯的欄位。按 Ctrl+Z 可整批復原。

將焦點移到儲存格後，按住 Shift 搭配 Page Up、Page Down、Home 或 End 即可跨頁選取。Ctrl+A 選取所有符合篩選條件的列。Ctrl+C 會以 TSV 格式複製顯示中的欄位，包含唯讀欄位。超過 1,024 列或 1 MiB 時，剪貼簿內容會維持原樣。一次最多可貼上 32 列選取資料。

點選表頭的 **−** 或按 Ctrl+H 可隱藏欄位。點選 **Show all** 或按 Ctrl+Shift+H 可還原所有欄位。複製和貼上都會略過隱藏欄位。隱藏欄位也會移除該欄的排序和篩選條件。

用九欄的 [Project tracker](../../README.md#reordering-and-pinning-columns) 試試看。拖曳表頭或按 Ctrl+左／右方向鍵，可在同一區內移動欄位。按 Ctrl+P 可固定或取消固定目前欄位，左側最多固定三欄。按住 Shift 滾動滑鼠滾輪，或拖曳底部捲軸，就能以整欄為單位捲動。已選取的欄位即使捲出畫面，複製時仍會包含在內。

示範視窗支援[儲存配置與組合篩選](../../README.md#saving-a-layout-and-combining-filters)。重新開啟同一個範例時，會還原欄位順序、隱藏狀態、固定欄和欄寬。按 Ctrl+Shift+R 可重設配置。搜尋字詞、排序和篩選條件只在當次使用期間有效。

示範視窗會在背景執行搜尋、排序和篩選。顯示 **Loading…** 時，表格和筆數仍是上一次查詢的結果。繼續輸入可取代正在執行的搜尋，按 Esc 可取消。請等結果更新後再編輯資料列。

全域搜尋會在停止輸入 120 毫秒後開始。按 Enter 可略過剩餘等待時間。使用輸入法時，請先完成組字。

連按幾次 Page Down，表格會沿著捲動方向預先讀取資料。載入新頁時，仍可用滾輪或導覽鍵改變目標位置。按 Esc 可取消跳頁。

按 End 再按 Page Up，可從篩選結果的尾端往前翻頁。[分頁效能測試](../../format/README.md#measuring-table-paging)會量測預取完成率和換頁等待時間。

[SQLite 分頁分析工具](../../format/README.md#profiling-sorted-sqlite-pages)會量測排序查詢傳回第一列所需的時間，並記錄表格為填滿一頁讀取了多少筆候選資料。

[數字篩選測試](../../format/README.md#measuring-numeric-filters)分別量測新連線首次套用數字條件和後續調整門檻的時間，並以獨立的 SQL 查詢核對結果。

[首屏搜尋測試](../../format/README.md#measuring-the-first-search-page)會檢查全域搜尋在什麼情況下能沿用計數時找到的資料，直接填入第一頁。

按原始順序搜尋一到兩個字元時，背景執行緒會檢查每一列，只為首批符合條件的資料建立完整的顯示列。[短字串搜尋測試](../../format/README.md#measuring-short-searches)會比較啟用與停用文字快取時的搜尋延遲和程序私有記憶體用量。快取預設關閉。

[快取策略比較](../../format/README.md#comparing-cache-policies)會測試首次搜尋就建立、第二次搜尋才建立，以及由 `auto` 根據資料列數、轉小寫後的文字大小與快取容量上限決定何時建立快取。

[短字串搜尋壓力測試](../../format/README.md#stress-testing-short-searches)涵蓋長文字、隱藏欄位、連續編輯，以及快取超出上限後的逐列掃描。

設定 `RTN_TABLE_TEXT_CACHE=incremental` 後，[實驗性快取](../../format/README.md#incremental-updates-after-a-save)可在儲存、復原或重做單一儲存格變更後，只更新受影響的資料列。

[批次測試](../../format/README.md#chunked-updates-after-a-paste)以十萬筆資料比較 `RTN_TABLE_TEXT_CACHE=chunked` 與其他快取更新策略，涵蓋貼上 32 列、復原和重做。 `chunked` 模式會將列 ID 和偏移量存入同一個陣列。每個區塊最多包含 256 列，並各自保留文字緩衝區。

[快取比較測試](../../format/README.md#comparing-batch-cache-policies)涵蓋長文字、混合欄位與 8 MiB 預算邊界。部分資料表只有其中一種快取配置能容納。

設定 `RTN_TABLE_TEXT_CACHE=adaptive` 可試用自適應快取。系統優先採用分塊配置，只有平坦配置符合預算時就改用平坦配置，兩者都超出預算時則直接掃描。預設行為維持不變。建立分塊快取時，背景執行緒會重複使用一個上限為 128 KiB 的暫存緩衝區，掃描結束後即釋放。

[資料列長度實驗](../../format/README.md#row-length-distributions)比較平均長度相同、分布不同時，平坦與分塊配置的記憶體用量和搜尋時間。

[搜尋與編輯實驗](../../format/README.md#search-and-edit-histories)量測首次批次編輯時從平坦快取切換到分塊快取的成本。只有測試版本會這樣切換。

使用 `adaptive` 時，背景執行緒會[合併多筆提交的變更](../../format/README.md#combining-committed-row-ids)，包含復原與重做，最多修補 32 個不同的資料列。交易回滾會保留先前待修補的變更。累計到第 33 個不同的資料列時，系統會重新載入。

[快取長時間測試](../../format/README.md#long-running-cache-sessions)會在同一個表格工作階段反覆編輯、復原、重做及更換讀取連線，追蹤記憶體用量。加上 `--baseline` 可交換兩個 `adaptive` 版本的執行順序，逐次核對搜尋時的快取決策與保留位元組數。

[讀取連線記憶體測試](../../format/README.md#measuring-sqlite-reader-memory)會檢查 SQLite 是否先關閉舊的讀取連線，再開啟新連線。

在 Linux 上，分頁就緒時會立即通知視窗。[輸入延遲測試](../../format/README.md#measuring-input-to-presentation)會與每 16 毫秒輪詢一次的方式比較，量測從收到按鍵或滑鼠滾輪事件到合成器呈現該頁的時間。

[視窗快取比較測試](../../format/README.md#comparing-cache-policies-in-a-window)會量測預設設定和 `adaptive` 的畫面呈現延遲與私有記憶體用量，涵蓋首次搜尋、再次搜尋、連續輸入，以及貼上 32 筆資料、復原並重做後的搜尋。

[搜尋次數測試](../../format/README.md#comparing-search-frequency)在獨立視窗中分別執行一、二或三次短字串搜尋，比較預設、`second` 和 `adaptive`，另測只使用 FTS5 的情境。

[多視窗測試](../../format/README.md#measuring-memory-across-open-windows)比較開啟 1、4、8、16 個視窗時的記憶體用量和搜尋延遲。多視窗組會先關閉一半，再於其餘視窗搜尋，最後確認所有測試程序都已退出。

[8 MiB 快取上限測試](../../format/README.md#testing-the-8-mib-cache-limit)使用多語文字，驗證分塊與平坦儲存、超限後退回掃描，以及關閉視窗後的記憶體用量。其中一組資料轉成小寫後多出 1 個位元組，剛好讓分塊配置超過上限。

[配置器測試](../../format/README.md#measuring-retained-allocator-pages)會確認快取建置失敗後是否已釋放所有區塊，並分別量測 Rattle 仍在使用的配置、SQLite 記憶體用量，以及各配置器可釋放的私有記憶體頁面。

[記憶體釋放實驗](../../format/README.md#timing-a-single-release-on-cache-overflow)會在快取超限後歸還一次閒置記憶體，量測首次與後續搜尋的延遲及記憶體用量。

[編譯版本比較](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery)會分開量測釋放記憶體與編譯差異的影響，並確認分塊建置失敗後，下次搜尋能改用平坦快取。

[搜尋工作執行緒實驗](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build)會驗證快取建置失敗後，只有在目前快照的後續搜尋都必須掃描時，才釋放一次閒置記憶體。若仍能改用平坦快取，就保留記憶體供重建。

[多視窗並行測試](../../format/README.md#concurrent-window-searches-under-memory-pressure)會讓四個或八個視窗同時搜尋，分別量測正常狀態和記憶體壓力下的記憶體用量及畫面呈現延遲。

[不同記憶體上限的重複搜尋測試](../../format/README.md#repeated-searches-at-different-memory-limits)沿用相同的八視窗環境，每個視窗連續搜尋九次，比較三種記憶體額度與未設軟上限時的表現。

[固定記憶體額度測試](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance)比較兩種資料量在 2、4、8 個視窗下的搜尋表現，並核對讀取器是預估超限而略過快取，還是建立快取時才達到上限。

[首次搜尋診斷](../../format/README.md#diagnosing-the-first-search)先重複執行相同的二進位檔，量測時間波動，再用獨立的計時版本分析 SQLite 讀取、快取建立及記憶體釋放各階段。

[SQLite 掃描方式比較](../../format/README.md#comparing-sqlite-scan-plans)會先核對結果順序、欄位驗證與取消行為，再量測全表掃描後排序的成本。

[只排序命中資料的實驗](../../format/README.md#sorting-only-matching-rows)比較三種讀取方式，並檢查大量命中和快取重用對掃描的影響。

[位置位元圖實驗](../../format/README.md#dense-searches-with-a-position-bitmap)測試大量命中時的搜尋和首頁順序，並核對十萬筆資料的記憶體用量。

[三段取樣實驗](../../format/README.md#selecting-a-scan-with-three-samples)檢查首次搜尋何時能一次掃描就建好快取，以及估算錯誤時讀取器如何處理。

按住 Shift 點選表頭或按 Ctrl+Shift+S，依序新增排序欄、反轉方向或移除排序。數字代表優先順序。按住 Ctrl 點選表頭，或在儲存格按 Ctrl+F，即可篩選該欄。輸入部分文字或整數比較式（如 `>=14`），按 Enter 套用。每列須符合所有條件。留白送出可移除單一條件，離開編輯器後按 Ctrl+Shift+F 可清除全部欄位篩選。

## 用鍵盤操作元件

用[多層選單](../../examples/layers.tsx)試試對話框內的選單，或在[搜尋範例](../../examples/search.tsx)按 Ctrl+K 開啟指令面板。這些預設樣式的元件來自 `@rattlenative/ui`。

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab 與 Shift+Tab 可切換焦點。用方向鍵移到選項，按 Enter 確認。Escape 會關閉最上層，並保留已綁定欄位的修改。若希望按取消時捨棄變更，請用獨立的訊號保存草稿。

## 串接 Rust 與 SQLite

[專案規劃範例](../../examples/planner.tsx)透過 `model` 和 `relation` 將任務連到專案與標籤。用 `query` 搭配 `lookup` 顯示專案名稱，同時保留每個任務的 ID。

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

用 `request` 呼叫具型別的 Rust 命令，用 `requestRow` 操作特定資料列。修改 Rust 資料結構後，執行 `./rattle-native bindings` 重新產生 TSX 型別。再次開啟同一個資料目錄即可查看已儲存的紀錄。

## 用 DataTable 分頁

請使用新的範例目錄。[可寫入的範例](../../examples/table.tsx)會載入八本書，[分頁瀏覽器](../../examples/paged.tsx)會讀取同一份資料庫。若想試試下方的雙欄版面，只需替換瀏覽器中的表格。

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

點選欄名可依序切換升冪、降冪和原始順序，同值的資料會維持原本的順序。Page Up 和 Page Down 可跨頁選取。滾輪只會捲動內容，`bind` 保存的 ID 不會改變。

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

設定 `paging="sqlite"` 後，由 SQLite 篩選與排序全部資料。`count` 回傳符合條件的總筆數。執行期為每張表格保留 `visibleRows` 筆資料（1 至 32，預設 8）。搜尋部分字串或跳到很後面的頁面，仍可能掃描大量資料。

使用 `persist` 或 `model` 儲存資料。分頁集合支援分頁表格與 `count`。清單、圖表和其他彙總運算請用預設的記憶體模式。其他程式寫入後，請重新開啟檢視器。

### 編輯儲存格

欄位預設唯讀。可在個別原始欄位加上 `editable: true`。ID 與關聯查詢帶入的欄位維持唯讀。文字限單行，UTF-8 編碼後最多 512 位元組。數字需為 64 位元有號整數。

執行 `./rattle-native demo-paging`，雙擊書名或頁數，也可將焦點移至資料列後按 F2。按 Enter 或點擊儲存格外側即可儲存。按 Tab 會先儲存，再移到同一列的下一個可編輯欄位。按 Esc 放棄目前的草稿。驗證失敗時可直接修正標紅的值，或按 Esc 取消。

以下指令會在暫存資料庫修改編號 1 的書，再搜尋新書名。應該只會找到一本書，頁數為 543。

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![編輯器保留輸入錯誤的頁數，方便修正](../paged-edit.png)

### 批次貼上、復原與重做

書目範例用 `required: true` 拒絕空白書名，並以 `maxLength: 120` 將書名限制在 120 個 Unicode 碼位內。文字仍受 512 位元組的限制。頁數設定為 `min: 1` 和 `max: 5000`，包含上下限。

將焦點移至資料列後按 Ctrl+V，貼上以 Tab 分隔的資料。每行依序填入可編輯欄位，略過 ID 和作者。每行欄數必須相同，且整批資料都要落在已載入的範圍內。驗證失敗或資料庫寫入出錯時，整批都不會儲存。

離開文字編輯器後，按 Ctrl+Z 可復原整批儲存，按 Ctrl+Y 或 Ctrl+Shift+Z 可重做。執行期間會保留最近 32 次儲存紀錄，重新載入或結束後清空。儲存新變更會清除重做紀錄。以下 Bash 範例會貼上三列資料，再復原並重做。

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![第 2 筆的頁數不合法，先前儲存的資料都維持原值](../paged-batch.png)

執行 `./rattle-native bench-paging --edits`，比較十萬筆書目在啟用與停用 FTS5 時貼上、復原與重做的延遲。每種情境都使用 `out/` 下的獨立暫存資料庫。暖機 4 次後取樣 40 次，CSV 以毫秒列出中位數與第 95 百分位數，不含初始化與繪圖。在 Linux 上，RSS 是各批次之間取樣的整個程序常駐記憶體量，單位為 KiB。執行佇列百分比則估算等待 CPU 排程的時間占比。

**桌面寫入佇列（實驗功能）**。執行 `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` 即可用暫存資料試用。預設仍為同步儲存。使用 `run` 開啟 SQLite 分頁表格時，佇列最多容納 8 筆操作，包含處理中的一筆，額滿時會提示。編輯、貼上、復原和重做依序執行，每次提交成功後才更新表格。其他輸入可能需要等到佇列清空。

關閉視窗時會等待已接受的寫入完成。寫入失敗時，視窗會保持開啟並取消後續排隊的操作。按 Ctrl+S 只重試失敗的那一筆，或按 Esc 確認錯誤後回到草稿。處理完畢後可再次關閉視窗。

### 邊輸入邊搜尋

執行 `./rattle-native demo-paging` 並輸入 `Rust`。琥珀色底線表示文字尚未套用。停打 120 毫秒後，背景工作執行緒會以唯讀方式查詢 SQLite。按 Enter 可略過剩餘等待時間。繼續輸入會取消前一次搜尋。表格與筆數會一起更新，查詢失敗時則保留原本的篩選條件與結果。

| 等待查詢 · 十萬本書 | 已套用 · 兩萬筆結果 |
| --- | --- |
| ![等待查詢 · 十萬本書](../filter-pending.png) | ![已套用 · 兩萬筆結果](../filter-applied.png) |

供主程式命令或清單新增操作讀取的輸入框仍採同步更新，`inspect`、排序與捲動也是同步執行。效能測試中的 `deferred_edit` 量測送出輸入所需時間，`longest_poll_per_search` 記錄每次搜尋中耗時最長的一次 `poll_filters` 呼叫。兩者都不代表等待結果的總時間。

### 依查詢結果的位置選取

第一行會從範例書目篩出兩萬本書，依頁數排序，再依序選取最後一筆和第一筆。`@catalog:index:0` 會選取目前順序的第一筆結果。若要指定某本書，可在它符合篩選條件時使用 `@catalog:select:104` 指定 ID。

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

第二行量測搜尋、相鄰翻頁與交替按 Home、End 的執行時間。結果以微秒顯示中位數和第 95 百分位數，不含初始化與繪圖。相鄰翻頁會從目前載入的資料列接續查詢。跨越多頁時仍可能掃描大量資料。

### 使用 FTS5 建立書目索引

請使用支援 FTS5 trigram 的 SQLite。先關閉瀏覽器，再為上方的八本書建立索引。最後兩行可單獨執行，分別用於試搜多語書名，以及比較同一批十萬筆資料在建立索引前後的效能。

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

輸出中的 `search FTS5 trigram` 表示這次搜尋用了索引。搜尋文字轉成小寫後，至少需有三個 Unicode 字元才會用索引比對連續子字串。引號、`*` 和 `OR` 都按原文搜尋。較短的字詞和含關聯欄位的查詢會逐筆比對。

首次執行 `index` 即可啟用索引。之後透過 Rattle Native 新增、修改或刪除單筆資料時，索引會在同一筆交易中同步更新。替換整個集合仍會處理所有資料列。

外部程式寫入後，受影響集合的索引會失效。重新開啟分頁檢視器後，桌面程式只會在背景重建失效的索引。重建期間或失敗後仍可逐筆搜尋。`inspect` 會略過修復，也可手動執行 `index` 重建全部索引。

以下範例會在含十萬本書的暫存書目中模擬外部修改。在視窗輸入 `Repaired`，應該只會看到編號 502 的書。

```sh
./rattle-native demo-paging --repair
```

## 封裝畫面

執行 `cargo build --locked`，將 `target/debug/rattle-native` 和編譯檔複製到已安裝原生函式庫的相容桌面環境。在兩個檔案所在的目錄執行 `./rattle-native run tailwind.tsx.rshb`。

[快速入門](README.md)
