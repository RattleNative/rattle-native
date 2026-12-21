# Rattle Native · はじめに

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native はネイティブデスクトップアプリ向けの実験的なフレームワークです。TSX で書いた UI を Rattle でコンパイルし、生成された `.rshb` を Rust で実行します。コンパイラは `@rattlenative/core` と `@rattlenative/ui` をローカルで解決します。既存のプロジェクトでは引き続き `./rsh`、`rsh`、`rsh/ui` を使用できます。

[TSX、コンポーネント、データ](tsx.md)

## 開発環境の準備

x86-64 Linux で、まず `../rattle/rattle` に Rattle をビルドします。Bazel 9.3.1、エディション 2024 対応の Rust ツールチェーン、Node.js、npm、`pkg-config` と、SDL3、Pango、Cairo、SQLite の開発用パッケージをインストールしてください。以降のコマンドはリポジトリのルートで実行します。

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

起動スクリプトは `../rattle/rattle/build/bazel` を優先します。別のパスを使うには `BAZEL` を設定してください。初回のビルドには数分かかることがあります。npm パッケージが必要なのは TSX のみです。ウィンドウを開くにはグラフィカル環境と表示言語に対応するフォントが必要です。

## 最初の画面を動かす

プロジェクト内のスクリプトを `./rattle-native` で呼び出します。画面のない環境でも、最初のコマンドで初期状態と各操作の結果を確認できます。

```sh
./rattle-native inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![進行中のカードが 1 枚あるデザインボード](../board.png)

[ボード](../../examples/board.rsh)で **Finish** をクリックすると、カードが完了欄に移ります。2 回目の `@toggle` で元の位置に戻ります。

## TSX の画面を編集する

最初のコマンドは[スコアボード](../../examples/tailwind.tsx)で Violet に 2 点、Mint に 1 点を加えます。次のコマンドは新しいウィンドウを開き、ファイルの変更を監視します。

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

1 点加えたあと、`bg-violet-100` を `bg-amber-100` に変更して保存します。得点を維持したまま背景色が変わります。型エラーが起きても、最後にビルドが成功した画面を引き続き操作できます。

## 10 万冊の本を閲覧する

Python 3 をインストールして、どちらかのコマンドを実行してください。実行ごとに専用の一時 SQLite データベースが作成され、終了時に削除されます。最初のコマンドは[蔵書一覧](../../examples/paged.tsx)を開きます。次のコマンドは端末だけで試せます。

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

表にフォーカスを移して End キーを押すと、最後の 8 件が表示されます。端末では `page 99992..100000 of 100000 (8 resident)` を確認してください。ページ数で並べ替えても ID 100000 の選択は維持されます。続けて `099999` を検索すると 1 冊だけが残ります。

![最後の 8 冊と選択中の ID 100000](../paged.png)

## 変更を検証する

最初のコマンドはコンパイラとランタイムをテストします。次のコマンドは TypeScript の型、両方の TSX エンジン、サンプルを検証します。

```sh
./rattle-native test
npm test
```

[ツリー更新の証明](../../diff/proofs/Lib.antt)は、差分を適用すると目的のツリーが復元されることを示します。Rust のイベント処理、描画、SQLite クエリは個別のテストで確認します。

[TSX、コンポーネント、データ](tsx.md)

## ライセンス

Rattle Native は [Apache License 2.0](../../LICENSE) の下で提供されています。
