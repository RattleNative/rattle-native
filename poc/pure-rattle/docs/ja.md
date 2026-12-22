# Pure Rattle Desktop

Rattle で多言語のあいさつとカウンターを表示する独立した実験です。600 × 420 のウィンドウで **Add one** を押すと値が 1 増え、閉じると値は消えます。TSX や既存の Rust ランタイムを使わず、アプリのデータにもアクセスしません。

x86-64 Linux のデスクトップに Bash、C コンパイラ、pkg-config、SDL3、PangoCairo、Cairo の開発用ファイルと Noto Sans CJK フォントを用意します。構築済みの `../rattle/rattle` に `build/rattle` と `build/stage5` が必要です。別の場所を使う場合は `RATTLE_ROOT` に絶対パスを指定します。リポジトリのルートで実行してください。

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

`./poc/pure-rattle/test.sh` は独立した Wayland セッションを起動します。Sway、grim、wayland-scanner、Wayland クライアントの開発用ファイル、binutils、Python 3、ImageMagick 7 も必要です。プロトコルが見つからない場合は `POINTER_XML` に `wlr-virtual-pointer-unstable-v1.xml` の絶対パスを指定します。

テストでは文字の欠落、ボタンの外でのクリック、2 回の加算、正常終了を確認します。画像、ログ、リンク情報は `out/pure-rattle/test.*` に残ります。画面の差分は 452 × 114 のカウンター内に収まりますが、SDL が内部で更新する範囲は広がる場合があります。

コンパイラは Rust でビルドした AnTT を含みます。アプリは Rattle 標準ライブラリと C ABI を使い、SDL のイベント共用体だけを C で読み取ります。単独リンクには `--unproved` が必要で、形式的な証明はありません。シンボルの検査だけでは、すべての間接依存先の実装言語は判定できません。
