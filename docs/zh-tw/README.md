# Rattle Native · 快速入門

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native 是實驗性的原生桌面應用程式框架。以 TSX 撰寫介面，交由 Rattle 編譯，再用 Rust 執行產生的 `.rshb` 檔案。編譯器會在本機解析 `@rattlenative/core` 和 `@rattlenative/ui`。既有專案仍可使用 `./rsh`、`rsh` 和 `rsh/ui`。

可用 `./rtn` 取代 `./rattle-native`，兩個指令接受相同參數。設定會優先讀取 `RTN_*`。例如，只有未設定 `RTN_RENDERER` 時才會讀取 `RSH_RENDERER`。

[TSX、元件與資料](tsx.md)

## 準備開發環境

在 x86-64 Linux 上，先於 `../rattle/rattle` 建置 Rattle，並安裝 Bazel 9.3.1、支援 2024 edition 的 Rust 工具鏈、Node.js、npm、`pkg-config`，以及 SDL3、Pango、Cairo 和 SQLite 的開發套件。以下指令都在專案根目錄執行。

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

啟動腳本優先使用 `../rattle/rattle/build/bazel`，也可用 `BAZEL` 指定其他路徑。第一次建置可能需要幾分鐘。只有 TSX 需要 npm 套件。開啟視窗前，請確認圖形環境已安裝支援所需語言的字型。

## 執行第一個畫面

用 `./rattle-native` 呼叫專案內的腳本。沒有圖形環境時，只要執行第一行，即可查看初始狀態和每次操作的結果。

```sh
./rtn inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![設計看板上有一張進行中的卡片](../board.png)

開啟[看板](../../examples/board.rsh)並按下 **Finish**，卡片會移到已完成欄。第二次執行 `@toggle` 會將它移回原位。

## 編輯 TSX 畫面

第一行指令會在[計分板](../../examples/tailwind.tsx)上讓 Violet 得兩分、Mint 得一分。第二行會開啟新的視窗，並監看檔案變更。

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

先加一分，再將 `bg-violet-100` 改成 `bg-amber-100` 並存檔。底色會改變，分數則保留。即使出現型別錯誤，仍可操作上一次成功編譯的畫面。

## 瀏覽十萬本書

安裝 Python 3 後，任選一行執行。兩個指令各自建立獨立的 SQLite 暫存資料庫，結束時自動刪除。第一行會開啟[書籍瀏覽器](../../examples/paged.tsx)，第二行可直接在終端機執行。

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

將焦點移到表格並按 End，就會顯示最後八筆。終端機輸出中可找到 `page 99992..100000 of 100000 (8 resident)`。依頁數排序後仍會選取 ID 100000，接著搜尋 `099999` 則只剩一本書符合條件。

![最後八本書，已選取 ID 100000](../paged.png)

## Cargo 與 Bazel 相依設定

Cargo 套件與 Bazel 模組名稱為 `rattle_native`。若要沿用 `use rsh::…`，請在 `Cargo.toml` 的 `rsh` 相依設定加入 `package = "rattle_native"`。要保留 `@rsh//…` 標籤，請使用 `bazel_dep(name = "rattle_native", repo_name = "rsh")`，並更新覆寫設定中的模組名稱。

啟動腳本使用 `//compiler:rtnc`。既有腳本仍可建置 `//compiler:rshc`，在 `bazel-bin/compiler/rshc` 取得相同的編譯器。

[相依設定範例](../../README.md#cargo-and-bazel-dependencies)

## 驗證變更

第一行會測試編譯器與執行期。第二行會檢查 TypeScript 型別、兩種 TSX 引擎與範例。

```sh
./rattle-native test
npm test
```

執行 `cargo test --locked --no-default-features --features software-drawing` 即可在不開啟視窗的情況下檢查文字裁切。[繪圖基準測試](../software-drawing.md)會在首次繪製後固定捲動位置，量測重複重繪 18 像素寬區域的耗時。

[樹狀更新證明](../../diff/proofs/Lib.antt)涵蓋套用差異後能否還原目標樹。Rust 事件處理、繪圖與 SQLite 查詢另有測試。

[TSX、元件與資料](tsx.md)

## 授權條款

Rattle Native 採用 [Apache 授權條款 2.0 版](../../LICENSE)。
