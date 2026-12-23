# RSH2 / RSH4 / RSH5 / RSH6 / RSH16 契約與 Rattle 視窗

R3 支援可調整大小的 Linux 視窗、鍵盤焦點、部分樣式和單行表單。Rust 仍為預設。UTF-8 輸入最多 4 MiB，每行一筆，欄位以空格分隔，數字為十進位 u32。標題與標籤最多 512 位元組，保留內部空格，不可全空白。

| 記錄順序 | 規則 |
| --- | --- |
| `version count title` | 1–128 個狀態，從 0 開始。 |
| `Q name "text"`, `G name 0`, `G name 1` | RSH4、RSH5、RSH6 和 RSH16 在樣式與鍵之前最多宣告 128 個不重名的文字或旗標訊號，每筆最多 512 位元組。 |
| `Y selector property=value …` | RSH6 與 RSH16，在鍵與節點前宣告。具名規則逐項覆寫基礎樣式。 |
| `K key name` | 可選。鍵與名稱皆唯一，鍵須出現於快照。名稱最多 512 位元組，以點分隔非空的英數、底線或連字號片段。 |
| `N R`、`N C`、`N T text`、`N V number`、`N B label` | 橫列、直欄、文字、狀態值、按鈕。索引從 0 開始，最多 64 × count 個節點。 |
| `N I name placeholder`, `N L template` | RSH4 / RSH5 / RSH6 / RSH16 · 單行輸入欄位與含有 `{name}` 的標籤。 |
| `N X name label` | RSH16 核取方塊直接切換旗標的 0 與 1。 |
| `S key:parent:index …` | 每個狀態依序一份前序快照，含 1–64 個節點。父節點為根 0 或仍開啟的容器，最多巢狀 16 層。鍵非零且在快照內唯一，跨狀態類型固定。索引必須存在，V 等於狀態編號。 |
| `E from slot to op …` | 來源與目的狀態皆存在。每個按鈕位置恰有一條邊或一個清除或新增動作，位置從 0 開始，其他節點不可有邊。 |
| `A from slot clear name` | RSH4 / RSH5 / RSH6 / RSH16 · 清除文字訊號，同步更新所有繫結。 |

每個目標位置用 `.` 保留、`Mkey:parent` 移動或 `Pkey:parent:index` 寫入。所有移動都讀取原樹，操作數決定新長度。結果必須等於目標快照，優先保留，其次移動。載入失敗會以 2 結束，不輸出初始畫面。`invalid:` 表示內容錯誤，`unsupported:` 表示超出子集，包括其他版本、未支援的屬性與儲存。不會回退至 Rust。

## 記憶體內的列表

Studio checklist 支援即時篩選，Reading queue 則示範兩行標籤。每份列表預設上限為 128 筆。新增時去除頭尾空白，成功後清空草稿。空白草稿或列表已滿時保留原值。ID 依新增順序遞增，刪除後不重用。

搜尋會去除頭尾空白、轉成小寫後比對子字串。上下移動只交換相鄰的可見列，計數包含隱藏列。按下和放開滑鼠時若目標 ID 不同，這次點擊會取消。列首可放標籤、核取方塊或最多四行的標籤欄，後方最多三個按鈕。可編輯完成狀態。尚未支援任務改名與持久化。

RSH5 · `J name`, `N U name filter`, `W …`, `A from slot push name draft`, `{name.open}`, `{name.done}`

```sh
"$run/replay" draft=Map 2 draft=日記 2 query=map 7:1:toggle 5 < "$run/tasks.rshb"
```

## 虛擬列表

可選的 Rattle 測試入口接受 `--list-limit=N`（1 至 10,000）和多個 `--prime=ACTION`，在首張畫面前執行操作。命令列引數可能被其他程序讀取，僅使用合成資料。將 `run` 設為 `run.sh` 輸出的目錄，以下指令會在記憶體內新增一萬筆任務。

列表保留完整捲動高度，只為可見或部分可見的固定高度列建立控制項。Tab 可移至畫面外的列。所有資料仍在記憶體內，搜尋條件改變時掃描並快取相符位置，捲動時重用。`--trace-viewport` 記錄捲動位置、建立的格數與可見 ID。`--full` 會替全部相符列排版並完整重繪，供逐張比對。`viewport.json` 中的格數只反映排版工作量。

```sh
./runtime/rattle/build.sh
python3 -I tests/conformance/virtual.py "$run" --demo
```

## 唯讀 SQLite 分頁實驗

依下方說明準備環境，另需 SQLite 開發檔、FTS5 trigram 和 Cargo 的 `sqlite` 離線相依套件。執行 `nice -n 15 ./tests/conformance/paged.sh`，在 `out/paged.*` 查看 `results.txt`、逐頁紀錄與 `versions.txt`。測試只編譯一次 [TSX 範例](../tests/conformance/paged.tsx)。Rust 建立資料表與索引，Python 寫入十萬筆合成資料，獨立核對兩端的筆數、位置、索引使用情形、ID、書名及作者。

[分頁快取](../runtime/rattle/paging/src/cache.rt)最多保留三個可見範圍。顯示 8 列時最多保留 24 列，另有暫存區和 SQLite 緩衝區，此數字不代表程序記憶體用量。變更篩選文字會回到開頭。讀取失敗或資料庫版本變更時停止輸出新畫面。短查詢或索引不可用時，會同步逐列比對 Unicode 文字。測試使用寫入端提供的索引格式。

此獨立無視窗程式預設支援範例中的唯讀 RSH24 Book 表格，可見範圍為 1–32 列。一般載入器、視窗和預設值維持原樣。純快取測試由 Bazel 檢查，SQLite 程式使用 `--unproved` 連結。

## 可選的原生 Book 表格視窗

備妥 Linux POC 相依套件、SQLite、Sway、wtype、grim 和 ImageMagick，執行 `nice -n 15 ./tests/conformance/paged.sh --window`。[測試](../tests/conformance/paged_window.py)會在隔離的 Wayland 顯示環境中，使用已建索引的合成資料庫副本啟動[視窗](../runtime/rattle/paging/window.rt)，保存局部和完整重繪截圖、像素雜湊、兩端狀態與更新區域。若要在自己的桌面預覽，請分別將輸出的 Evidence 和 Window evidence 路徑設為 `run` 和 `window`。

```sh
"$window/desktop" "$run/paged.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")"
```

按一下列或用上下鍵選取。滾輪、Page Up、Page Down、Home 和 End 捲動時會保留選取 ID。按一下搜尋欄或按 Tab 取得焦點。文字從末尾加入，Backspace 刪除一個字素，Esc 取消組字或清空篩選。只有已提交的文字會改變結果，仍符合條件的選取列會回到可見範圍。紀錄含查詢文字與可見列，僅限合成資料。獨立測試視窗預設為唯讀，使用 `--unproved` 連結。

輸入時先顯示草稿，停止輸入 120 毫秒後，[背景搜尋](../runtime/rattle/paging/filter.rt)會透過獨立的唯讀連線查詢。顯示 `Searching…` 時，筆數與資料列仍對應上一次成功的查詢。變更草稿或選取列會取消舊請求。畫面更新前會檢查請求序號和資料庫版本。若顯示 `Search failed`，會復原查詢文字並保留原有資料。關窗時會取消搜尋，等背景執行緒結束後才釋放 SDL 資源。啟動、一般捲動與無視窗重播仍同步執行。

`--window` 包含[交錯操作測試](../tests/conformance/filter_window.py)。測試版使用相同的 Rattle 目的檔，另由 C 回呼暫停掃描或延後送回結果，驗證連續輸入、舊結果、改選、取消、鎖庫失敗與重試、顯示前外部寫入及搜尋中關窗。鎖庫和寫入僅在合成資料庫副本執行。各情境的截圖與 `events.log` 位於 `$window` 下，刻意暫停的時間無法用來評估效能。

## 在測試副本中編輯單格

僅用合成資料執行 `nice -n 15 ./tests/conformance/paged.sh --edit`。將輸出的 `Evidence` 和 `Window evidence` 路徑分別指定給 `run` 和 `window`。[編輯器](../runtime/rattle/paging/cell.rt)需要[可編輯範例](../tests/conformance/editable.tsx)，每次啟動都要指定尚未建立的目錄。來源以唯讀方式開啟，所有寫入都在標有 `TEST COPY` 的副本上進行。

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-1"
```

連按兩下 Title 或 Pages，也可以按一下再按 Enter。輸入會取代原值，Enter 儲存，Esc 取消，關閉視窗會捨棄草稿。書名必須是非空白的單行文字，最多 120 個 Unicode 碼位。頁數須為 1 到 5000 的整數。ID 和作者唯讀。

[儲存](../runtime/rattle/paging/sqlite/write.rt)時，同一筆同步交易會更新 SQLite 和 FTS5，並準備篩選後的資料頁。提交成功後才更新畫面。資料列可能不再符合查詢，選取的 ID 仍會保留。若資料庫忙碌，回滾後會保留草稿，解鎖後按 Enter 即可重試。[回滾測試](../tests/conformance/editable.py)與[視窗測試](../tests/conformance/cell_window.py)涵蓋單格及批次編輯。視窗測試還需要 `wl-copy` 和 `wl-paste`，兩者都在隔離的 Wayland 桌面執行。

### 貼上、復原與重做

退出儲存格編輯模式，選取可見列後按 Ctrl+V。每行填入書名，可在書名後加上 Tab 和頁數。各行欄數須一致。貼上從 Title 開始，跳過 Author，範圍不能超出可見列。範例一次顯示八列。欄位驗證失敗時會指出第一個錯誤的列 ID 與欄位，整批都不儲存。

Ctrl+Z 復原一批，Ctrl+Shift+Z 或 Ctrl+Y 重做。單格儲存與批次貼上共用最近 32 筆操作紀錄。復原與重做都依原始 ID 操作，並重新選取首列 ID，即使該列被篩選隱藏也一樣。只有成功提交新變更才會清除可重做的紀錄。關閉視窗後歷史會清空，副本保留已儲存的值。

### 選用背景寫入

測試視窗預設同步儲存。在新副本目錄後加上 `--async-writes` 可啟用[寫入佇列](../runtime/rattle/paging/queue.rt)，需要序列化模式的 SQLite 連線。背景執行緒依序處理命令，視窗維持上一次提交的畫面。含執行中的命令最多八筆，超出時拒絕新增。每筆排入佇列的貼上操作會記住當時的剪貼簿文字與可見列 ID。若目標列已離開可見範圍，該筆貼上會失敗。導覽可能等到佇列清空才執行。

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-2" --async-writes
```

使用 `--async-writes` 時，背景執行緒先存好結果，再送出專用的 SDL 事件。只有視窗執行緒能取走結果，重複通知不會重複套用。寫入期間若 250 ms 內沒有事件，視窗會檢查是否漏收通知。若要對照舊版的 8 ms 輪詢，請將 `--async-writes` 換成 `--poll-writes`。

關窗會等待已接受的寫入。若寫入失敗，會取消後續命令與關窗請求。按 Ctrl+S 只重試失敗的命令，按 Esc 關閉提示並回到尚未儲存的儲存格草稿。處理完畢後可再次關窗。[視窗測試](../tests/conformance/write_window.py)另用測試版在 COMMIT 前暫停，檢查執行順序、回滾和關窗等待。暫停時間不作效能量測。

### 量測寫入延遲

在 Linux 安裝視窗測試所需工具後，執行 `nice -n 15 ./tests/conformance/paged.sh --bench`。[測試程式](../tests/conformance/write_timing.py)在隔離的 Wayland 桌面上使用十萬筆含 FTS5 索引的合成書籍資料，每輪建立新副本。一個循環會貼上八列書名和頁數，再依序復原、重做、復原。`single` 等每次資料更新後才送下一鍵，`burst` 一次送出四鍵。每種模式與節奏各跑四輪，每輪暖身四個循環，再量測 25 個循環。

[量測程式](../tests/conformance/write_timing.c)與一般視窗使用相同的 Rattle 物件檔。`summary.csv` 的 `dispatch_us` 是按鍵在 SDL 佇列的等待時間。`first_us` 計算每組輸入到首次畫面回應的時間，可能只有儲存提示。`data_us` 計算各鍵到已提交資料列更新的時間，`group_us` 則算到整組最後一次資料更新。`transaction_us` 從 BEGIN IMMEDIATE 到 COMMIT，含索引更新與資料頁準備。畫面量測終點為 SDL 更新介面返回，不含實體螢幕延遲。RSS 是整個程序的常駐記憶體，單位為 KiB。

每組比較同步寫入（`sync`）、8 ms 輪詢（`poll`）和 SDL 事件通知（`queued`）。`postcommit_us` 記錄 COMMIT 返回到 SDL 完成提交更新資料列的時間。`safety_timeouts` 是含暖身在內的備援檢查次數。

`trials.csv` 記錄每組測試的主機負載。若任一輪 CPU 閒置率低於 50%、CPU 壓力超過 10%，或視窗與寫入執行緒的排程等待時間合計超過經過時間的 5%，三種模式都重跑。`events.csv` 保留所有量測事件，摘要只採計通過負載檢查的組別。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-journals`，在合成副本上比較預設的 `DELETE` 回滾日誌與 `TRUNCATE`、`PERSIST`。三者都使用 SDL 通知和相同的 SQLite 同步設定。`trials.csv` 記錄實際設定與關閉後的日誌大小。保留的日誌可能含有舊值。只有測試程式會切換模式。`--edit` 也會在各模式阻擋 COMMIT，檢查回滾、FTS5 和重試。

兩種量測都將交易拆成 BEGIN、重新讀頁以外的 SQL 準備、資料列更新、明確執行的 FTS5 操作、重新讀頁、COMMIT 和其他耗時。`commit_us` 包含 SQLite 延後執行的工作。`slowest.csv` 收錄每種模式和節奏通過負載檢查後最慢的 20 筆交易，可逐筆比對各階段耗時。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-io` 可重跑日誌比較，只有副本的寫入連線會使用[測試 VFS](../tests/conformance/commit_io.h)。需使用 Linux 上 SQLite 的 `unix` VFS 與第 3 版檔案介面。`db_sync_us` 和 `journal_sync_us` 分別為 COMMIT 期間主資料庫與日誌的 `xSync` 耗時。CSV 另記錄同步次數、寫入耗時與成功寫入的位元組數、刪除或截短日誌的耗時，以及剩餘時間 `commit_other_us`。這些分項已包含在 `commit_us`，不含交易中較早的寫入。VFS 呼叫耗時包含排程等待，無法據此推斷裝置延遲或斷電時的資料完整性。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-wal`，比較 DELETE 與自動 checkpoint 門檻為 1,000 頁和 100 頁的 WAL。每個副本的寫入連線都會核對 `synchronous=FULL`。WAL 模式下，日誌欄位量測的是 WAL 檔。`checkpoints.csv` 依 COMMIT 是否寫回主資料庫分組，無法計入未寫回任何頁面的 checkpoint 嘗試。`trials.csv` 記錄關窗前後的 WAL 大小與關窗請求到程序退出的時間。

[恢復測試](../tests/conformance/wal_recovery.py)使用 1,000 頁門檻，涵蓋讀者持有舊快照、SQLite 否決復原交易、復原提交前後程序突然退出，以及 Rust 和 Rattle 重新開啟同一份資料庫。這只模擬程序中斷。外部連線完成 TRUNCATE checkpoint 後，即使資料列未變，`data_version` 也可能改變，導致復原被拒絕。測試以 `LIMIT` 標示並核對防覆寫檢查仍有效。資料庫開啟期間須保留 WAL 與共享記憶體檔。一般執行期維持原有日誌設定。

執行 `nice -n 15 ./tests/conformance/paged.sh --wal-check`，可單獨驗證恢復與寫入衝突，無須開窗或量測效能。需要支援 `sqlite3.Connection.serialize` 的 Python 3.11 以上版本。`guard.csv` 中的 `control` 沿用原寫入流程，`pin` 在兩次寫入之間保留讀取快照，`late` 讓外部連線先完成 TRUNCATE 再取得快照。外部連線分兩次提交修改與還原後，整份資料庫可能逐位元組相同。測試確認復原操作仍會拒絕覆寫。

只有[測試程式](../tests/conformance/wal_probe.c)會額外保留快照。它會阻擋 TRUNCATE，仍可能錯過剛提交後的 checkpoint。比對 `idle-control.csv` 與 `idle-pin.csv` 可查看編輯器閒置時，外部連線提交 64 次、每 16 次執行一次 PASSIVE checkpoint 的 WAL 檔案大小變化。測試也確認編輯器關閉後可完成 TRUNCATE。

同一指令也會產生 `managed.csv` 和 `cycles.csv`。前者比較單純 checkpoint、外部回滾和外部提交後的 PASSIVE 與 RESTART。後者每組執行 163 次編輯（一次貼上與 81 對復原、重做），比較有無讀者持有舊快照的情況。另一條連線執行 checkpoint，遇到鎖定不等待。編輯器保留原有快照檢查，未額外保留讀取快照。

請一起檢視 `busy`、`frames` 與 `copied`。PASSIVE 回報 `busy=0` 時，仍可能有頁框尚未回寫。其他寫入者持有鎖時，即使全部頁框都已回寫，RESTART 仍可能回報 `busy=1`。這兩組測試等編輯器退出才執行 TRUNCATE，若讀者阻擋，則等它釋放快照後重試一次。其他工具在編輯期間截斷 WAL 仍可能觸發前述 `LIMIT`。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-passive`，比較 DELETE、WAL 自動 checkpoint（1,000 頁）與 WAL [測試用背景執行緒](../tests/conformance/passive_worker.h)（`walbg`）的非同步寫入佇列。三者皆採 FULL。背景模式關閉副本寫入連線的自動 checkpoint，每新增 1,000 個 WAL 頁框便請求 PASSIVE，偵測到 WAL 重用時重新計數。請求可合併，門檻不限制檔案大小。

三個不計時的視窗測試會在每次成功提交後發出請求，驗證復原與重做排隊時關窗、貼上遭否決後重試，以及舊讀者阻擋 TRUNCATE。關窗時先等背景工作結束並關閉寫入連線，再嘗試 TRUNCATE。測試程式釋放讀者後重試。計時時，負載檢查納入背景執行緒的排程等待。`trials.csv` 的 `bg_*` 包含暖機，`events.csv` 的 `checkpoint_write` 只計入寫入連線在 COMMIT 期間對主資料庫的寫入。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-hybrid`，比較 WAL 自動回寫（`wal1000`）、背景回寫（`walbg`）與混合模式（`walhybrid`）。混合模式在 50 毫秒內沒有新提交時，於背景執行 PASSIVE。WAL 累積到 1,500 個頁框時，寫入執行緒也會在 COMMIT 後執行 PASSIVE，耗時納入交易量測。若 WAL 繼續成長，每新增 1,000 個頁框才再試一次。這些實驗參數無法保證檔案大小上限。

`idle/idle.csv` 與 `stale-reader/idle.csv` 分別記錄沒有舊快照和讀者持有舊快照時，每次快捷鍵操作後的回寫進度。關窗時略過尚未到期的閒置計時器，等候已開始的工作。兩項混合模式測試都使用 Linux pidfd 退出通知產生 `close.csv`。每個中位數涵蓋四輪，兩種輸入節奏各兩輪。選用的 150 毫秒停頓在關窗請求之前，不計入耗時。先前量測以輪詢偵測程序退出，關窗時間不宜直接比較。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-async-hybrid`，比較 `walbg`、`walhybrid` 和 `walasync`。在 `walasync` 中，1,500 頁框門檻和閒置 50 毫秒觸發的回寫都由同一條背景執行緒處理。寫入執行緒不等候回寫完成，關窗時仍等候背景工作結束。`trials.csv` 的 `high_runs` 記錄背景門檻回寫次數，`high_blocked` 記錄忙碌或未完成的次數，`high_overlap` 記錄背景執行緒在登記完成前已觀察到新提交的次數。

`gaps.csv` 的三組額外對照各執行 116 次編輯，每 16 次暫停輸入至少 150 毫秒並核對資料列和 FTS5。`gaps-*/boundaries.csv` 記錄每段最後一次提交的 WAL 頁框數與暫停後的檔案大小。重用頁框時檔案大小可能維持不變。這三組不列入延遲統計。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-backpressure`，比較 `walasync`（不等待）、`walwait4`（4 毫秒）和 `walwait10`（10 毫秒）。只有高水位請求後的下一次寫入可能在 BEGIN IMMEDIATE 前等待。背景回寫一旦返回，即使忙碌或未全部寫回，寫入執行緒也會繼續。以單調時鐘計算的期限到達時也會繼續。畫面執行緒不參與這項等待，關窗時仍會等背景工作結束。

等待已計入 `begin_us` 和 `transaction_us`。`events.csv` 中正數的 `ticket` 代表對應的回寫請求。若有請求但 `backpressure_us` 為零，表示背景工作已完成。`timeout` 記錄是否逾時。排程可能使實際喚醒時間晚於期限。`trials.csv` 包含暖機。兩種等待模式也會在關窗測試中刻意暫停背景工作，確認復原只逾時一次，重做能接續執行。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-adaptive`，比較不等待、固定 10 毫秒上限與 `waladaptive`。自適應模式第一次達到 1,500 個頁框時不等待。只有前一次高水位回寫已全部完成，且 WAL 沒有重用跡象又增加 1,000 個頁框時，下一筆寫入前才最多等待 10 毫秒。頁框數下降就重設判斷。先前回寫仍在執行或未全部寫回時不等待。

各輪的 `decisions.csv` 記錄自適應模式在高水位時的決定。測試程式重播頁框數，核對哪些寫入可等待。不計時的 `stalled` 對照組會暫停第一次符合等待條件的回寫，直到 116 次編輯全部完成。測試核對只逾時一次，並在釋放背景工作前檢查資料列和 FTS5。這項策略無法保證 WAL 大小上限。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-soak`，在同一個 `waladaptive` 視窗中，對十萬筆合成書籍資料的新副本執行一萬次交易。共十輪，每輪連續編輯 600 次，搜尋並清除篩選，再分四組各編輯 100 次，組間至少暫停 150 毫秒。寫入期間，另一條唯讀連線會在同一份快照中核對資料列與 FTS5。第 3、8 輪另各保留舊快照 1,000 次提交，釋放後檢查 WAL 能否重用，關閉後再驗證資料庫完整性。

`spans.csv` 在 50 個區段結束時記錄 RSS、私有記憶體、WAL 頁框數、檔案大小與主機負載。重用 WAL 時檔案可能維持原大小。前 16 次編輯用於暖機，後續全部保留在 `events.csv`。`summary.csv` 依操作節奏與舊快照狀態彙整延遲。CPU 閒置低於 50%、CPU 壓力超過 10%，或介面、寫入與回寫執行緒合計排程等待超過 5% 的區段會排除，不會為此重跑。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-reclaim`，以全新的合成資料副本比較三種 WAL 策略。每種策略輪換順序跑三次，每次編輯 1,000 次。第 201 到 600 次提交期間保留舊快照，並驗證搜尋、復原與重做、FTS5、寫入端的 `data_version` 及關閉流程。三組使用相同的自適應背景回寫機制。

- `retain` 保留 WAL 供重用，關閉時再回收。
- `idle` 每編輯 100 次並閒置至少 150 毫秒後，透過測試專用按鍵，讓視窗執行緒使用原寫入連線嘗試 TRUNCATE。若讀取端仍占用快照，就等下一個閒置區段再試。
- `limit` 將寫入端的 `journal_size_limit` 設為 32 MiB。SQLite 重用 WAL 時可縮小檔案，使用中的頁框仍可能超過這個實驗門檻。

`spans.csv` 記錄閒置回收前後的檔案長度 `wal_bytes`、`idle_bytes`，以及由檔案系統區塊計算的 `allocated_bytes`。`ui_checkpoint_us` 獨立記錄視窗執行緒回收的耗時。`events.csv` 的 `journal_truncate_us` 計入 COMMIT，摘要只統計實際截短檔案的樣本。延遲比較只採計三組都通過主機負載檢查的對應區段。正式日誌設定不變。

執行 `nice -n 15 ./tests/conformance/paged.sh --bench-limits`，在四份新副本上依序各編輯一萬次。先測試無回收門檻的 `retain`，再將寫入端的 `journal_size_limit` 分別設為 16、32、64 MiB。每次都在第 2,001 至 3,000 次及第 7,001 至 8,000 次編輯期間保留讀取快照。門檻在重用 WAL 時生效，使用中的 WAL 仍可超過門檻。

各組的 `recovery.csv` 記錄釋放快照後首次觀察到頁框數下降的提交。`truncate_to` 是 SQLite VFS 成功截短檔案時指定的位元組數。`spans.csv` 分開記錄檔案長度與實際配置空間，`trials.csv` 統計所有截短操作。延遲摘要排除暖機，只採計四組都通過負載檢查的對應區段。各策略依固定順序各跑一次，微小的時間差異仍需複驗。

執行 `nice -n 15 ./tests/conformance/paged.sh --recover-limit`，在隔離的 Wayland 顯示環境測試 32 MiB 自適應策略。測試保留讀取快照直到 WAL 超過門檻，再釋放快照並等待背景執行緒寫回所有頁框。下一個操作是貼上八列或復原該次貼上。每種操作各有一次正常關閉對照，以及五個程序中斷點，分別在 COMMIT 前、寫入首個新 WAL 頁框時、縮檔前、縮檔後，以及 COMMIT 回傳但介面尚未收到結果時。

測試保留中斷當下的資料庫、WAL 與共享記憶體檔。Rust 與 Rattle 各自首次開啟獨立副本，核對搜尋結果、十萬筆資料及全部 FTS5 索引項目，並與獨立重建的索引比對。`recovery.csv` 記錄中斷點、檔案大小、介面收到的完成次數及兩邊的恢復結果。`old` 代表原始書籍，`new` 代表貼上後的內容。本次測試的 SQLite 版本在縮檔前就能恢復這次變更。只憑介面未收到成功通知，無法判定重送是否安全。測試期間作業系統持續運作，未模擬斷電，也未還原記憶體中的復原歷史。

執行 `nice -n 15 ./tests/conformance/paged.sh --retry-check`，驗證無視窗的書籍編輯重試機制。只有新建的合成資料副本含測試資料表。Rattle 測試程式取得 SQLite 寫入鎖後，核對操作 ID、預期序號和完整請求。測試專用的 C 包裝函式將編輯器內層的 BEGIN 轉為儲存點，原有的 COMMIT 一次提交操作紀錄、資料列和 FTS5 變更。重送相同請求會傳回先前的結果，復原游標保持不動。同一 ID 搭配不同內容，或新請求使用過期序號，都會被拒絕。

`recovery.csv` 涵蓋貼上、復原、重做在提交遭否決及 COMMIT 前後程序中斷的情境。歷史遺失後，尚未提交的復原或重做無法接續。實驗會無限期保留完整請求文字，假設所有寫入端使用相同協定，未啟用自動重試。`trials.csv` 和 `summary.csv` 比較四組通過負載檢查的配對測試，每種模式每次執行 416 個操作，延遲排除前 16 個。操作紀錄的空間包含唯一索引，量測需要 SQLite `dbstat`。測試使用 WAL、FULL 同步、32 MiB 重用門檻和 SQLite 自動回寫，不含視窗繪製與自適應背景執行緒。

執行 `nice -n 15 ./tests/conformance/paged.sh --retention-check`，比較保留全部操作紀錄、保留最近 128 筆，以及刪除已滿 60 個模擬秒的紀錄。每批 32 個操作後及最後的閒置期結束時各清理一次，到期在清理時生效。三組都以原始基準序號作為操作 ID 的前綴。獨立資料列保存最後提交及最後清理的序號，即使紀錄全部清空仍保留。重送已清理的請求會回報 `expired request`，不執行編輯，也無法再取得原始結果。

`recovery.csv` 涵蓋清理期間的寫入競爭、提交否決與程序中斷。`sizes.csv` 分開記錄操作紀錄、索引與序號狀態占用的頁面、全庫可重用頁面，以及資料庫檔案長度。刪除紀錄無法保證縮檔或安全抹除。`summary.csv` 分開統計寫入與清理時間，每種策略採計三組各 512 個操作。門檻與模擬時鐘只用於測試副本。

執行 `nice -n 15 ./tests/conformance/paged.sh --schedule-check`，比較單一無視窗 Rattle 寫入程序的同步與延後清理。每次清理只保留最近 128 筆中，依模擬時鐘計算未滿 60 秒的紀錄。同步模式每 32 筆先清理再回覆。延後模式先回覆已提交的編輯，合併待清理工作，等到 5 毫秒沒有輸入，或自上次清理累積 128 筆寫入時執行。兩種模式都會在關閉時完成剩餘清理。限制在清理時生效，期間可能暫時超過 128 筆。

兩種模式交替先後順序，採計四對，每種模式每輪寫入 512 筆。`events.csv` 記錄從送出請求至收到回覆的時間，包含等待上次清理的時間。`sweeps.csv` 記錄觸發原因和清理到哪個序號。`trials.csv` 列出清理前的最高筆數、主機負載與關閉耗時。`recovery.csv` 檢查關閉時的清理失敗。最後的計時事件及四次各 25 毫秒的實際輸入間隔由測試程式提供，未包含圖形視窗。

執行 `nice -n 15 ./tests/conformance/paged.sh --segment-check`，比較原本的延後清理與每段最多清理 32、64 筆的做法。每段在同一交易內刪除紀錄並更新序號，段與段之間優先處理前景輸入。兩種分段模式的紀錄累積到 160、192 筆時，分別強制清完一段再接受下一筆寫入。關閉時清完所有已到期或超量的紀錄。中斷後依最後提交的序號與模擬時間接續清理。每段提交前，仍可查到該段的重送結果。

三種策略輪流跑完六種順序，每輪各寫入 512 筆。`events.csv` 與 `summary.csv` 的 `after_limit` 表示各策略強制清理後的下一筆請求。`after_control_limit` 以對照組觸發的位置比較三種策略，`after_any_limit` 則取三組觸發位置的聯集，均排除刻意安排的輸入停頓。`recovery.csv` 涵蓋第二段提交被否決、提交前與提交後中斷。門檻僅供無視窗測試副本使用。

執行 `nice -n 15 ./tests/conformance/paged.sh --adaptive-retention-check`，在相同的 192 筆上限下比較三種策略。`whole192` 一次清完符合條件的紀錄，`segment64` 每次交易最多清 64 筆，`adaptive192` 達上限時先清最多 64 筆並檢查輸入，等到 5 毫秒沒有輸入或關閉時，再一次清完剩餘的到期或超量紀錄。完整清理後最多保留 128 筆未滿 60 個模擬秒的紀錄。這些設定只用於測試副本。

每種輸入節奏都跑完六種順序，每輪寫入 512 筆，模擬時間相同。`continuous-*.csv` 沒有安排停頓，`gapped-*.csv` 每批 32 筆之間停 8 毫秒。用 `after_any_limit` 比較任一策略強制清理後的相同請求位置，用 `after_pause` 比較每次停頓後的第一筆回應。最後的計時事件與關閉合併計時。將 `run` 設為 `Retry evidence` 印出的本機目錄，執行 `python3 -I tests/conformance/verify_adaptive.py "$run"`，即可核對清理順序、逐筆比對十萬筆資料，並用本機建置的兩個執行環境驗證索引查詢。

## 重跑

執行 `nice -n 15 ./tests/conformance/run.sh --regression` 可跑無視窗回歸測試。流程先檢查套件重播與虛擬清單，再執行 `./tests/conformance/paged.sh --regression-check`，用合成資料副本檢查分頁、編輯、WAL 回復、重送與操作紀錄清理。第二個指令也能單獨執行。兩者遇到失敗就停止，均不開視窗、不等待主機負載降低，也不跑延遲量測。

離屏繪圖前先執行 `cargo build --locked --no-default-features --features software-drawing --example rattle-frame` 準備 Cargo 快取。執行 `./tests/conformance/run.sh --software` 可驗證套件重播與繪圖，略過分頁測試。完整回歸也包含這項檢查。Rattle 處理點擊並計算重繪區域，獨立的 Rust 程序執行繪圖命令，逐幀比對局部與完整重繪的像素。結果目錄保留 `.draw` 命令與 `.ppm` 圖片。詳見[支援範圍與範例](../README.md#offscreen-drawing-driven-by-rattle)。

依照 [SDL3 互動視窗說明](../README.md#interactive-software-window) 建置 `rattle-window`。執行 `./tests/conformance/run.sh --software-window`，在隔離的 Wayland 桌面比對滑鼠操作後的視窗截圖與離線重播結果，並確認關窗後 Rattle 程序正常退出。

請安裝 `wtype` 以模擬鍵盤輸入。測試涵蓋 Tab 與 Shift+Tab 切換焦點、Enter 與空白鍵啟動按鈕、按 Escape 或視窗失焦時清除焦點，以及調整視窗大小後的排版與點擊範圍。

[虛擬清單範例](../README.md#virtual-list-demo) 使用 `--demo-rows=10000` 在記憶體建立一萬筆測試任務。可用滾輪、Page Up、Page Down、Home 或 End 捲動。只排版可見的儲存格，焦點依任務 ID 追蹤，捲出畫面後仍會保留。關窗後不儲存變更。

將軟體繪圖視窗縮至 320 × 420，即可查看[響應式清單與元件狀態](../README.md#responsive-rows-and-control-states)。清單寬度不足 480 個邏輯像素時，動作按鈕會移到任務下方。滑鼠移入或按下時，按鈕和核取方塊會變色。篩選後的首筆不能上移，末筆不能下移。停用的按鈕會變淡，仍可用 Tab 聚焦。輸入有誤的欄位會顯示紅框。

在軟體繪圖視窗加上 `--theme=dark` 即可用深色啟動，也可以在編輯時按 F6 切換[淺色與深色主題](../README.md#light-and-dark-themes)。切換時會保留選取範圍、輸入法組字、復原紀錄和捲動位置。套件中明確指定的色彩優先。每個新視窗預設使用淺色。

在 Mirror 與 TSX 工作清單試用[文字輸入與即時搜尋](../README.md#text-input-and-live-search)。單行欄位最多可輸入 512 個 UTF-8 位元組。拖曳或按住 Shift 搭配左右鍵選取文字，Ctrl+A/C/X/V 分別可全選、複製、剪下及貼上。確認組字後才會同步其他欄位或篩選任務。私有 Wayland 測試使用測試輸入法與 `wl-clipboard`。

只有一個 `push` 按鈕使用草稿時，在 **New task** 按 Enter 即可提交。組字期間由輸入法處理 Enter。草稿全是空白或清單已滿時，視窗會顯示提示並保留草稿。Ctrl+Z 可復原文字編輯，Ctrl+Y 或 Ctrl+Shift+Z 可重做。每個綁定值保留最近 100 次編輯，成功提交或按下清除按鈕後重設。復原文字不會移除已新增的任務。

每次推送和提出 PR 時，[GitHub Actions](../.github/workflows/headless.yml) 會分開執行原始碼檢查與完整的無視窗回歸測試。回歸工作先核對[預覽版工具鏈](https://github.com/RattleNative/rattle-native/releases/tag/ci-rattle-3237c1496bb7-1)的 SHA-256，再解壓縮並執行上述測試、需要編譯器的 Rust 測試及 TSX 整合測試。效能量測仍由手動執行。Bazel 可重用推送至 `main` 並通過測試的建置產物。PR 只能讀取快取。即使命中快取，仍會執行全部測試。

完整流程印出的第一個目錄中有 `results.txt`，記錄各階段的輸出路徑。`Retry evidence` 指向的目錄內有五份分開的 `recovery.csv`，成功後會產生 `regression.json`，涵蓋 30 個復原案例與三種對照。若要量測效能，請在主機空閒時另外執行上方的個別指令，例如 `./tests/conformance/paged.sh --adaptive-retention-check`。

依[建置說明](../README.md#quick-start)與 [POC 說明](../poc/pure-rattle/docs/zh-tw.md)準備 x86-64 Linux、Node.js 相依套件、Python 3 及離線 Cargo 快取。從根目錄執行 `./tests/conformance/run.sh --window`，省略 `--window` 可只跑無視窗測試。將第一個輸出目錄設為 `run`，可用 `./tests/conformance/window.sh "$run"` 重播，或自行開窗。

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

各來源只編譯一次。兩端用同一份資料核對 Studio tally、變體和 Board 的鍵、父節點、文字、按鈕與狀態。各端分別比較局部更新與整張重繪，字型尺寸和間距可不同。視窗初始為 600 × 420、縮放 1，超出版面、缺字或含 NUL 時停止。輸出保留版本、摘要、JSON、截圖和連結紀錄。

SDL 借用 Cairo 像素，使用其列距與目前的像素高度，先釋放借用表面再釋放影像。文字傳入 UTF-8 位元組長度，字型、版面和繪圖上下文在繪製後釋放。編譯器內含以 Rust 建置的 AnTT。Bazel 檢查無視窗程式契約，視窗獨立連結使用 `--unproved`，有限測試無法證明全面等價。

視窗測試另需安裝 `wtype` 與 `wl-clipboard`。Tab 與 Shift+Tab 依節點順序循環移動焦點，Enter 或空白鍵啟動按鈕，Escape 清除焦點。按鈕換欄後焦點仍跟著鍵移動。視窗要求至少 380 × 420，縮放 1 下測試了 400 × 420、600 × 420 和 800 × 520。調整大小會重建像素緩衝區和點擊區域。

## 編輯與捲動

Mirror 的兩個欄位共用同一個值。組字時只有目前欄位顯示帶底線的預編輯文字，確認後才同步更新。Escape 可取消組字。左右鍵、Home、End、Backspace 與 Delete 依 Pango 判定的游標邊界操作。單行限 512 個 UTF-8 位元組，輸入控制字元或超過限制時保留原值。

閱讀紀錄表單可用滾輪和 Page Up/Down 捲動。Tab 會將焦點移入可見範圍。視窗預設不記錄欄位內容，僅對測試資料使用 `--trace-fields`。隔離的 Wayland 測試透過 SDL 驗證組字、取消與提交，未測試特定輸入法的候選字詞庫。目前不支援多行編輯與持久化。

按一下可定位游標，拖曳可選取文字。按住 Shift 再按一下，或搭配左右鍵、Home、End，可延伸選取範圍。Ctrl+A 全選，Ctrl+C 複製，Ctrl+X 剪下，Ctrl+V 貼上。剪下時會先確認複製成功。剪貼簿為空、含換行或貼上後超過上限時，保留原文與選取範圍。組字期間會暫停剪貼簿快捷鍵，取消組字後恢復選取。測試僅使用隔離的 Wayland 剪貼簿。

| 選擇器 | 支援的屬性 |
| --- | --- |
| canvas, marker | bg |
| title | color, weight, size |
| text, value, button | bg, color, weight, size, radius |
| row | gap |
| column | padding, gap, bg, radius |
