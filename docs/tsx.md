# Rattle Native TSX 與 Tailwind POC

[English (US)](en-us/tsx.md) · [Español](es/tsx.md) · [日本語](ja/tsx.md) · [한국어](ko/tsx.md) · [简体中文](zh-cn/tsx.md) · [繁體中文](zh-tw/tsx.md)

用 TypeScript 編輯 UI，將靜態 TSX 轉譯成Rattle Native 的 DSL。兩種來源共用 Rattle 編譯器、樹狀更新檢查與 [Rust 原生執行期](../README.md#native-desktop-runtime)。

![使用 tsrs 編譯的 Tailwind 記分板，比分 3 比 2](tailwind.png)

## 試跑

在專案根目錄執行。建置與開窗仍需 [Rattle Native 工具鏈](../README.md#quick-start)。TSX 前端另外使用 Node.js 與 npm，本機測試環境為 Linux x86-64、Node.js 26.13.1。

```sh
npm ci
./rattle-native run examples/tailwind.tsx
./rattle-native transpile examples/tailwind.tsx
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

`transpile` 將可讀的 DSL 寫到標準輸出。要保留中間檔可加上 `> out/tailwind.rsh`。直接對 TSX 使用 `build`、`run`、`inspect` 時，轉譯結果經標準輸入交給 `rtnc`，只有完整編譯成功才替換 `.tsx.rshb`。執行編譯檔時不需要 Node、React、瀏覽器或 CSS 引擎。

## 試用熱重載

1. 執行 `./rattle-native dev examples/tailwind.tsx`，按左隊兩次、右隊一次，比分為 2 比 1。
2. 把 `bg-violet-100` 改成 `bg-amber-100`，存檔後左隊換色。也可以在 [theme.css](../tsx/theme.css) 修改 `--color-court`，觀察兩隊按鈕的底色。
3. 把 `left.add(1)` 改成 `left.add("bad")`，存檔後視窗底部會出現型別錯誤。再按一次左隊，舊版仍能加到 3 比 1。
4. 修正為 `left.add(2)` 並存檔。錯誤消失後再按一次，比分會變為 5 比 1。試完可還原範例。

目前監看 TSX 入口、直接與間接匯入的元件、`tsx/theme.css`、`tsx/rsh.d.ts`、`tsx/commands.d.ts` 與 `tsconfig.json`。每隔約 16 ms 比對檔案內容，變更穩定一輪後才編譯。如果編譯期間又有修改，就丟棄過期結果。

`dev` 為每個 TSX 視窗保留一個 [Node 編譯程序](../tsx/cli.mjs)。[型別檢查器](../tsx/frontend.mjs) 使用上一輪的 snapshot 和檔案變更清單更新程式，移除相依檔、模組解析失敗或變更 `tsconfig.json` 時會重新建立檢查器。Tailwind 主題內容不變時沿用現有設計系統。每輪仍會完整轉譯 TSX、啟動一次 `rtnc`，直接把完整 bundle 交給原視窗。修改轉譯器或編譯器本身後，請重開 `dev`。詳見[狀態保留規則](../README.md#hot-reload)。

## 選擇型別檢查器

[前端](../tsx/frontend.mjs) 使用 [Microsoft TypeScript 7.1 的同步 API 和 AST](https://devblogs.microsoft.com/typescript/announcing-typescript-7-1/) 或 [tsrs 的相容 API](https://github.com/oxc-project/tsrs/blob/main/docs/NODE_API.md)。環境變數 `RTN_TS_ENGINE` 可選 `tsgo`（預設）或 `tsrs`。鎖定的版本分別是 typescript 7.1.2 和 tsrs 7.1.0。兩者都經 Node 呼叫原生編譯器。選擇 tsrs 仍需 Node 執行轉譯與 Tailwind 樣式轉換。[Cloudflare 的介紹](https://blog.cloudflare.com/typescript-rust-port/) 說明 Rust 移植的背景。

編輯器的型別與補全由 [rsh.d.ts](../tsx/rsh.d.ts)、[commands.d.ts](../tsx/commands.d.ts) 和 [tsconfig.json](../tsconfig.json) 提供。`examples/` 及子目錄中的 TSX 檔都會納入型別檢查。從 `"@rattlenative/core"` 匯入的是編譯器提供的語法，無需安裝同名 npm 套件。

## 寫法

```tsx
import { App, Button, Value, signal } from "@rattlenative/core";

const points = signal(0);

export default (
  <App title="Points" className="bg-slate-900 rounded-3xl p-6 gap-4">
    <Value className="text-5xl font-bold text-white" value={points.value} />
    <Button key="add" className="bg-teal-200 hover:bg-teal-300 text-slate-950 rounded-lg p-3"
      onClick={() => points.add(1)}>Add point</Button>
  </App>
);
```

| 範例 | 可驗證的能力 |
| --- | --- |
| [tailwind.tsx](../examples/tailwind.tsx) | 同一個元件的兩個實例、不同配色、自訂色、hover |
| [score-theme.tsx](../examples/score-theme.tsx) | 巢狀函式元件、具型別的 Props、事件轉傳、token 和 theme |
| [mirror.tsx](../examples/mirror.tsx) | 兩個 Input 共用字串 signal，編輯和清空都會同步 |
| [focus.tsx](../examples/focus.tsx) | computed 相依鏈、整數除法、餘數、文字插值和 effect |
| [todo.tsx](../examples/todo.tsx) | 搜尋、勾選、重排、刪除、統計與存檔 |
| [queue.tsx](../examples/queue.tsx) | 不帶搜尋條件的閱讀清單、巢狀欄位與固定 ID |
| [checklist.tsx](../examples/checklist.tsx) | 透過元件傳遞清單、搜尋條件與新增動作，搭配 Tailwind 樣式 |
| [flow.tsx](../examples/flow.tsx) | 三個不同長度的畫面與具名跳轉 |
| [board.tsx](../examples/board.tsx) | 卡片跨欄移動，保留 key 並切換按鈕動作 |
| [release.tsx](../examples/release.tsx) | 共用側邊欄、設定表單與可存檔的清單 |
| [slug.tsx](../examples/slug.tsx) | 呼叫 Rust 命令、顯示工作狀態與編輯回傳結果 |
| [catalog.tsx](../examples/catalog.tsx) | Rust 結構產生 TSX 命令型別，一次更新搜尋結果與摘要 |
| [library.tsx](../examples/library.tsx) | 用 `Vec<Book>` 傳遞書目，依 ID 保留已讀狀態，按書名或頁數排序 |
| [reading-list.tsx](../examples/reading-list.tsx) | 將列 ID 交給 Rust，單筆加星、修改書名和刪除 |
| [books.tsx](../examples/books.tsx) | 新增、編輯、刪除書籍，用 SQLite 保存書目、順序與已讀狀態 |
| [planner.tsx](../examples/planner.tsx) | 跨集合交易、關聯查詢、搜尋、排序和任務儀表板 |
| [reading-stats.tsx](../examples/reading-stats.tsx) | 依作者分組，計算符合搜尋條件的已讀本數和剩餘頁數 |
| [charts.tsx](../examples/charts.tsx) | 進度條、每日折線圖與按科目加總的長條圖 |
| [ui.tsx](../examples/ui.tsx) | 使用 `@rattlenative/ui` 卡片、徽章、輸入框、按鈕、獨立核取方塊與進度條 |
| [menus.tsx](../examples/menus.tsx) | 使用固定數值的選項與各自綁定動作的下拉選單 |
| [table.tsx](../examples/table.tsx) | 固定表頭、欄位排序、依 ID 選取與虛擬捲動 |
| [picker.tsx](../examples/picker.tsx) | 模糊搜尋 SQLite 書籍，依穩定 ID 選取或切換收藏 |
| [search.tsx](../examples/search.tsx) | 即時篩選專案、用 Ctrl+K 搜尋並執行指令 |
| [layers.tsx](../examples/layers.tsx) | 在對話框裡選擇時長、增加次數並逐層關閉選單 |
| [dialog.tsx](../examples/dialog.tsx) | 在對話框中編輯名稱、切換選項、執行動作並還原焦點 |
| [overlays.tsx](../examples/overlays.tsx) | 確認對話框、說明浮窗、單選選單、按鈕提示與鍵盤導覽 |

元件使用單一 return 與具名解構參數，型別在參數上直接宣告。支援 `string`、`number`、`Action`、`NumberSignal`、`StringSignal` 與 `ListSignal`。函式元件實例需要穩定的 `key`。每個按鈕可執行一次 `add`、`set`、`clear`、`push`、`invoke`、`request`、`requestInsert` 或畫面切換，也可以轉傳事件。清單列另有專屬動作。每個 computed 限一個二元算式，沿用 Rattle Native 的 i64 檢查與朝零截斷除法。

目前支援靜態 TSX 子集。前端不執行 TSX 檔中的程式。即使通過 TypeScript 型別檢查，任意函式、動態條件、迴圈、React Hooks、DOM 和外部元件仍無法轉譯。部分 Rattle 行號會對應回 TSX 位置。AnTT 的既有證明範圍維持不變，前端的語意等價性由範例測試檢查。

## 使用 @rattlenative/ui

執行 [發佈檢查範例](../examples/ui.tsx)，按 Tab 移到 **Review the release notes**，再按空白鍵。兩個項目都勾選後，徽章會顯示 `2 of 2`，進度條會填滿。範例只在記憶體內記錄審查次數。

```sh
./rattle-native dev examples/ui.tsx
./rattle-native inspect examples/ui.tsx @notes @approve @name=Beta @reset
```

![發佈檢查畫面，兩個項目中已完成一個](ui.png)

```tsx
import { App, signal } from "@rattlenative/core";
import { Button, Card, CardTitle, Checkbox, Progress } from "@rattlenative/ui";

const done = signal(0);

export default (
  <App title="Review">
    <Card>
      <CardTitle>發佈檢查</CardTitle>
      <Checkbox key="notes" bind={done}>已審閱發佈說明</Checkbox>
      <Progress value={done.value} max={1} />
      <Button key="reset" variant="outline" size="sm" onClick={() => done.set(0)}>重設</Button>
    </Card>
  </App>
);
```

- `@rattlenative/ui` 由 [tsconfig.json](../tsconfig.json) 對應到可直接編輯的 [tsx/ui.tsx](../tsx/ui.tsx)。`Card`、`CardTitle`、`CardDescription` 和 `Badge` 會編譯成既有的容器和文字節點。`Input` 綁定 `StringSignal`。
- `Button` 和 `Badge` 支援 `default`、`secondary`、`outline`、`destructive` 四種 `variant`。`Button` 另支援 `sm`、`default`、`lg` 三種 `size`。編譯器依序合併 `base`、`variant`、`size` 和實例的 `className`。後一層可覆寫前一層的屬性，同一層內的衝突會報錯。
- 獨立的 `Checkbox` 需要靜態標籤和可寫的 `NumberSignal`。零表示未勾選，其餘值表示已勾選。點選、按空白鍵或 Enter 會寫入 0 或 1。請用 `bind={done}` 傳入訊號本身。清單樣板仍使用從 `@rattlenative/core` 匯入的 `Checkbox`，由該列管理完成狀態。
- 修改 [theme.css](../tsx/theme.css) 的色彩變數即可調整主題。也可在本機元件檔匯出 `styled` 常數，自訂元件名稱、樣式與選項。詳見 [README 範例](../README.md#styled-controls-with-rattlenativeui)。這些宣告在建置時解析，尚未支援動態選擇樣式或原生螢幕閱讀器。

## 原生浮層與鍵盤導覽

執行 [Build queue](../examples/overlays.tsx)，打開 **Beta** 選單，按下方向鍵移到 **Stable**。原選項旁的勾號會留在 Beta，按 Enter 才會更新。開啟 **Clear queue** 後先按 Escape 取消，再試一次並按 Tab、Enter 確認。範例只會修改記憶體內的計數器。

```sh
./rattle-native dev examples/overlays.tsx
./rattle-native inspect examples/overlays.tsx @channel focus:2 accept @info dismiss @add @reset focus:1 accept
```

| 選單移動焦點，尚未寫入 | 對話框預設聚焦取消 |
| --- | --- |
| ![選單仍勾選 Beta](overlay-select.png) | ![清空佇列前的確認對話框](overlay-dialog.png) |

從 `@rattlenative/ui` 匯入以下元件。若要自行設計觸發按鈕，也可以從 `@rattlenative/core` 匯入對應的原生元件。

- `Dialog` 接受 `trigger`、`title`、`description`、`onConfirm`。可用 `cancel` 和 `confirm` 自訂按鈕文字。Tab 和 Shift+Tab 只在兩個按鈕之間循環，確認後才執行動作。
- `Select` 的 `bind` 綁定可寫的數字訊號，`options` 接受 1 到 32 個字串常值。索引從 0 開始，越界時顯示「Choose…」。方向鍵、Home、End 或滾輪移動焦點，Enter、空白鍵或點選選項才會寫入。
- `Popover` 用 `trigger` 開啟帶有 `title`、`description` 的說明浮窗。按 Tab 或 Shift+Tab 會關閉浮窗或選單，並移到下一個或上一個控制項。
- `Tooltip` 的 `trigger` 是按鈕文字，滑鼠移入或鍵盤聚焦時會顯示 `content`，啟動按鈕則執行 `onClick`。

主畫面或組合式對話框上一次只能開啟一個選單。Escape 或點擊外部只會關閉最上層，點擊不會穿透到背景控制項。成功熱重載會關閉浮層，編譯失敗則保留原狀。無視窗測試可使用 `focus:索引`、`accept`、`dismiss`，對話框的索引 0 和 1 分別代表取消與確認。

用 `theme` 的 `popup`、`option`、`tooltip` 分別設定浮層、聚焦選項、提示文字的 `bg` 和 `color`。`popup` 也支援 `border`。目前文字與選項須為靜態常值，不能包含分隔符號 `|`。過長內容可能截斷。需要放入表單時，可以使用下方的組合式對話框。目前尚未支援螢幕閱讀器語意。

## 組合式選擇器與動作選單

執行 [Focus planner](../examples/menus.tsx)，選取 **45 minutes**，再開啟 **Manage sessions**，選擇 **Add two sessions**。畫面會從 2 次共 50 分鐘，更新為 4 次共 180 分鐘。範例資料只保留在記憶體內。

```sh
./rattle-native dev examples/menus.tsx
./rattle-native inspect examples/menus.tsx @duration focus:2 accept @actions focus:1 accept
```

| 選取值仍為 25，焦點移到 45 | 確認後才會增加兩次 |
| --- | --- |
| ![選擇專注時間](menus-select.png) | ![管理專注次數](menus-actions.png) |

從 `@rattlenative/ui` 匯入元件。外層依序放一個觸發按鈕和一個內容區。觸發按鈕可用 Tailwind `className` 改變樣式，`key` 可放在外層或觸發按鈕上。

- `SelectTrigger` 內可放 `SelectValue` 設定 `placeholder`。`SelectContent` 內每個 `SelectItem` 都必須指定不重複的整數常值，例如 `<SelectItem value={45}>45 分鐘</SelectItem>`。選取後會把 45 寫入 `bind` 的數字訊號。調整排列順序不影響選值。沒有對應選項時會顯示提示文字，保留原值。舊版 `options` 寫法仍使用從 0 開始的索引。
- `DropdownMenuTrigger` 顯示靜態文字。`DropdownMenuContent` 內的 `DropdownMenuItem` 可用 `onSelect` 或 `onClick` 綁定動作。項目支援用 `className` 或 `theme.menuitem` 設定文字色彩。`DropdownMenuSeparator` 只能放在兩個動作之間，不會佔用焦點或索引。
- 方向鍵、Home、End 和滾輪只移動焦點。Enter、空白鍵或滑鼠點擊才會確認。按 Escape 或點擊外部可取消，Tab 和 Shift+Tab 會關閉選單並移到下一個或上一個控制項。`inspect` 的 `focus:N` 一律採用從 0 開始的列索引。
- 兩者均接受 1 到 32 個靜態項目。選擇器的文字與提示不可包含 `|`，產生的每行 DSL 上限為 512 位元組。選擇器佔一個節點，動作選單的觸發按鈕和各動作分別佔一個節點。兩者都能放在組合式對話框內，目前不支援子選單。

## 組合式對話框

執行 [Workspace 範例](../examples/dialog.tsx)，開啟 **Preferences**。輸入名稱、切換勾選框，再按 **Preview**。主畫面會更新名稱和預覽次數。範例只修改記憶體內的訊號，不會寄信或寫入設定檔。

```sh
./rattle-native dev examples/dialog.tsx
./rattle-native inspect examples/dialog.tsx @settings @name=Studio @notify @preview
```

![開啟工作區偏好設定，焦點在名稱輸入框](dialog.png)

```tsx
<Dialog key="settings">
  <DialogTrigger>偏好設定</DialogTrigger>
  <DialogContent>
    <DialogTitle>工作區設定</DialogTitle>
    <DialogDescription>名稱會立即更新。</DialogDescription>
    <Input key="name" bind={workspace} />
    <Button key="clear" onClick={() => workspace.clear()}>清除</Button>
    <DialogClose key="close">關閉</DialogClose>
    <DialogClose key="preview" variant="primary" onClick={() => previews.add(1)}>預覽</DialogClose>
  </DialogContent>
</Dialog>
```

- 從 `@rattlenative/ui` 匯入元件。`Dialog` 下依序放一個 `DialogTrigger` 和一個 `DialogContent`。觸發按鈕使用靜態文字，`key` 可放在外層或觸發按鈕上，擇一即可。觸發按鈕的樣式優先於外層。
- 開啟後會聚焦第一個控制項。Tab 和 Shift+Tab 在框內循環，內容超出視窗時可獨立捲動。關閉後若觸發按鈕仍在畫面上，焦點會回到該按鈕。
- **雙向綁定會立即寫入訊號**。按 Escape、點擊外部、執行 `dismiss` 或按一般的 `DialogClose` 都會保留編輯結果。需要取消編輯時，請使用獨立的草稿訊號。
- 一般 `Button` 可以清空欄位並保持對話框開啟。帶有 `onClick` 的 `DialogClose` 在動作成功送出後關閉，送出失敗則留在原處。非同步 Rust 指令以成功送出為準，不等待回覆。切換畫面也會關閉對話框。
- `DialogContent` 使用原生直向排版，可放入列、欄、文字、表單控制項和自訂元件。也可放入 `Select`、`DropdownMenu`、`Combobox` 和 `Command`。目前不能放入清單、另一個對話框、`Popover` 或 `Tooltip`。隱藏內容仍計入每個畫面 64 個節點的上限。

## 在對話框內使用選單

執行 [Focus planner 對話框範例](../examples/layers.tsx)，開啟 **Edit schedule**，選擇 **45 minutes**，再從 **Sessions** 選取 **Add two sessions**。對話框會顯示 4 次共 180 分鐘。按 **Done** 回到主畫面。

```sh
./rattle-native dev examples/layers.tsx
./rattle-native inspect examples/layers.tsx @plan @duration focus:2 accept @actions focus:1 accept @done
./rattle-native inspect examples/layers.tsx @plan @duration focus:2 dismiss dismiss
```

| 在對話框內選擇時長 | 選擇增加次數的動作 |
| --- | --- |
| ![在設定對話框上開啟時長選擇器](layers-select.png) | ![在設定對話框上開啟動作選單](layers-actions.png) |

- 選單開啟時會接收鍵盤、滑鼠與滾輪事件。按 Escape 或點擊外部只關閉選單，底下的按鈕不會收到同一次點擊。再按 Escape 才會關閉對話框。
- 按 Tab 或 Shift+Tab 會關閉選單，並在對話框內移動焦點。確認選項或執行訊號操作後，焦點回到選單的觸發按鈕。切換畫面會關閉兩層。
- 無視窗測試中，`dismiss` 每次只關閉一層。Rust 的 `dismiss_overlay()` 行為相同，`dismiss_dialog()` 則會連同所屬選單一起關閉。動作送出失敗時，桌面端會關閉選單並在對話框中顯示錯誤。
- 編譯器會檢查各畫面展開後的元件結構。在對話框內使用選單至少需要 RSH20。舊版 bundle 保留原本的巢狀限制。

## 搜尋式選擇器與指令面板

執行 [Project desk](../examples/search.tsx)，點選 **Design system**，輸入 `design`，按下方向鍵 ↓ 和 Enter 選取 **Mobile design**。接著按 **Ctrl+K**，輸入 `two add` 並按 Enter，佇列會從 3 筆變成 5 筆。

```sh
./rattle-native dev examples/search.tsx
./rattle-native inspect examples/search.tsx @project search:design focus:1 accept @palette 'search:two add' accept
```

| 搜尋專案，勾號保留原選值 | 搜尋指令，確認後才執行 |
| --- | --- |
| ![搜尋 design，反白 Mobile design](search-combo.png) | ![指令面板反白 Add two tasks](search-command.png) |

- 從 `@rattlenative/ui` 匯入元件。[完整 TSX 寫法](../README.md#command-palette-and-searchable-combobox) 使用 `ComboboxItem value={40}` 寫入固定整數，`CommandItem onSelect={...}` 則執行動作。兩者都可以放在 `DialogContent` 內。
- 在各自的 `Content` 內，依序放入選用的 `Input`、`Empty` 和 1 至 32 個靜態項目。搜尋會把文字轉為小寫，再依空白拆成關鍵字。每個關鍵字都必須出現在同一個標籤中，順序不限。輸入法組字期間會保留原本的搜尋結果。
- ↑ 和 ↓ 移動焦點，Enter 或點擊確認。空白鍵輸入空格，左右鍵與 Home、End 移動游標。無符合項目時 Enter 不會執行任何動作。Escape 或點擊外部會關閉搜尋並清除查詢。
- Ctrl+K 開啟目前畫面或對話框內的第一個指令面板。關閉時，若原控制項仍在畫面上，焦點會回到原處。Tab 和 Shift+Tab 在指令面板內循環，在選擇器中則會移到相鄰的控制項。
- `inspect` 的 `search:文字` 會取代查詢，`focus:N` 使用篩選後從 0 開始的索引。`results` 列出對應的原始索引。搜尋不會寫入訊號。
- 這兩種控制項使用 RSH21。搜尋文字限單行 UTF-8，最多 512 位元組。`Combobox` 的所有選項共用一行 DSL，也受 512 位元組上限限制。`Command` 的每個動作各佔一個畫面節點。

## 用集合與關聯查詢搜尋資料

執行 [Reading desk](../examples/picker.tsx)，點 **Load sample library**。在 **Choose a book** 輸入 `rcli` 並按 Enter，會選到 ID 105 的 **Building a Rust CLI**。再按 **Ctrl+K**，輸入 `rcli` 並按 Enter，書名旁的 ☆ 會變成 ★。重開程式後，SQLite 會保留收藏狀態，選取訊號會從 0 開始。再次載入範例會重設這八本書。

```sh
./rattle-native dev examples/picker.tsx --data-dir out/reading-desk
./rattle-native inspect examples/picker.tsx @load @book search:rcli accept @star search:rcli accept
```

| 選取書名 | 對指定書籍執行指令 |
| --- | --- |
| ![輸入 rst 模糊搜尋書名](picker-combo.png) | ![在不同排序下搜尋相同書名](picker-command.png) |

[TSX 用法](../README.md#collection-backed-comboboxes-and-commands)可直接使用 `collection()` 或具名 `query()`。如要使用 [planner.tsx](../examples/planner.tsx) 的關聯查詢，可在 `App` 中加入下列元件，並在頂層宣告 `const selected = signal(0)`。

```tsx
<Combobox items={queue} labelKey="projectName" detailKey="title"
  filter={search} orderBy="projectName" direction={order} bind={selected} />
<Command items={queue} labelKey="projectName" detailKey="title" trigger="修改任務名稱"
  onSelect={task => requestRow("retitle", task.id, { title }, status)} />
```

- `filter`、`orderBy`、`direction` 與 `List` 共用查詢規則。彈窗只搜尋 `labelKey`，可用 `detailKey` 顯示第二個欄位來區分同名資料。
- 搜尋會將文字轉為小寫，每個關鍵字中的字元必須依序出現，中間可以跳字。多個關鍵字的順序不限。連續命中優先，再考慮是否從開頭命中及跳過的字元數，同分保留查詢順序。
- `Combobox` 把來源資料的正整數 ID 寫入數字訊號。選取的資料被過濾或刪除時，顯示提示文字並保留訊號值。`Command` 的 `onSelect` 接受一個 `requestRow` 運算式，Rust 端收到原始資料列。
- 用方向鍵、滾輪或 Page Up、Page Down 移動焦點。資料更新時會追蹤反白列的 ID，該筆資料離開結果集就會關閉彈窗。`inspect` 印出目前反白的 ID，Rust 可用 `popup_row_id(index)` 取得結果對應的 ID。
- 每個 RSH22 `N O pick` 佔一個畫面節點，原生視窗只排版和繪製可見的結果，最多七列。非空白查詢會掃描記憶體中的資料並排序，搜尋文字上限為 512 位元組。集合預設上限為 128 筆，可用 `RTN_LIST_LIMIT=10000` 提高到一萬筆。

## DataTable 資料表格

執行 [Library catalog](../examples/table.tsx)，點 **Load sample**，再點 **Pages**。最短的書有 96 頁。選一列後按 End，會移到最後一本書，ID 為 104。重開程式時 SQLite 會還原書籍，排序與選取則使用 TSX 宣告的初始值。

```sh
./rattle-native dev examples/table.tsx --data-dir out/library-catalog
./rattle-native inspect examples/table.tsx @load @catalog:sort:pages @catalog:select:104
```

![依頁數排序並選取 ID 103](table-sorted.png)

從 `@rattlenative/core` 或 `@rattlenative/ui` 匯入 `DataTable`。可以直接傳入具型別的集合，也能使用具名查詢的關聯欄位。例如在 [planner.tsx](../examples/planner.tsx) 的頂層宣告 `const selected = signal(0)`，再把下列元件放入 `App`。

```tsx
<DataTable key="grid" items={queue} bind={selected} filter={search}
  visibleRows={6} orderBy="projectName" columns={[
    { key: "title", header: "任務", weight: 4 },
    { key: "projectName", header: "專案", weight: 2 },
    { key: "tagLabel", header: "標籤", weight: 2 },
  ]} />
```

- `columns` 直接列出 1 至 16 個不重複的欄位。標題使用不含 `|` 的靜態文字。`weight` 設定相對欄寬，範圍為 1 至 100，預設為 1。數字欄靠右對齊，依數值排序。
- `orderBy` 必須是表格中顯示的欄位。`direction` 可用 `"asc"` 或 `"desc"`。點表頭依序切換升冪、降冪和原始順序。同值資料保留來源順序。共用集合的表格各自維護排序和捲動位置。
- 點選資料列會將來源 ID 寫入 `bind` 的數字訊號。篩選或刪除讓該列消失時會保留訊號值。該 ID 再度出現在結果中時會恢復反白。
- Tab 依序移到各欄表頭與表格內的一列。左右鍵切換表頭，Enter 或空白鍵啟用目前的表頭或資料列。上下鍵、Home、End、Page Up、Page Down 可移動選取。滾輪只捲動表格，不改變選取。
- `visibleRows` 可設為 1 至 32，預設為 8。表頭固定，原生視窗只排版可見列。預設模式會在記憶體中篩選與排序完整查詢結果。集合上限預設為 128 筆，設定 `RTN_LIST_LIMIT=10000` 可提高到一萬筆。
- 預設模式下，每張表格使用一個 RSH23 `N J` 節點，整行 DSL 最多 512 位元組。目前支援放在頁面內，對話框和列表範本內不支援。可從 `table` 主題設定 `accent`、`hover`，從 `option` 設定選取顏色。
- `inspect` 的 `@grid:sort:projectName` 會切換排序，`@grid:scroll:2` 向下捲動兩列，負數則向上捲動，`@grid:select:1` 依 ID 選取。

### SQLite 分頁查詢

[書籍瀏覽器](../examples/paged.tsx)使用 `paging="sqlite"`，由編譯器產生 `pagedTable` 和 RSH24 的 `N G` 節點。安裝 Python 3 後可任選一行執行。每次都會建立含十萬本書的獨立暫存資料庫，結束後自動刪除。

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

![按 End 後選取最後一本書，表格只載入八筆](paged.png)

- 使用 `persist` 或 `model` 儲存資料。分頁集合支援分頁表格與 `count`。清單、圖表和其他彙總運算請用預設的記憶體模式。其他程式寫入後，請重新開啟檢視器。
- SQLite 負責關聯查詢、子字串篩選、穩定排序與計數。每張表格最多載入 `visibleRows` 筆，不受 `RTN_LIST_LIMIT` 限制。搜尋、計數、缺少索引的排序或跳到很後面的頁面仍可能掃描大量資料。
- 命令列顯示 `page 99992..100000 of 100000 (8 resident)` 時，代表載入最後八筆。Rust 的 `ListView::len()` 回傳符合條件的總筆數，`resident_range()` 則是已載入的索引範圍，從零起算且不含終點。可用 `Runtime::table_id_at` 取得範圍外的 ID。詳見[共用資料庫範例](zh-tw/tsx.md)。

### 編輯儲存格

欄位預設唯讀。可在個別原始欄位加上 `editable: true`。ID 與關聯查詢帶入的欄位維持唯讀。文字限單行，UTF-8 編碼後最多 512 位元組。數字需為 64 位元有號整數。

執行 `./rattle-native demo-paging`，雙擊書名或頁數，也可將焦點移至資料列後按 F2。按 Enter 或點擊儲存格外側即可儲存。按 Tab 會先儲存，再移到同一列的下一個可編輯欄位。按 Esc 放棄目前的草稿。驗證失敗時可直接修正標紅的值，或按 Esc 取消。

以下指令會在暫存資料庫修改編號 1 的書，再搜尋新書名。應該只會找到一本書，頁數為 543。

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![編輯器保留輸入錯誤的頁數，方便修正](paged-edit.png)

Rust 可用 `Runtime::edit_table_cell(slot, id, field, text)` 編輯已載入的資料列。儲存會選取該 ID 並更新排序、篩選和筆數。資料列、FTS5 索引和新視窗都成功更新後才會發布結果。儲存採同步方式。若索引修復中，請等修復完成後再儲存。`inspect` 中明確指定的 `@catalog:edit:ID:FIELD=VALUE` 會寫入指定的資料庫。

### 批次貼上、復原與重做

書目範例用 `required: true` 拒絕空白書名，並以 `maxLength: 120` 將書名限制在 120 個 Unicode 碼位內。文字仍受 512 位元組的限制。頁數設定為 `min: 1` 和 `max: 5000`，包含上下限。

將焦點移至資料列後按 Ctrl+V，貼上以 Tab 分隔的資料。每行依序填入可編輯欄位，略過 ID 和作者。每行欄數必須相同，且整批資料都要落在已載入的範圍內。驗證失敗或資料庫寫入出錯時，整批都不會儲存。

離開文字編輯器後，按 Ctrl+Z 可復原整批儲存，按 Ctrl+Y 或 Ctrl+Shift+Z 可重做。執行期間會保留最近 32 次儲存紀錄，重新載入或結束後清空。儲存新變更會清除重做紀錄。以下 Bash 範例會貼上三列資料，再復原並重做。

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![第 2 筆的頁數不合法，先前儲存的資料都維持原值](paged-batch.png)

Rust 可透過 `Runtime::edit_table_cells(slot, &edits)` 傳入多筆 `(id, field, text)`，或呼叫 `Runtime::paste_table_cells(slot, id, text)` 貼上多列資料。兩者都會透過 `TableEditError` 回報驗證錯誤。`undo_table_edit()` 與 `redo_table_edit()` 依 ID 套用歷史紀錄，排序或篩選後仍可使用。寫入失敗時，歷史紀錄的位置不變。

執行 `./rattle-native bench-paging --edits`，比較十萬筆書目在啟用與停用 FTS5 時貼上、復原與重做的延遲。每種情境都使用 `out/` 下的獨立暫存資料庫。暖機 4 次後取樣 40 次，CSV 以毫秒列出中位數與第 95 百分位數，不含初始化與繪圖。在 Linux 上，RSS 是各批次之間取樣的整個程序常駐記憶體量，單位為 KiB。執行佇列百分比則估算等待 CPU 排程的時間占比。

### 邊輸入邊搜尋

執行 `./rattle-native demo-paging` 並輸入 `Rust`。琥珀色底線表示文字尚未套用。停打 120 毫秒後，背景工作執行緒會以唯讀方式查詢 SQLite。繼續輸入會取消前一次搜尋。表格與筆數會一起更新，查詢失敗時則保留原本的篩選條件與結果。

| 等待查詢 · 十萬本書 | 已套用 · 兩萬筆結果 |
| --- | --- |
| ![等待查詢 · 十萬本書](filter-pending.png) | ![已套用 · 兩萬筆結果](filter-applied.png) |

供主程式命令或清單新增操作讀取的輸入框仍採同步更新，`inspect`、排序與捲動也是同步執行。效能測試中的 `deferred_edit` 量測送出輸入所需時間，`longest_poll_per_search` 記錄每次搜尋中耗時最長的一次 `poll_filters` 呼叫。兩者都不代表等待結果的總時間。

自訂 Rust 事件迴圈可用 `Runtime::edit_deferred(slot, text)` 送出輸入，以 `input_text(name)` 顯示草稿。當 `filters_pending()` 為真時定期呼叫 `poll_filters()`，結果變更或發生錯誤時重繪。`text(name)` 回傳已套用的篩選條件。排序或選取改變後會依新狀態重查，熱重載成功後會捨棄草稿。`edit` 與 `set_text` 維持同步執行。

### 依查詢結果的位置選取

第一行會從範例書目篩出兩萬本書，依頁數排序，再依序選取最後一筆和第一筆。`@catalog:index:0` 會選取目前順序的第一筆結果。若要指定某本書，可在它符合篩選條件時使用 `@catalog:select:104` 指定 ID。

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

第二行量測搜尋、相鄰翻頁與交替按 Home、End 的執行時間。結果以微秒顯示中位數和第 95 百分位數，不含初始化與繪圖。相鄰翻頁會從目前載入的資料列接續查詢。跨越多頁時仍可能掃描大量資料。

Rust 可呼叫 `Runtime::select_table_index(slot, index)` 直接選取從零起算的結果，並取得穩定的 ID。索引超出範圍時會回傳錯誤並保留原本的選取。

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

索引與原始資料放在同一個資料庫，會額外佔用磁碟空間。重建之前，索引可能保留已刪文字的片段。手動執行 `index` 時，會在同一筆交易中處理所有含文字欄位的集合。背景修復期間會持有 SQLite 寫入鎖，並暫時使用額外的記憶體保留修改過的資料頁。搜尋會保留表格的排序方式，不會斷詞、轉換繁簡或移除重音。Rust 可呼叫 `Runtime::rebuild_search_indexes(bundle, root)` 建立索引，並以 `ListView::uses_fts5()` 查看目前結果是否使用索引。

若自行管理事件迴圈，開啟資料庫後可呼叫 `Runtime::start_search_rebuild()`。當 `search_rebuild_pending()` 為真時，每輪呼叫一次 `poll_search_rebuild()`。回傳的 `Ok(Some(rows))` 表示重建完成及處理的資料列數，後續查詢即可使用修復後的索引。

## 跨檔案元件

[checklist.tsx](../examples/checklist.tsx) 負責建立 signal、設定儲存與主題，並用 `export default` 匯出 `App`。它匯入 [Entry.tsx](../examples/checklist/Entry.tsx) 和 [Checklist.tsx](../examples/checklist/Checklist.tsx)，後者再匯入 [TaskRows.tsx](../examples/checklist/TaskRows.tsx)。

```tsx
import { Column, type ListSignal, type StringSignal } from "@rattlenative/core";
import { TaskRows as Rows } from "./TaskRows";

export function Checklist({ items, filter }: { items: ListSignal; filter: StringSignal }) {
  return (
    <Column>
      <Rows key="rows" items={items} filter={filter} />
    </Column>
  );
}
```

- 使用具名函式匯出元件，檔案內的私有元件請在使用前宣告。相對路徑支援 `./`、`../`，可省略 `.tsx`。不同模組的元件可以同名，在匯入處使用 `as` 區分。
- 編譯器依相依順序處理各檔案，共用元件只產生一次定義。元件實例的 `key` 決定事件路徑，例如 `@tasks.rows`。檔名和匯入別名不影響路徑。
- 每個應用程式含入口最多 64 個 TSX 檔，每檔最多 64 KiB。元件檔接受匯入、函式元件和匯出的 `styled` 常數。循環匯入、目錄匯入、重新匯出、預設匯入和第三方 JSX 套件目前不支援。
- 試跑 `./rattle-native dev examples/checklist.tsx`，新增一筆任務，把 `TaskRows.tsx` 的勾選框標籤改成 `#{task.id} {task.text}`。只存這個檔案即可看到編號和原本的任務。如果匯入的檔案尚未建立，補上檔案就會重試。移除最後一個匯入後便停止監看該檔案。

## 多畫面與導覽

在 [Release desk](../examples/release.tsx) 的 Settings 修改版本，按 Done 回到總覽，再進入 Checklist。兩頁都會顯示新的版本。新增任務並勾選，回到 Overview 就能看到完成數更新。

```sh
./rattle-native dev examples/release.tsx --data-dir out/release-demo
./rattle-native inspect examples/release.tsx @nav.settings '@version=Rattle Native 0.2.0' @done \
  @open '@draft=Run smoke tests' @add @rows:toggle:1 @back
```

第一行將任務存到獨立的 `release-desk` 命名空間。版本、負責人、目標平台、草稿和搜尋條件在切換時保留，關閉後重設。第二行只用記憶體，最後會回到畫面 0，顯示一筆已完成。

```tsx
import { App, Button, Screen, Text, navigate, nextScreen } from "@rattlenative/core";

export default (
  <App title="Review">
    <Screen name="draft">
      <Text>Draft ready</Text>
      <Button onClick={nextScreen}>Review</Button>
    </Screen>
    <Screen name="review">
      <Text>Review changes</Text>
      <Button onClick={() => navigate("draft")}>Edit</Button>
    </Screen>
  </App>
);
```

- 在入口的 `App` 或共用的 `Row`、`Column` 內宣告 `Screen`。畫面以外的節點會一直顯示。`Screen` 只做分組，不產生排版節點，也不接受 `key`、`className` 或巢狀畫面。把樣式和 key 寫在子節點上。
- 畫面名稱可用英文字母、數字、底線和連字號，依首次出現順序從 0 編號，最多 128 個。不同區塊可以使用同一名稱同步切換，例如 [board.tsx](../examples/board.tsx) 的兩欄和底部統計。相同 key 的節點共用樣式，且必須維持相同型別。
- `navigate("draft")` 的目的地必須是字串常值，轉譯時會檢查名稱。`nextScreen` 和 `previousScreen` 依宣告順序移動，在首尾停止。若要讓獨立元件切換畫面，請從入口傳入 `Action`，例如 [Sidebar.tsx](../examples/release/Sidebar.tsx)。
- `./rattle-native transpile examples/flow.tsx` 可以看到產生的 `states` 與 `at`。熱重載按畫面編號保留位置，若改動宣告順序，可能會停在另一頁。畫面轉換沿用 [Rattle 的樹狀更新與 Rust 載入檢查](../README.md#rsh2-tree-updates)。

## 清單與本機存檔

```sh
RTN_SAVE_MODE=background ./rattle-native dev examples/checklist.tsx --data-dir out/tsx-demo
./rattle-native inspect examples/todo.tsx '@draft=Read Rust' @add @tasks:toggle:1
```

![發行清單，四項工作已完成一項](checklist.png)

用 `const tasks = signal([])` 宣告空清單。把 `const draft = signal("")` 綁到輸入框，再用 `onClick={() => tasks.push(draft)}` 新增。傳入整個 signal 才能在新增成功後清空輸入框。若按鈕位於元件內，請像 [Entry](../examples/checklist/Entry.tsx) 一樣，從外層傳入 `Action`。搜尋欄可另外綁定 `const query = signal("")`。

```tsx
<List key="tasks" items={tasks} filter={query} className="gap-2">
  {task => (
    <Row>
      <Checkbox>{task.text}</Checkbox>
      <Button onClick={task.up}>↑</Button>
      <Button onClick={task.down}>↓</Button>
      <Button onClick={task.remove}>×</Button>
    </Row>
  )}
</List>
```

- `List` 接受一個單參數箭頭函式，直接回傳一棵靜態 JSX 樹。編譯器將它轉成[列樣板](../README.md#row-templates)。同一個執行期內的 `signal([])` 清單共用 ID 計數器。篩選和排序會保留項目 ID，捲動時只需為可見範圍附近的列排版。
- 樣板內可以組合 `Row`、`Column`、`Text`、`Checkbox` 和 `Button`。文字可以引用 `task.id`、`task.text`、`task.done`。勾選框的標籤至少需要一個欄位，點選即切換完成狀態。按鈕可用 `task.toggle`、`task.up`、`task.down` 或 `task.remove`。
- 列標籤只能讀取項目本身的欄位。具型別清單的 `requestRow` 可以另外綁定外層 signal。樣板不支援動態條件或 `.map()`。在 `List` 上設定 `key` 和 `className`，用 `theme({ item: { radius: 12 } })` 統一設定卡片樣式。樣板內的節點不接受 `key` 或 `className`。
- 省略 `filter` 會顯示全部項目。篩選後上移或下移會與相鄰的可見項目交換，隱藏項目留在原位。樣板外的 `{tasks.open}` 和 `{tasks.done}` 統計整份清單。
- 在頂層呼叫一次 `persist(tasks, "release-checklist")` 可保存一份清單。`dev` 和 `inspect` 預設只使用記憶體，指定 `--data-dir` 才會存檔。兩種語法的 Todo 範例使用相同的 `todo` 命名空間與 `tasks` 名稱，在同一資料目錄會共用存檔。詳見[本機儲存](../README.md#local-storage)與[大型清單](../README.md#large-lists-and-scrolling)。

## 從 TSX 呼叫 Rust

[Slug studio](../examples/slug.tsx) 把標題交給 Rust 的 [slugify](../src/commands.rs)，產生可編輯的網址片段。修改回傳欄位時，預覽會跟著變動。按 Enter 會送出標題，前提是畫面上只有一個 `invoke`、`request`、`requestInsert` 或 `push` 按鈕讀取該輸入。

```sh
./rattle-native dev examples/slug.tsx
./rattle-native inspect examples/slug.tsx '@title=My first post!' @actions.generate
./rattle-native build examples/slug.tsx
cargo run --locked --example host
```

```tsx
const title = signal("");
const slug = signal("");
const status = signal("Idle");

<Button onClick={() => invoke("slugify", title, slug, status)}>Generate</Button>
```

- 從 `"@rattlenative/core"` 匯入 `invoke`，使用固定命令名稱和三個不同的 `StringSignal`。把動作傳給元件時，使用 `Action` prop。字串限單行，最多 512 個 UTF-8 位元組。
- 點擊時會複製輸入，在背景執行 Rust 函式。狀態先變成 `Working…`，成功後執行期一次提交輸出與 `Ready`。命令失敗時顯示錯誤，保留上次的輸出。
- 每個 Runtime 同時接受一個工作。等待時可以切換畫面。修改任一綁定值，或熱重載後已找不到相同的命令與綁定時，舊結果會失效。若狀態仍為 `Working…`，收到舊結果時會變成 `Discarded`。丟棄回覆不會中止 Rust 函式或復原外部操作。
- `inspect` 會等工作結束才顯示結果。[獨立 Rust 範例](../examples/host.rs) 則模擬兩秒的查詢延遲。試試送出後修改標題，或輸入 `Admin` 觸發保留名稱錯誤。
- Rust 應用程式透過 `Runtime::register_host` 註冊可用的命令。使用 `rattle_native::desktop::show(ui, None)` 開啟原生視窗，或在自訂事件迴圈呼叫 `ui.poll_host()?`。詳見 [Rust API 和 RSH7 格式](../README.md#rust-host-commands)。

## 用 Rust 結構產生 TSX 命令型別

[Reading room](../examples/catalog.tsx) 搜尋 8 筆本機書目。預設關鍵字 `Rust` 會找到 5 筆，先顯示前 3 筆。按一次 **+** 再搜尋會顯示第 4 筆。把上限調成 0 再搜尋，可以看到錯誤訊息，原本的結果會保留。

```sh
./rattle-native bindings
./rattle-native dev examples/catalog.tsx
./rattle-native inspect examples/catalog.tsx @search '@query=Native' @search
```

[程式碼](../src/catalog.rs) 用 `rattle_native::bridge_record!` 宣告 `SearchInput` 和 `SearchResult`，再透過 `bridge.register("search", search)?` 註冊 Rust 函式。修改欄位或命令簽名後，執行 `./rattle-native bindings` 更新 [commands.d.ts](../tsx/commands.d.ts)，並重新啟動 `./rattle-native dev` 載入新編譯的 Rust 程式。單純修改 TSX 可沿用熱重載。

從 `"@rattlenative/core"` 匯入 `request`，用兩個物件分別指定輸入及輸出。欄位名稱和 signal 相同時可簡寫，例如 `summary`。名稱不同時以 Rust 欄位為鍵，例如 `titles: results` 將書名寫入 `results` 清單。

```tsx
const query = signal("Rust");
const limit = signal(3);
const total = signal(0);
const summary = signal("");
const results = signal([]);
const status = signal("Idle");

<Button onClick={() => request("search", { query, limit },
  { matches: total, summary, titles: results }, status)}>Search</Button>
```

- 每個結構可有 1 到 16 個欄位，支援 `String`、`i64`、`Vec<String>` 和下節的 `Vec<Book>`。輸入、輸出與狀態各自使用不同的 signal。模型內的集合可以同時當作一個輸入和一個輸出。數字輸入可以是 computed，輸出必須可寫入。
- `Vec<String>` 輸入會依原始順序傳入所有項目的文字，包含篩選時隱藏的項目。回傳的清單會整份取代舊資料，每列取得新 ID，初始狀態為未勾選。
- tsgo 與 tsrs 會檢查欄位與型別。Rust 在安裝命令和熱重載時再次核對。成功後，畫面一次更新摘要、筆數、清單和狀態。`request` 與 `invoke` 共用同一個背景工作名額和過期回覆處理規則。詳見 [Rust API 和 RSH8 格式](../README.md#typed-rust-commands)。

## 具型別的清單與穩定 ID

[Reading shelf](../examples/library.tsx) 使用 [Rust 本機書目](../src/catalog.rs)。按 **Title A–Z** 載入 8 本書，勾選第一本，再按 **Shortest first**。原本排第一的書會移到最後一列，仍維持已讀。輸入 `Nora` 會篩出兩本書，已讀與未讀數量仍統計整份清單。

```sh
./rattle-native dev examples/library.tsx
./rattle-native inspect examples/library.tsx @title @shelf:toggle:104 @pages '@filter=Nora'
```

用 `rattle_native::bridge_record!` 定義 `Book` 和帶有 `books: Vec<Book>` 的回傳結構。執行 `./rattle-native bindings` 後，即可從 `"@rattlenative/core"` 匯入 `collection`。列樣板能直接讀取 Rust 欄位，tsgo 和 tsrs 會檢查拼字與型別。

```tsx
const books = collection("Book");

<List items={books} filter={filter}>
  {book => (
    <Column>
      <Checkbox>{book.title}</Checkbox>
      <Text>{book.author}   •   {book.pages} pages</Text>
    </Column>
  )}
</List>
```

- 每筆需要一個在該清單內唯一的正整數 `id: i64`。每列最多 16 個欄位，包含 ID，支援 `String` 和 `i64`。`done`、`toggle`、`up`、`down`、`remove` 保留給 UI 使用。
- Rust 每次回傳整份清單。執行期依 ID 配對，沿用未變更的列快取，保留仍在清單內的勾選狀態。已移除的 ID 再出現時從未勾選開始。重複 ID、無效欄位或超過容量都會讓整批更新失敗，原有資料保持不變。
- `filter` 會搜尋字串欄位。當清單是命令輸入時，Rust 收到原始順序的完整資料，包含隱藏列，勾選狀態留在介面。
- 用 `request` 載入整份資料，`requestInsert` 新增一筆，`persist` 啟用 SQLite 存檔。`push` 和 `ListSignal` 元件參數限用一般文字清單。詳見 [RSH9 與更新規則](../README.md#typed-collections)。

## 在清單列呼叫 Rust

開啟 [Reading list](../examples/reading-list.tsx)，按 **Load sample** 載入三筆範例。輸入新書名後按該列的 **Rename**，或用 **Toggle star** 切換收藏。空白書名會顯示錯誤並保留原資料。**Delete** 會刪除該筆記憶體資料。重新載入範例會還原原始書目，同 ID 的已讀勾選會保留。

```sh
./rattle-native dev examples/reading-list.tsx
./rattle-native inspect examples/reading-list.tsx @load @shelf:favorite:101 \
  '@draft=Native Rust interfaces' @shelf:rename:101 @shelf:deleteBook:102
```

[Rust 註冊程式](../src/catalog.rs) 用 `bridge.register_row` 註冊收藏與刪除，改名則用 `bridge.register_row_with` 接收額外的 `Rename` 結構。執行 `./rattle-native bindings` 後從 `"@rattlenative/core"` 匯入 `requestRow`，在具型別的 `List` 樣板使用目前列的 `book.id`。

```tsx
<Button onClick={() => requestRow("favorite", book.id, status)}>Toggle star</Button>
<Button onClick={() => requestRow("rename", book.id, { title: draft }, status)}>Rename</Button>
<Button onClick={() => requestRow("deleteBook", book.id, status)}>Delete</Button>
```

- 每個命令在同一份列樣板只能出現一次。ID 必須直接取自目前列。額外輸入、狀態與來源清單分別使用不同的 signal。
- Rust 收到點擊當下的單筆結構，回傳 `RowChange::Update(book)` 或 `RowChange::Remove`。更新必須保留原 ID。失敗時保留原資料，錯誤會顯示在狀態欄。
- 等待期間可以移動、篩選或勾選該列。若刪除目標、改動綁定輸入或狀態，或熱重載後缺少相容命令，舊回覆會失效。所有命令共用一個背景工作名額。詳見 [Rust API 和 RSH10 格式](../README.md#typed-row-actions)。

## 用 SQLite 保存書架

[My bookshelf](../examples/books.tsx) 第一次啟動時是空書架。填寫書名和作者後，按 Enter 或 **Add** 新增一本書。要修改資料，填入想改的欄位，再按目標列的 **Update**。空白欄位會保留原值。**Delete** 會直接從資料庫刪除該筆書目。

```sh
./rattle-native run examples/books.tsx
./rattle-native dev examples/books.tsx --data-dir out/my-books
```

第一行使用 `$XDG_DATA_HOME/rsh/books/books.sqlite3`，若沒有設定絕對路徑，則使用 `~/.local/share/rsh/books/books.sqlite3`。第二行使用 `out/my-books/books/books.sqlite3`。若要讓不同模式共用同一份資料，請指定相同的 `--data-dir`。`dev` 與 `inspect` 沒有指定目錄時只用記憶體。

```tsx
const books = collection("Reading");
const title = signal("");
const author = signal("");
const status = signal("Ready");
persist(books, "books");

<Button onClick={() => requestInsert("addBook", { title, author }, books, status)}>
  Add
</Button>
```

- [Rust 端](../src/catalog.rs) 透過 `bridge.register_insert("addBook", add_book)?` 註冊函式。函式收到下一個可用的 `i64` ID 和 `BookForm`，回傳的 `Reading` 必須保留該 ID。新增命令後執行 `./rattle-native bindings` 產生 TSX 型別。
- 成功後會清空這次綁定的文字輸入，保留其他型別的輸入。交易或驗證失敗時保留草稿，ID 也不會被用掉。刪除最高 ID 後再重新啟動，下一筆仍會取得更大的 ID。
- 使用 `persist` 可保存一份清單，需要多個集合時可改用 `model`。SQLite 會保存所有結構欄位、已讀勾選、列順序和已發出的最大 ID。搜尋條件、草稿與狀態訊息只留在記憶體。
- Rust 命令在背景執行，UI 執行緒同步提交 SQLite 交易，成功後才更新畫面。`RTN_SAVE_MODE=background` 只適用於一般文字清單。若資料格式不相容，執行期會拒絕開啟，目前沒有自動遷移。詳見 [SQLite 與 RSH11](../README.md#sqlite-backed-collections)。

## 用模型管理多個集合

[Project planner](../examples/planner.tsx) 把專案、標籤和任務存在同一個 SQLite 資料庫。輸入三個欄位後按 Enter 或 **Add task**。[Rust 處理函式](../src/planner.rs) 會去除頭尾空白，沿用名稱完全相同的專案和標籤，並在同一筆交易中建立缺少的資料。按 **Clear** 可清空任務名稱，填入新名稱再按目標列的 **Rename** 即可重新命名。

```sh
./rattle-native run examples/planner.tsx
./rattle-native dev examples/planner.tsx --data-dir out/planner-data
```

從 `"@rattlenative/core"` 匯入 `model` 和 `relation`，在集合宣告後加入模型。

```tsx
const projects = collection("Project");
const tags = collection("Tag");
const tasks = collection("WorkItem");

model("planner", [projects, tags, tasks],
  relation(tasks, "project_id", projects),
  relation(tasks, "tag_id", tags),
);

<Button onClick={() => request("planTask",
  { project, tag, title, projects, tags, tasks },
  { projects, tags, tasks }, status,
)}>Add task</Button>
```

- 每個程式可以宣告一個模型，包含 1 到 16 個不同的型別集合。每個關聯用 `id` 以外的數字欄位指向模型內另一筆資料的正整數 ID。不能直接刪除仍被引用的資料，必須先解除關聯，或在同一次回覆中一起修改。
- 模型成員可以在同一次 `request` 的輸入與輸出各出現一次。Rust 讀取快照後回傳完整集合。等待時若綁定的資料有變動，執行期會捨棄過期回覆。
- 執行期會一起檢查所有更新後的關聯。開啟儲存時，所有變更的集合和 ID 計數器共用一筆 SQLite 交易，成功後才更新畫面。任一集合驗證或寫入失敗時會保留原資料。
- 指定上述資料目錄後，檔案位於 `out/planner-data/planner/app.model.sqlite3`。`dev` 與 `inspect` 預設在記憶體執行相同的關聯檢查。熱重載可以調整宣告順序。變更成員名稱、欄位或關聯時，需另選命名空間或手動遷移。詳見 [RSH12 與跨集合交易](../README.md#application-models)。

## 關聯查詢、搜尋和排序

在 [Project planner](../examples/planner.tsx) 新增任務後，按 **Project Z–A** 依專案名稱降冪排序。搜尋欄會比對任務名稱、專案名稱和標籤。按 **Manual order** 可回到儲存的順序，再用箭頭移動任務。統計卡、專案和標籤分組都會跟著搜尋結果更新。

從 `"@rattlenative/core"` 匯入 `query` 和 `lookup`。在 `model` 宣告後建立唯讀查詢。

```tsx
const search = signal("");
const order = signal(0);
const queue = query(tasks, {
  projectName: lookup("project_id", projects, "name"),
  tagLabel: lookup("tag_id", tags, "label"),
});

<List items={queue} filter={search} orderBy="projectName" direction={order}>
  {task => (
    <Column>
      <Checkbox>{task.title}</Checkbox>
      <Text>{task.projectName} • #{task.tagLabel}</Text>
    </Column>
  )}
</List>
```

- 每次查詢可以透過已宣告的直接關聯讀取 1 到 16 個欄位。別名不能與原始欄位或列操作重名。Rust 命令和 SQLite 仍使用原始集合。
- 搜尋會比對原始列與查詢結果的字串欄位，忽略大小寫。修改專案名稱後，關聯任務的顯示、搜尋和排序會一起更新。
- `orderBy` 可指定一個原始欄位或查詢別名，預設升冪。數字依整數大小排序，字串依 UTF-8 位元組順序排序，區分大小寫。同值時保留來源順序。
- `direction` 可以是 `"asc"`、`"desc"` 或數字訊號。正數為升冪、負數為降冪，零為手動順序。排序期間停用上下移動，勾選、改名等操作仍依原始 ID 執行。詳見 [RSH13 與執行期查詢](../README.md#reactive-list-queries)。

## 反應式統計與儀表板

[Reading progress](../examples/reading-stats.tsx) 示範如何用 `count`、`sum` 和 `groupBy` 計算閱讀進度。按 **Load sample** 載入書籍，搜尋 `Nora`，再勾選 *Rust for desktop apps*。兩本書合計 344 頁，剩餘頁數會降到 96。

```sh
./rattle-native run examples/reading-stats.tsx
./rattle-native inspect examples/reading-stats.tsx @load @filter=Nora @shelf:toggle:101
```

從 `"@rattlenative/core"` 匯入統計函式，在宣告集合與搜尋欄位後使用。

```tsx
const titles = count(books, { filter });
const unread = sum(books, "pages", { filter, status: "open" });
const authors = groupBy(books, "author", { filter, sum: "pages" });

<List items={authors}>
  {author => (
    <Text>{author.key} • {author.completed}/{author.count} read • {author.sum} pages</Text>
  )}
</List>
```

- `count` 適用於文字清單、型別集合和關聯查詢。`sum` 需要數字欄位。兩者回傳唯讀數字訊號，可用 `.value` 讀取，也能接到 `computed` 或 `effect`。空集合回傳零。
- `filter` 可共用清單的搜尋訊號。省略時會計入整份資料。`count` 和 `sum` 也接受 `status`，可選 `"all"`、`"open"`、`"done"`，預設為全部。
- `groupBy` 依單一文字或數字欄位升冪分組。每列可讀取 `key`、`count`、`open`、`completed` 和無條件捨去小數的完成百分比 `percent`。指定 `sum` 時可讀取各組總和。分組是唯讀清單，請在 `groupBy` 指定篩選條件。
- 統計在記憶體執行。相同來源、搜尋訊號和關聯欄位會在同一次更新中共用篩選結果。資料變動時可能重新掃描整份來源。若加總結果超出 `i64`，執行期會在寫入資料庫前取消更新。詳見 [RSH14 與統計規則](../README.md#reactive-aggregates)。

## 原生進度條與圖表

在 [Study time](../examples/charts.tsx) 按 **Full week** 載入七天的範例資料，再按 **Weekdays**。累計時間從 420 分鐘降到 300 分鐘，兩張圖與進度條會一起更新。

```sh
./rattle-native run examples/charts.tsx
./rattle-native inspect examples/charts.tsx @week @weekdays
```

![一週累計 420 分鐘的學習進度、每日折線圖與科目長條圖](charts.png)

```tsx
<Progress value={minutes.value} max={480} className="bg-secondary text-primary" />
<LineChart data={sessions} xKey="day" dataKey="minutes" className="text-chart-1" />
<BarChart data={subjects} xKey="key" dataKey="sum" className="text-chart-2" />
```

- `Progress` 的 `value` 和 `max` 接受整數、數字訊號的 `.value` 或數字元件參數。`max` 預設為 100。顯示比例限制在 0 到 100%，上限小於或等於零時顯示空進度條，訊號原值保持不變。
- 圖表直接放在 App 樹內，`data` 接受具型別的集合或 `groupBy` 結果。`xKey` 是類別標籤，依來源順序等距排列。分組資料依鍵值升冪排列。`dataKey` 是數值欄位或分組統計欄位。使用 `sum` 前要先在 `groupBy` 指定加總欄位。
- 在 [theme.css](../tsx/theme.css) 的 `@theme` 區塊調整 `--primary`、`--secondary`、`--chart-1` 和 `--chart-2`。這些變數參考 [shadcn 的命名慣例](https://ui.shadcn.com/docs/theming)。目前可移用不透明色值，完整佈景檔仍需轉換。
- 第一版每張圖只顯示一個數列，縱軸包含零。圖表太窄時會隱藏標籤，建議另外提供文字摘要或清單。目前尚無提示框、鍵盤逐點瀏覽或螢幕閱讀器語意。詳見 [RSH15 與繪圖實作](../README.md#native-progress-and-charts)。

## Tailwind 的適用範圍

[樣式轉換器](../tsx/tailwind.mjs) 將靜態 `className` 交給 Tailwind CSS 4.3.5，取得 CSS 宣告樹，再轉換成 Rattle Native 支援的樣式屬性。[專案主題](../tsx/theme.css) 以 [Tailwind 的 @theme](https://tailwindcss.com/docs/theme) 定義 `bg-court` 和 `hover:bg-court-hover`。這裡使用的 `__unstable__loadDesignSystem` 屬於非穩定介面，升級前要重跑範例對照測試。

- 支援不透明背景、文字色、邊框色、獨立核取方塊的 `accent` 色、按鈕 hover 背景、統一內距、間距、圓角、固定與最小最大尺寸、字級、常用字重和對齊。用 `Row`、`Column` 表示排列方向。
- 1 rem 換算成 16 px，只接受可表示為整數像素的長度。色彩透過 Culori 轉為 sRGB 色碼。字級附帶的預設行高由 Pango 的字型度量決定。
- `App` 的類別套用到 panel。元件實例的類別套用到根節點。沒有 key 的一般節點會取得內部 key，若要從命令列操作，請明確指定 key。
- 類別衝突、動態拼接、斷點、透明色、百分比、Grid 等不支援的樣式會報錯。沒有載入任意外掛或自訂 CSS 規則。

## 重現驗收

```sh
npm test
./rattle-native test
npm run bench:tsx
python3 bench/worker.py
```

[TSX 測試](../tsx/frontend.test.mjs) 用兩個引擎各編譯七組 TSX 與手寫 DSL 範例，逐位元組比對編譯檔，再以原生執行期操作。另檢查 Tailwind、錯誤位置和不支援語法。原本的 `./rattle-native test` 不依賴 npm。

本機[量測](../bench/tsx.mjs)每組交替執行九次，取中位數。包含每次啟動 Node、建立編譯器、型別檢查和轉譯，排除 Bazel、Rattle 與視窗繪製。

| 範例 | tsgo | tsrs |
| --- | ---: | ---: |
| score-theme.tsx | 119.2 ms | 117.0 ms |
| tailwind.tsx | 152.4 ms | 144.3 ms |

兩組的時間範圍都重疊。這個測試適合估算小型單檔轉譯的等候時間，無法推論大型專案的型別檢查效能。


### 常駐編譯程序

[量測腳本](../bench/worker.py) 需要先跑過 `npm test` 以建置 `rtnc`。腳本在暫存目錄交替套用兩個 Tailwind 背景色，確認兩版的 bundle 不同，且兩個引擎產生的結果一致。本機單次量測如下。

| 引擎 | 首次啟動與編譯 | 21 次修改中位數 | 修改範圍 |
| --- | ---: | ---: | ---: |
| tsgo | 207.9 ms | 8.4 ms | 5.9–15.3 ms |
| tsrs | 197.5 ms | 7.3 ms | 5.5–12.6 ms |

時間從送出要求算到讀完整份 bundle，包含程序間通訊、型別檢查、轉譯和 Rattle 編譯。第一輪也包含啟動 Node。實際存檔到畫面更新還要加上偵測、穩定等待、狀態移轉和繪製時間。
