# Pure Rattle Desktop

這個獨立實驗以 Rattle 顯示 600 × 420 的多語視窗。按一下 **Add one** 就會加一，關窗後計數歸零。它不讀寫應用程式資料，也不經過 TSX 或原有的 Rust 執行環境。

請在 x86-64 Linux 桌面準備 Bash、C 編譯器、pkg-config、SDL3、PangoCairo 與 Cairo 開發檔及 Noto Sans CJK 字型。預設使用已完成引導建置的 `../rattle/rattle`，其中應有 `build/rattle` 與 `build/stage5`。也可以用 `RATTLE_ROOT` 指定絕對路徑。從倉庫根目錄執行下列指令。

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

執行 `./poc/pure-rattle/test.sh` 會啟動隔離的 Wayland 工作階段。請另備 Sway、grim、wayland-scanner、Wayland 用戶端開發檔、binutils、Python 3 與 ImageMagick 7。若找不到協定檔，請將 `POINTER_XML` 設為 `wlr-virtual-pointer-unstable-v1.xml` 的絕對路徑。

測試會檢查缺字、按鈕外點擊、兩次加一及正常關窗。截圖、紀錄和連結資訊保存在 `out/pure-rattle/test.*`。畫面差異應限於 452 × 114 的計數區，SDL 後端可能更新更大範圍。

編譯器內含以 Rust 建置的 AnTT。應用程式使用 Rattle 標準庫，透過 C ABI 呼叫原生函式庫，僅以 C 讀取 SDL 事件聯合型別。獨立連結需要 `--unproved`，本實驗沒有形式證明。符號檢查也無法判定所有間接依賴的實作語言。
