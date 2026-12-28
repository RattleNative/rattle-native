# Rattle Native · TSX、コンポーネント、データ

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[はじめに](README.md)

## 入力欄で状態を共有する

[Mirror](../../examples/mirror.tsx) の 2 つの入力欄は同じ文字列シグナルにバインドされています。一方を編集すると、もう一方とラベルも更新されます。固定の `key` を使うと、コマンドラインから操作対象を指定できます。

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

出力に `Result • Hello` が現れ、その後に値が空になることを確認します。シグナルはモジュールのトップレベルで宣言します。両チームの合計点など、別の値から計算する場合は `computed` を使います。

## TSX と Tailwind をコンパイルする

標準の型チェッカーは `tsgo` です。`RTN_TS_ENGINE=tsrs` で Rust 移植版を試せます。どちらもビルド時に Node.js を使います。生成された DSL を確認し、バンドルをビルドしてから直接開いてみましょう。

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

`className` には静的な文字列を指定し、色は [theme.css](../../tsx/theme.css) で定義します。対応する Tailwind クラスはネイティブのスタイルに変換されます。未対応のクラスがあるとビルドは失敗します。実行時にブラウザ、JavaScript、GPUI は不要です。

ソフトウェア描画のウィンドウで [Tailwind のセマンティックカラー](../../README.md#semantic-tailwind-colors)を試せます。両方のコマンドに `--theme-pair` を付けて F6 を押すと、背景、文字、ボタン、入力欄の枠の色が切り替わります。`bg-[#0f766e]` のように直接指定した色は変わりません。

[Studio notes](../../README.md#styled-controls-in-the-software-window) で `@rattlenative/ui` の Button、Input、Card、Badge を試せます。`--disabled=clear` を指定すると、ボタンを無効にした状態を確認できます。タイトル欄に複数行のテキストを貼り付けると、枠の色が変わり入力エラーを示します。

[レイアウト例](../../README.md#responsive-rows-and-measured-labels)のウィンドウ幅を変えてみてください。固定幅のボタンの横で入力欄が残りの幅を使います。行内で上下中央に揃えるには `items-center`、右に寄せるには `justify-end` を指定します。`--measure` を使うと `w-fit` で固定のラベルをビルド時に計測できます。動的な文字列には可変幅を使ってください。

[フィールドノート](../../examples/wrap.tsx)では、幅が足りなくなると `flex-wrap` によってボタンが次の行に移ります。サイズを変える前に Shift+Tab を押すと、フォーカスがボタンに追従する様子を確認できます。Text を 1 行に収めるには `truncate`、行数を指定するには `line-clamp-1` から `line-clamp-6` を使います。ソフトウェア描画のウィンドウは指定した行数分の高さを確保し、元の文字列を保持します。

[旅行日記](../../examples/flex.tsx)では、Row 内の余白を分けるときに `flex-1` は内容幅をゼロから、`grow` は指定幅から広げます。バッジの幅を保つには `shrink-0` を使います。対話型ウィンドウは `h-auto` を指定した Text の高さを表示幅に合わせて計測します。`line-clamp-4` と組み合わせると、要約は内容に応じて 1〜4 行になります。

[スプリントの概要](../../examples/grid.tsx)では、`grid-cols-1 sm:grid-cols-2 md:grid-cols-3` を使い、ウィンドウ幅が 640 論理ピクセルに達すると 2 列に、768 で 3 列に切り替えます。640 では `sm:col-span-full` で最後のカードが 1 行を占め、768 では `md:col-span-1` で他の 2 枚と横に並びます。メモを入力してからウィンドウの幅を変え、入力内容とフォーカスが保たれることを確認してください。

[チームのワークスペース](../../examples/shell.tsx)で近況を入力し、ウィンドウ幅を 768 論理ピクセルまで広げます。ツールバー（`md:hidden`）が隠れ、サイドバー（`hidden md:flex`）が表示されます。**Preview** を選び、幅を狭めて **Draft** に戻ると、入力した内容を引き続き編集できます。バッジは `hidden sm:block` で幅が 640 以上のときに表示されます。非表示の項目は場所を取らず、Tab キーの移動先からも外れます。

[プロジェクトの受信トレイ](../../examples/inbox.tsx)を開くには、[ソフトウェア描画のウィンドウ](../../README.md#styled-task-inbox)の起動時に `--demo-rows=10000` を指定します。`10000` を検索して該当するタスクを削除し、**New task** に `Review 10000` と入力して Enter を押します。F6 でテーマを切り替えられます。行間は `gap-3`、行の内側の余白と角の丸みは `item` で設定します。ウィンドウを閉じると変更は破棄されます。

フォームを表示したままにするには、`rattle-window` コマンドに `--scroll-area=queue` を追加します。入力欄を選ぶ前に End を押すと、10,000 件目のタスクが表示されます。先頭に戻らずに検索できます。

[タスク一覧](../../examples/streams.tsx)では各リストを `@rattlenative/core` の [ScrollArea](../../README.md#independent-lists-with-scrollarea) で囲みます。列の残りの高さを使うには `flex-1`、高さを固定するには `h-32` を指定します。左右を別々にスクロールし、**Summary** から **Back to lists** で戻ると、各ペインの位置がキーごとに復元されます。検索は右側だけに適用され、チェックの変更は両方に反映されます。

[蔵書ブラウザー](../../examples/book-grid.tsx)では、`paging="sqlite"` を設定した 1 つの `DataTable` を `ScrollArea` で囲みます。`visibleRows` で固定ヘッダーの下に 8 行を表示します。[ソフトウェア描画のウィンドウ](../../README.md#paged-books-with-scrollarea)を開くたびに、テスト用の書誌データ 10 万件をコピーします。書名またはページ数をクリックし、Enter で保存、Esc でキャンセルします。保存した変更は **Undo** で取り消し、**Redo** でやり直せます。

[学習記録](../../examples/session-grid.tsx)では[矢印キー](../../README.md#keyboard-navigation-in-a-paged-table)でセル間を移動します。Enter で **Minutes** を編集し、もう一度 Enter を押して保存します。**Session ID** は読み取り専用です。Tab で検索欄に移り、`Day 07` と入力すると、非表示の日付フィールドを検索できます。

列見出しをクリックすると並べ替えができ、境界線をドラッグすると隣り合う列の幅を調整できます。[範囲に貼り付ける](../../README.md#sorting-and-pasting-a-range)には、ドラッグまたは Shift と矢印キーで選択し、Ctrl+V を押します。各行には編集可能な列の数だけ値をタブで区切って入力します。Ctrl+Z でまとめて取り消せます。

セルにフォーカスがあるときに Shift を押しながら Page Up、Page Down、Home、End のいずれかを押すと、ページをまたいで選択できます。Ctrl+A で条件に一致するすべての行を選択します。Ctrl+C で読み取り専用の列を含む表示列の値を TSV 形式でコピーします。1,024 行または 1 MiB を超える場合、クリップボードの内容は変わりません。一度に貼り付けられる選択範囲は最大 32 行です。

列見出しの **−** をクリックするか Ctrl+H を押すと列を非表示にできます。**Show all** または Ctrl+Shift+H ですべての列を再表示します。非表示の列はコピーと貼り付けの対象外です。列を非表示にすると、その列の並べ替えと絞り込みが解除されます。

9 列の [Project tracker](../../README.md#reordering-and-pinning-columns) で試せます。列見出しをドラッグするか Ctrl と左右の矢印キーを押すと、同じ領域内で列を移動できます。Ctrl+P で現在の列の固定と解除を切り替えます。左側に固定できるのは最大 3 列です。Shift を押しながらホイールを回すか、下部のスクロールバーをドラッグすると列単位で移動します。画面外に移動した選択列もコピーされます。

デモでは[レイアウトの保存と複数条件での絞り込み](../../README.md#saving-a-layout-and-combining-filters)ができます。同じデモを開くと列の順序、表示状態、固定位置、幅が復元されます。Ctrl+Shift+R で初期配置に戻ります。検索語、並べ替え、絞り込みの条件は保存されません。

デモでは検索、並べ替え、絞り込みをバックグラウンドで実行します。**Loading…** の表示中は、前回の検索結果と件数が残ります。入力を続けると新しい検索に切り替わり、Esc でキャンセルできます。行を編集する前に結果の更新をお待ちください。

全体検索は入力が 120 ミリ秒途切れると始まります。Enter キーを押すと残りの待ち時間を省けます。IME で変換中の場合は先に文字を確定してください。

Page Down を続けて押すと、スクロール方向の行が先読みされます。ページの読み込み中もホイールや移動キーで移動先を変更できます。Esc で移動をキャンセルできます。

End を押してから Page Up を押すと、絞り込んだ結果の末尾から前のページに戻れます。[ページ移動のベンチマーク](../../format/README.md#measuring-table-paging)では、先読みが間に合った割合とページの読み込み時間を測定します。

[SQLite のページ分析ツール](../../format/README.md#profiling-sorted-sqlite-pages)では、並べ替えを伴うクエリが最初の行を返すまでの時間と、1 ページを埋めるために読み込んだ候補行数を確認できます。

[数値フィルターのベンチマーク](../../format/README.md#measuring-numeric-filters)では、新しい接続で初めて数値条件を適用するときと、その後にしきい値を変更するときの所要時間を別々に測定し、独立した SQL クエリで結果を照合します。

[検索結果の先頭ページのベンチマーク](../../format/README.md#measuring-the-first-search-page)では、全体検索で件数を数える際に見つけた行を先頭ページの表示に再利用できる条件を確認します。

元の順序で 1～2 文字を検索するときは、すべての行を確認し、一致した最初のブロックの行だけを表示用に整形します。[短い文字列の検索ベンチマーク](../../format/README.md#measuring-short-searches)では、テキストキャッシュの有無による検索時間とプロセスのプライベートメモリ使用量の違いを測定します。既定ではキャッシュは無効です。

[キャッシュ方式の比較](../../format/README.md#comparing-cache-policies)では、初回の検索時に作成する方式、2 回目に作成する方式、行数、小文字化したテキストのサイズ、キャッシュ容量の上限に応じて `auto` が作成時期を決める方式を検証します。

[短い文字列の検索負荷テスト](../../format/README.md#stress-testing-short-searches)では、長文、非表示の列、連続編集、キャッシュ上限に達した後の行ごとの検索を検証します。

`RTN_TABLE_TEXT_CACHE=incremental` を設定すると、[試験的なキャッシュ](../../format/README.md#incremental-updates-after-a-save)は、セルの変更を保存、取り消し、またはやり直した後に、該当する行だけを更新できます。

[一括編集のベンチマーク](../../format/README.md#chunked-updates-after-a-paste)では、10 万行のデータで 32 行の貼り付け、取り消し、やり直しを行い、`RTN_TABLE_TEXT_CACHE=chunked` と他のキャッシュ更新方式を比較します。 `chunked` モードでは、行 ID とオフセットを 1 つの配列に格納します。最大 256 行のブロックごとに、個別のテキストバッファを確保します。

[キャッシュの比較テスト](../../format/README.md#comparing-batch-cache-policies)では、長いテキスト、複数の種類のフィールド、8 MiB の上限付近での動作を確認します。テーブルによっては、一方のキャッシュ形式だけが上限内に収まります。

`RTN_TABLE_TEXT_CACHE=adaptive` で実験的な自動選択を試せます。ブロック形式を優先し、フラット形式だけが上限内に収まる場合はそちらを使います。どちらも上限を超える場合はキャッシュせずに走査します。既定の動作は変わりません。ブロック形式のキャッシュを構築する際は、最大 128 KiB の一時バッファーを使い回し、スキャン終了時に解放します。

[行の長さの実験](../../format/README.md#row-length-distributions)では、平均が同じで分布が異なるデータを使い、フラット形式とブロック形式のメモリ使用量と検索時間を比較します。

[検索と編集の実験](../../format/README.md#search-and-edit-histories)では、初回の一括編集でフラット形式からブロック形式に切り替えるコストを測定します。この切り替えはテスト版でのみ行います。

`adaptive` では、取り消しややり直しを含む[複数のコミットの変更をまとめて](../../format/README.md#combining-committed-row-ids)、最大 32 行のキャッシュを更新します。ロールバックしても、それ以前の更新待ちの変更は残ります。対象が 33 行に達すると再読み込みします。

[キャッシュの長時間テスト](../../format/README.md#long-running-cache-sessions)では、同じテーブルで編集、取り消し、やり直し、読み取り接続の切り替えを繰り返し、メモリ使用量を追跡します。`--baseline` を指定すると、2 つの `adaptive` ビルドの実行順を入れ替え、検索ごとにキャッシュの判断と確保したバイト数が一致するかを確認できます。

[読み取り接続のメモリテスト](../../format/README.md#measuring-sqlite-reader-memory)では、SQLite の新しい読み取り接続を開く前に、古い接続が閉じられることを確認します。

Linux では、ページの準備ができるとウィンドウに通知が届きます。[入力遅延テスト](../../format/README.md#measuring-input-to-presentation)では、キー入力やマウスホイールの操作を受け取ってからコンポジターがページを表示するまでの時間を測り、16 ミリ秒ごとのポーリングと比較します。

[ウィンドウのキャッシュ比較テスト](../../format/README.md#comparing-cache-policies-in-a-window)では、既定の設定と `adaptive` で画面の表示遅延とプライベートメモリ使用量を測定します。初回と 2 回目の検索、連続入力、32 行の貼り付けを取り消してやり直した後の検索を比較します。

[検索回数の比較テスト](../../format/README.md#comparing-search-frequency)では、新しいウィンドウごとに短い文字列を 1 回、2 回、3 回検索し、既定の設定と `second`、`adaptive` を比較します。FTS5 だけを使う場合も別に測定します。

[複数ウィンドウのテスト](../../format/README.md#measuring-memory-across-open-windows)では、1、4、8、16 個のウィンドウを開いてメモリ使用量と検索の遅延を比較します。複数ある場合は半数を閉じ、残りで再検索してから、すべてのテストプロセスが終了したことを確認します。

[8 MiB のキャッシュ上限テスト](../../format/README.md#testing-the-8-mib-cache-limit)では、多言語の文字列を使い、ブロック形式とフラット形式の保存、上限を超えた場合のスキャンへの切り替え、ウィンドウを閉じた後のメモリ使用量を確認します。小文字への変換で 1 バイト増え、ブロックの割り当てが上限を超えるケースも含みます。

[アロケーターテスト](../../format/README.md#measuring-retained-allocator-pages)では、キャッシュの構築に失敗した後にすべてのブロックが解放されたかを確認します。Rattle が引き続き使用している割り当て量、SQLite のメモリ使用量、各アロケーターが解放できるプライベートページを個別に測定します。

[メモリ解放の実験](../../format/README.md#timing-a-single-release-on-cache-overflow)では、キャッシュの上限を超えたときに未使用のメモリを一度だけ解放し、初回とその後の検索の応答時間とメモリ使用量を測定します。

[ビルドの比較](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery)では、メモリ解放とビルドの違いによる影響を切り分け、ブロック形式の構築に失敗した後、次の検索でフラット形式のキャッシュを構築できるか確認します。

[検索ワーカーの実験](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build)では、キャッシュの構築に失敗し、現在のスナップショットで以降の検索がすべてスキャンになる場合に限り、未使用のメモリを一度だけ解放することを確認します。フラット形式で再構築できる場合はメモリを保持します。

[複数ウィンドウの並行テスト](../../format/README.md#concurrent-window-searches-under-memory-pressure)では、4 個または 8 個のウィンドウで同時に検索を開始し、通常時とメモリ負荷が高いときのメモリ使用量と結果が表示されるまでの時間を測定します。

[メモリ上限別の繰り返し検索テスト](../../format/README.md#repeated-searches-at-different-memory-limits)では、同じ 8 個のウィンドウでそれぞれ 9 回連続して検索します。メモリの割り当てを 3 段階に変え、ソフトリミットを設けない場合と比較します。

[メモリ割り当てを固定したテスト](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance)では、2 種類のデータ量について、2、4、8 個のウィンドウで検索性能を比較します。見積もりでキャッシュの作成を見送った場合と、作成中に上限に達した場合を区別します。

[初回検索の診断](../../format/README.md#diagnosing-the-first-search)では、同じバイナリを繰り返し実行して所要時間のばらつきを確認します。次に計測用のバイナリで SQLite の読み取り、キャッシュの構築、メモリの解放にかかる時間を個別に測ります。

[SQLite のスキャン方式の比較](../../format/README.md#comparing-sqlite-scan-plans)では、結果の順序、フィールドの検証、キャンセル時の動作を確認し、全表スキャン後の並べ替えにかかるコストを測定します。

[一致した行だけを並べ替える実験](../../format/README.md#sorting-only-matching-rows)では、3 種類の読み取り方式を比較し、一致する行が多い場合やキャッシュを再利用する場合の挙動を確認します。

[位置ビットマップの実験](../../format/README.md#dense-searches-with-a-position-bitmap)では、一致する行が多い場合の検索と先頭ページの並び順をテストし、10 万行でのメモリ使用量を確認します。

[3 区間のサンプリング実験](../../format/README.md#selecting-a-scan-with-three-samples)では、初回検索で 1 回の走査でキャッシュを構築できる条件と、見積もりが外れた場合の動作を確認します。

Shift を押しながら列見出しをクリックするか Ctrl+Shift+S を押すと、並べ替えの条件を追加、降順に変更、解除の順で切り替えます。数字は優先順位です。Ctrl を押しながら列見出しをクリックするか、セルで Ctrl+F を押して、文字列の一部や整数の比較式（例 `>=14`）を入力し、Enter で確定します。すべての条件に合う行だけが表示されます。空欄で確定するとその列の条件が解除されます。編集を終えて Ctrl+Shift+F を押すと全列の条件が解除されます。

## キーボードで操作する

[レイヤーの例](../../examples/layers.tsx)でダイアログ内のメニューを試せます。[検索の例](../../examples/search.tsx)では Ctrl+K でコマンドパレットが開きます。スタイル設定済みのコンポーネントは `@rattlenative/ui` から読み込みます。

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab と Shift+Tab でフォーカスを移動します。矢印キーで候補を選び、Enter で確定します。Escape で最前面のレイヤーを閉じても、バインドした項目の変更は残ります。キャンセル時に変更を破棄するには、下書き用のシグナルを別に用意してください。

## Rust と SQLite を接続する

[プロジェクト管理の例](../../examples/planner.tsx)では `model` と `relation` でタスクをプロジェクトやタグに関連付けます。`query` で `lookup` を使うと、タスクの ID を保ったままプロジェクト名を表示できます。

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

型付きの Rust コマンドは `request`、特定のレコードを対象とする操作は `requestRow` で呼び出します。Rust のスキーマを変更したら `./rattle-native bindings` で TSX の型を再生成します。同じデータディレクトリを開くと、保存した内容が表示されます。

## DataTable のページ切り替え

新しいサンプル用ディレクトリを使ってください。[書き込み側の例](../../examples/table.tsx)で 8 冊を読み込み、[ページ表示の例](../../examples/paged.tsx)で同じデータベースを開きます。次の 2 列のレイアウトを試すには、後者の表だけを置き換えます。

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

列見出しをクリックするたびに昇順、降順、元の順序に切り替わります。同じ値の行は元の順序を保ちます。Page Up と Page Down で選択行を移動できます。ホイールでスクロールしても `bind` の ID は変わりません。

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

`paging="sqlite"` を指定すると、SQLite が全件を対象に絞り込みと並べ替えを行います。`count` は一致した総件数を返します。ランタイムが保持するのは表ごとに `visibleRows` 件（1〜32、初期値 8）です。部分一致検索や大きなオフセットでは多数の行を走査する場合があります。

保存には `persist` または `model` を使います。ページ表示のコレクションにはページ表示の表と `count` が使えます。リスト、グラフ、その他の集計には標準のインメモリモードを使います。外部から書き込んだ場合はビューアーを開き直してください。

### セルを編集する

列は初期状態では読み取り専用です。編集したい元のフィールドに `editable: true` を指定します。ID と参照先のフィールドは読み取り専用のままです。テキストは 1 行で UTF-8 で最大 512 バイト、数値は符号付き 64 ビット整数に限ります。

`./rattle-native demo-paging` を実行し、書名またはページ数をダブルクリックします。行にフォーカスして F2 を押すこともできます。Enter を押すかセルの外をクリックすると保存されます。Tab を押すと保存して同じ行の次の編集可能なフィールドに移ります。Esc で編集中の内容を破棄できます。入力エラーが出たら赤枠の値を修正するか、Esc を押してください。

次のコマンドは一時データベースで番号 1 の本を編集し、新しい書名を検索します。ページ数が 543 の本が 1 冊だけ表示されます。

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![誤ったページ数を修正できるように入力値が保持される](../paged-edit.png)

### 一括貼り付けと元に戻す操作

蔵書の例では `required: true` で空白だけの書名を拒否し、`maxLength: 120` で書名を Unicode コードポイント 120 個までに制限します。512 バイトの上限も適用されます。ページ数には `min: 1` と `max: 5000` を指定し、両端の値も許可します。

行にフォーカスして Ctrl+V を押すと、タブ区切りのデータを貼り付けられます。ID と著者を飛ばし、編集可能な列に左から順に入力します。各行の項目数をそろえ、読み込み済みの行に収まるようにしてください。入力の検証やデータベースへの書き込みに失敗すると、貼り付け全体が取り消されます。

テキストの編集中を除き、Ctrl+Z で保存した変更を一括で元に戻し、Ctrl+Y または Ctrl+Shift+Z でやり直せます。直近 32 回の保存履歴は再読み込みまたは終了時に消えます。新しい変更を保存すると、やり直しの履歴が消えます。次の Bash の例では 3 行を貼り付け、元に戻してからやり直します。

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![2 行目のページ数が無効なため保存済みのデータが維持される](../paged-batch.png)

`./rattle-native bench-paging --edits` で 10 万冊のデータを使い、FTS5 の有無による貼り付け、元に戻す操作、やり直しの所要時間を比較できます。各ケースで `out/` 内に個別の一時データベースを作成します。4 回の予備実行後に 40 回計測し、中央値と 95 パーセンタイルをミリ秒単位で CSV に出力します。初期化と描画は含みません。Linux ではバッチ間でプロセス全体の常駐メモリ量（RSS）を KiB 単位で取得し、CPU の実行待ち時間の割合も推定します。

**デスクトップの書き込みキュー（試験機能）**。`RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` で一時データを使って試せます。既定では同期保存です。`run` で開いた SQLite のページ分割テーブルでは、実行中の操作を含めて最大 8 件まで受け付け、上限に達すると通知します。編集、貼り付け、元に戻す操作、やり直しを順に処理し、コミットが成功するたびに表を更新します。ほかの入力はキューが空になるまで待つことがあります。

ウィンドウを閉じる際は、受け付けた書き込みの完了を待ちます。失敗するとウィンドウを開いたまま後続の操作を取り消します。Ctrl+S で失敗した操作だけを再試行するか、Esc でエラーを確認して下書きに戻ります。処理後にもう一度ウィンドウを閉じてください。

### 入力しながら検索する

`./rattle-native demo-paging` を実行し、`Rust` と入力します。オレンジ色の下線は入力がまだ反映されていないことを示します。入力が 120 ミリ秒途切れると、バックグラウンドで SQLite を読み取り専用で検索します。Enter キーを押すと残りの待ち時間を省けます。入力を再開すると直前の検索はキャンセルされます。表と件数は同時に更新され、失敗した場合は直前の検索条件と結果が維持されます。

| 検索待ち · 10 万冊 | 反映後 · 2 万件 |
| --- | --- |
| ![検索待ち · 10 万冊](../filter-pending.png) | ![反映後 · 2 万件](../filter-applied.png) |

ホストコマンドやリストへの追加で使う入力欄、`inspect`、並べ替え、スクロールは同期処理です。ベンチマークの `deferred_edit` は入力をキューに入れる時間、`longest_poll_per_search` は検索ごとに最も時間のかかった `poll_filters` 呼び出しを計測します。結果が表示されるまでの時間は含みません。

### 検索結果の位置で選択する

最初のコマンドはサンプルを 2 万冊に絞り込み、ページ数で並べ替えてから末尾と先頭を順に選択します。`@catalog:index:0` は現在の並び順で最初の検索結果を選びます。特定の本が検索結果に含まれている場合は `@catalog:select:104` のように ID で指定できます。

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

次のコマンドは検索、隣のページへの移動、Home と End の交互操作を計測します。初期化と描画を除いた処理時間の中央値と 95 パーセンタイル値をマイクロ秒で表示します。隣のページは読み込み済みの行を起点に検索します。遠くのページに移動すると多数の行を走査する場合があります。

### FTS5 で蔵書の索引を作る

FTS5 の trigram トークナイザーに対応した SQLite を使います。ビューアーを閉じてから、先ほどの 8 冊に索引を作ります。最後の 2 行はそれぞれ単独で実行できます。多言語の書名を検索したり、同じ 10 万冊で索引作成前後の性能を比較したりできます。

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

出力に `search FTS5 trigram` と表示された場合は索引が使われています。小文字に変換した後で Unicode 文字が 3 文字以上あれば、連続する文字列を索引で検索します。引用符、`*`、`OR` もそのまま照合します。短い語や関連先の項目を含む検索では各行を走査します。

最初に `index` を実行して索引を有効にします。以降、Rattle Native で行を追加、編集、削除すると、同じトランザクション内で索引も更新されます。コレクション全体を置き換える場合は全行を処理します。

外部から書き込むと、対象のコレクションの索引が無効になります。ページ表示のデスクトップビューアーを開き直すと、無効になった索引だけをバックグラウンドで再作成します。再作成中や失敗時も各行を走査して検索できます。`inspect` は修復を行いません。すべての索引を手動で再作成するには `index` を実行します。

次の例では、10 万冊の一時的な蔵書データを外部から変更します。ウィンドウで `Repaired` と入力すると、番号 502 の本だけが表示されます。

```sh
./rattle-native demo-paging --repair
```

## 画面を配布する

`cargo build --locked` を実行し、`target/debug/rattle-native` とバンドルを、必要なネイティブライブラリが入った互換性のあるデスクトップ環境にコピーします。両ファイルを置いたディレクトリで `./rattle-native run tailwind.tsx.rshb` を実行してください。

[はじめに](README.md)
