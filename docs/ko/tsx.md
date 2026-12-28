# Rattle Native · TSX, 컴포넌트, 데이터

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[시작하기](README.md)

## 입력란 간 상태 공유

[Mirror](../../examples/mirror.tsx)의 입력란 두 개는 하나의 문자열 시그널에 연결됩니다. 한쪽을 편집하면 다른 입력란과 레이블도 갱신됩니다. 고정된 `key`를 사용하면 명령줄에서 각 컨트롤을 지정할 수 있습니다.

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

출력에 `Result • Hello`가 나타난 뒤 값이 비워지는지 확인하세요. 시그널은 모듈 최상위에 선언합니다. 두 팀의 합계처럼 다른 값에서 계산할 때는 `computed`를 사용합니다.

## TSX와 Tailwind 컴파일

기본 타입 검사기는 `tsgo`입니다. `RTN_TS_ENGINE=tsrs`를 설정하면 Rust 이식 버전을 사용해 볼 수 있습니다. 두 엔진 모두 빌드할 때 Node.js를 사용합니다. 생성된 DSL을 확인한 후 번들을 빌드하고 직접 열어 보세요.

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

`className`에는 정적 문자열을 사용하고 색상은 [theme.css](../../tsx/theme.css)에 정의합니다. 지원되는 Tailwind 클래스는 네이티브 스타일로 변환됩니다. 지원하지 않는 클래스가 있으면 빌드가 실패합니다. 실행할 때 브라우저, JavaScript, GPUI는 필요하지 않습니다.

소프트웨어 렌더링 창에서 [Tailwind 시맨틱 색상](../../README.md#semantic-tailwind-colors)을 사용해 보세요. 두 명령에 모두 `--theme-pair`를 추가하고 F6을 누르면 배경, 텍스트, 버튼과 입력란 테두리 색상이 바뀝니다. `bg-[#0f766e]`처럼 직접 지정한 색상은 유지됩니다.

[Studio notes](../../README.md#styled-controls-in-the-software-window)에서 `@rattlenative/ui`의 Button, Input, Card, Badge를 사용해 보세요. `--disabled=clear`를 지정하면 비활성 버튼을 확인할 수 있습니다. 제목 입력란에 여러 줄을 붙여 넣으면 오류를 나타내는 테두리가 표시됩니다.

[레이아웃 예제](../../README.md#responsive-rows-and-measured-labels)의 창 크기를 바꿔 보세요. 너비가 고정된 버튼 옆에서 입력란이 남은 공간을 채웁니다. 행 안에서 세로로 가운데 정렬하려면 `items-center`를, 오른쪽으로 정렬하려면 `justify-end`를 사용하세요. `--measure`를 지정하면 `w-fit`이 빌드 시 고정된 레이블의 너비를 측정합니다. 동적 텍스트는 너비를 유연하게 유지하세요.

[현장 노트](../../examples/wrap.tsx)에서는 너비가 부족하면 `flex-wrap`이 버튼을 다음 줄로 옮깁니다. 창 크기를 바꾸기 전에 Shift+Tab을 눌러 포커스가 버튼을 따라가는지 확인하세요. Text를 한 줄로 표시하려면 `truncate`를, 줄 수를 제한하려면 `line-clamp-1`부터 `line-clamp-6`까지 사용하세요. 소프트웨어 렌더링 창은 지정한 줄 수만큼 공간을 확보하고 원문을 유지합니다.

[여행 일지](../../examples/flex.tsx)에서 Row의 여유 공간을 나눌 때 `flex-1`은 콘텐츠 너비 0에서, `grow`는 지정한 너비에서 시작합니다. 배지의 너비를 유지하려면 `shrink-0`을 사용하세요. 대화형 창은 `h-auto`를 지정한 Text의 높이를 가용 너비에 맞춰 측정합니다. `line-clamp-4`와 함께 사용하면 요약이 내용에 따라 한 줄에서 네 줄까지 늘어납니다.

[스프린트 개요](../../examples/grid.tsx)에서 `grid-cols-1 sm:grid-cols-2 md:grid-cols-3`은 창 너비가 640 논리 픽셀에 이르면 2열로, 768에 이르면 3열로 전환합니다. 640에서는 `sm:col-span-full`로 마지막 카드가 한 행을 채우고, 768에서는 `md:col-span-1`로 앞의 두 카드와 나란히 놓입니다. 메모를 입력한 뒤 창 크기를 바꿔 입력 내용과 포커스가 유지되는지 확인하세요.

[팀 작업 공간](../../examples/shell.tsx)에서 소식을 입력하고 창 너비를 768 논리 픽셀까지 늘리세요. 도구 모음(`md:hidden`)이 사라지고 사이드바(`hidden md:flex`)가 나타납니다. **Preview**를 선택한 다음 창을 좁히고 **Draft**를 선택하면 입력한 내용을 이어서 편집할 수 있습니다. 배지는 `hidden sm:block`으로 너비가 640 이상일 때 표시됩니다. 숨겨진 항목은 공간을 차지하지 않으며 Tab 키로 이동할 때도 건너뜁니다.

[프로젝트 받은 편지함](../../examples/inbox.tsx)을 열 때 [소프트웨어 렌더링 창](../../README.md#styled-task-inbox) 실행 명령에 `--demo-rows=10000` 옵션을 추가하세요. `10000`을 검색해 일치하는 작업을 삭제한 다음 **New task**에 `Review 10000`을 입력하고 Enter를 누르세요. F6을 누르면 테마가 바뀝니다. 행 간격은 `gap-3`으로, 행 안쪽 여백과 모서리의 둥글기는 `item`으로 지정합니다. 창을 닫으면 변경 사항이 사라집니다.

폼을 계속 표시하려면 `rattle-window` 명령에 `--scroll-area=queue`를 추가하세요. 입력란을 선택하기 전에 End를 누르면 10,000번째 작업이 표시됩니다. 맨 위로 돌아가지 않고도 검색할 수 있습니다.

[작업 탐색기](../../examples/streams.tsx)에서는 각 목록을 `@rattlenative/core`의 [ScrollArea](../../README.md#independent-lists-with-scrollarea)로 감쌉니다. 열의 남은 공간은 `flex-1`으로 채우고 고정 높이는 `h-32`로 지정할 수 있습니다. 양쪽을 따로 스크롤한 후 **Summary**를 열고 **Back to lists**로 돌아오면 각 키에 저장된 위치가 복원됩니다. 검색은 오른쪽에만 적용되고 체크 상태는 양쪽에 반영됩니다.

[도서 탐색기](../../examples/book-grid.tsx)에서는 `paging="sqlite"`를 설정한 `DataTable` 하나를 `ScrollArea`로 감쌉니다. `visibleRows`로 고정 헤더 아래에 여덟 행을 표시합니다. [소프트웨어 렌더링 창](../../README.md#paged-books-with-scrollarea)을 열 때마다 테스트용 도서 10만 건을 복사합니다. 제목이나 페이지 수를 클릭한 뒤 Enter로 저장하거나 Esc로 취소하세요. 저장한 변경은 **Undo**로 실행 취소하고 **Redo**로 다시 실행할 수 있습니다.

[학습 기록](../../examples/session-grid.tsx)에서 [방향키](../../README.md#keyboard-navigation-in-a-paged-table)로 셀 사이를 이동하세요. Enter로 **Minutes** 편집을 시작하고 다시 Enter를 눌러 저장합니다. **Session ID**는 읽기 전용입니다. Tab으로 검색창에 이동한 뒤 `Day 07`을 입력하면 숨겨진 날짜 필드로 검색할 수 있습니다.

열 머리글을 클릭해 정렬하거나 경계선을 드래그해 양쪽 열의 너비를 조정하세요. [여러 셀에 붙여넣기](../../README.md#sorting-and-pasting-a-range)를 하려면 드래그하거나 Shift와 방향키로 범위를 선택한 뒤 Ctrl+V를 누르세요. 각 행에서 편집할 수 있는 열마다 값을 하나씩 입력하고 탭으로 구분합니다. Ctrl+Z로 한 번에 실행 취소할 수 있습니다.

셀에 포커스가 있을 때 Shift를 누른 채 Page Up, Page Down, Home 또는 End를 누르면 여러 페이지에 걸쳐 선택할 수 있습니다. Ctrl+A로 조건에 맞는 모든 행을 선택합니다. Ctrl+C는 읽기 전용 열을 포함해 표시된 열의 값을 TSV 형식으로 복사합니다. 1,024행 또는 1 MiB를 초과하면 클립보드 내용이 그대로 유지됩니다. 한 번에 최대 32행까지 선택해 붙여넣을 수 있습니다.

열 머리글의 **−** 버튼을 클릭하거나 Ctrl+H를 눌러 열을 숨깁니다. **Show all** 버튼을 클릭하거나 Ctrl+Shift+H를 누르면 모든 열이 다시 표시됩니다. 복사하거나 붙여넣을 때 숨긴 열은 건너뜁니다. 열을 숨기면 해당 열의 정렬과 필터도 해제됩니다.

열이 9개인 [Project tracker](../../README.md#reordering-and-pinning-columns)에서 사용해 보세요. 열 머리글을 드래그하거나 Ctrl과 왼쪽 또는 오른쪽 방향키를 함께 누르면 같은 영역 안에서 열을 이동할 수 있습니다. Ctrl+P로 현재 열을 고정하거나 해제합니다. 왼쪽에 최대 3개 열을 고정할 수 있습니다. Shift를 누른 채 마우스 휠을 돌리거나 하단 스크롤 막대를 드래그하면 열 단위로 이동합니다. 화면 밖으로 이동한 선택 열도 복사됩니다.

데모 창은 [배치 저장과 복합 필터](../../README.md#saving-a-layout-and-combining-filters)를 지원합니다. 같은 데모를 다시 열면 열 순서, 표시 여부, 고정 상태와 너비가 복원됩니다. Ctrl+Shift+R로 배치를 초기화합니다. 검색어, 정렬 기준, 필터 값은 저장되지 않습니다.

데모에서는 검색, 정렬, 필터링이 백그라운드에서 실행됩니다. **Loading…** 이 표시되는 동안에는 이전 결과와 행 수가 유지됩니다. 계속 입력하면 새 검색으로 바뀌고 Esc를 누르면 검색이 취소됩니다. 결과가 갱신된 후에 행을 편집하세요.

전체 검색은 입력을 120밀리초 동안 멈추면 시작됩니다. Enter 키를 누르면 남은 대기 시간을 건너뜁니다. 문자를 조합하는 중이라면 먼저 입력을 확정하세요.

Page Down을 여러 번 누르면 스크롤 방향의 행을 미리 읽습니다. 페이지를 불러오는 동안에도 휠이나 탐색 키로 이동할 위치를 바꿀 수 있습니다. Esc를 누르면 이동이 취소됩니다.

End를 누른 다음 Page Up을 누르면 필터링된 결과의 끝에서부터 이전 페이지를 볼 수 있습니다. [페이지 이동 벤치마크](../../format/README.md#measuring-table-paging)로 미리 읽기가 완료된 비율과 페이지 로딩 시간을 측정할 수 있습니다.

[SQLite 페이지 분석 도구](../../format/README.md#profiling-sorted-sqlite-pages)는 정렬 쿼리가 첫 행을 반환하는 데 걸리는 시간과 한 페이지를 채우기 위해 읽은 후보 행 수를 보여 줍니다.

[숫자 필터 벤치마크](../../format/README.md#measuring-numeric-filters)는 새 연결에서 숫자 조건을 처음 적용할 때와 이후에 임곗값을 변경할 때 걸리는 시간을 따로 측정하고 별도의 SQL 쿼리로 결과를 검증합니다.

[검색 결과 첫 페이지 벤치마크](../../format/README.md#measuring-the-first-search-page)는 전체 검색에서 결과 수를 세는 동안 찾은 행을 첫 페이지에 다시 사용할 수 있는 조건을 확인합니다.

원래 순서로 한두 글자를 검색할 때는 모든 행을 검사하고 일치하는 첫 번째 블록의 행만 표시용으로 구성합니다. [짧은 검색어 벤치마크](../../format/README.md#measuring-short-searches)는 텍스트 캐시를 켰을 때와 껐을 때의 검색 지연 시간과 프로세스 전용 메모리 사용량을 비교합니다. 기본 설정에서는 캐시가 꺼져 있습니다.

[캐시 정책 비교](../../format/README.md#comparing-cache-policies)에서는 첫 번째 검색 시 생성하는 방식, 두 번째 검색 시 생성하는 방식, 행 수와 소문자로 변환한 텍스트 크기, 캐시 용량 한도에 따라 `auto`가 생성 시점을 결정하는 방식을 테스트합니다.

[짧은 검색어 부하 테스트](../../format/README.md#stress-testing-short-searches)는 긴 텍스트, 숨긴 열, 연속 편집과 캐시 한도에 도달한 후의 행 단위 검색을 검증합니다.

`RTN_TABLE_TEXT_CACHE=incremental`을 설정하면 [실험적 캐시](../../format/README.md#incremental-updates-after-a-save)가 셀 하나의 변경을 저장하거나 실행 취소 또는 다시 실행한 후 해당 행만 갱신할 수 있습니다.

[일괄 편집 벤치마크](../../format/README.md#chunked-updates-after-a-paste)는 10만 행의 데이터에서 32개 행 붙여넣기, 실행 취소, 다시 실행을 통해 `RTN_TABLE_TEXT_CACHE=chunked`와 다른 캐시 갱신 방식을 비교합니다. `chunked` 모드에서는 행 ID와 오프셋을 하나의 배열에 저장합니다. 각 블록은 최대 256개 행을 포함하며 별도의 텍스트 버퍼를 사용합니다.

[캐시 비교 테스트](../../format/README.md#comparing-batch-cache-policies)는 긴 텍스트, 여러 유형의 필드, 8 MiB 한도 부근의 동작을 확인합니다. 일부 테이블은 두 캐시 구조 중 하나를 사용할 때만 한도 안에 들어갑니다.

`RTN_TABLE_TEXT_CACHE=adaptive`를 설정하면 실험적인 자동 선택 기능을 사용할 수 있습니다. 블록 방식을 우선 사용하고 단일 버퍼 방식만 한도에 맞으면 해당 방식을 사용합니다. 두 방식 모두 한도를 넘으면 캐시 없이 검색합니다. 기본 동작은 그대로입니다. 블록 캐시를 만들 때는 최대 128 KiB의 임시 버퍼 하나를 재사용하고 스캔이 끝나면 해제합니다.

[행 길이 실험](../../format/README.md#row-length-distributions)에서는 평균 길이가 같고 분포가 다른 데이터로 단일 버퍼와 블록 방식의 메모리 사용량과 검색 시간을 비교합니다.

[검색 및 편집 실험](../../format/README.md#search-and-edit-histories)에서는 처음으로 여러 행을 편집할 때 단일 버퍼에서 블록 방식으로 전환하는 비용을 측정합니다. 이 전환은 테스트 빌드에서만 일어납니다.

`adaptive`에서는 실행 취소와 다시 실행을 포함해 [여러 커밋의 변경 사항을 모아](../../format/README.md#combining-committed-row-ids) 서로 다른 행을 최대 32개까지 한 번에 갱신합니다. 롤백해도 이전 커밋에서 대기 중이던 변경 사항은 유지됩니다. 대상이 33개 행에 이르면 다시 불러옵니다.

[캐시 장시간 테스트](../../format/README.md#long-running-cache-sessions)는 하나의 테이블 세션에서 편집, 실행 취소, 다시 실행, 읽기 연결 교체를 반복하며 메모리 사용량을 추적합니다. `--baseline`을 지정하면 두 `adaptive` 빌드의 실행 순서를 바꿔 가며 검색마다 캐시 사용 방식과 확보한 바이트 수가 일치하는지 확인합니다.

[읽기 연결 메모리 테스트](../../format/README.md#measuring-sqlite-reader-memory)는 새 SQLite 읽기 연결을 열기 전에 이전 연결이 닫히는지 확인합니다.

Linux에서는 페이지가 준비되면 창에 즉시 알림을 보냅니다. [입력 지연 테스트](../../format/README.md#measuring-input-to-presentation)에서는 키 입력이나 마우스 휠 이벤트를 받은 시점부터 컴포지터가 페이지를 표시할 때까지 걸리는 시간을 측정하고 16밀리초 간격으로 폴링할 때와 비교합니다.

[창 캐시 비교 테스트](../../format/README.md#comparing-cache-policies-in-a-window)는 기본 설정과 `adaptive`에서 화면 표시 지연 시간과 프로세스 전용 메모리 사용량을 측정합니다. 첫 검색과 두 번째 검색, 연속 입력, 32행을 붙여넣고 실행 취소와 다시 실행을 마친 뒤의 검색을 비교합니다.

[검색 횟수 비교 테스트](../../format/README.md#comparing-search-frequency)에서는 새 창마다 짧은 문자열을 한 번, 두 번 또는 세 번 검색하여 기본 설정과 `second`, `adaptive`를 비교합니다. FTS5만 사용하는 경우도 별도로 측정합니다.

[다중 창 테스트](../../format/README.md#measuring-memory-across-open-windows)는 창을 1개, 4개, 8개, 16개 열었을 때 메모리 사용량과 검색 지연 시간을 비교합니다. 창이 여러 개일 때는 절반을 닫고 남은 창에서 다시 검색한 뒤 모든 테스트 프로세스가 종료되는지 확인합니다.

[8 MiB 캐시 한도 테스트](../../format/README.md#testing-the-8-mib-cache-limit)는 다국어 텍스트를 사용해 블록 저장과 단일 버퍼 저장, 한도 초과 시 스캔으로 전환하는 동작, 창을 닫은 후의 메모리 사용량을 확인합니다. 소문자 변환으로 1바이트가 늘어 블록 할당이 한도를 넘는 경우도 포함합니다.

[할당기 테스트](../../format/README.md#measuring-retained-allocator-pages)는 캐시 생성에 실패한 후 모든 블록이 해제되었는지 확인합니다. Rattle이 계속 사용 중인 할당량, SQLite 메모리 사용량, 각 할당기가 반환할 수 있는 전용 메모리 페이지를 따로 측정합니다.

[메모리 반환 실험](../../format/README.md#timing-a-single-release-on-cache-overflow)에서는 캐시 한도를 초과할 때 사용하지 않는 메모리를 한 번만 반환하고 첫 검색과 이후 검색의 지연 시간과 메모리 사용량을 측정합니다.

[빌드 비교](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery)에서는 메모리 반환과 빌드 차이의 영향을 구분하고 블록 캐시 생성에 실패한 후 다음 검색에서 단일 버퍼 캐시를 만들 수 있는지 확인합니다.

[검색 작업 스레드 실험](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build)에서는 캐시 생성에 실패한 뒤 현재 스냅샷에서 이후 검색이 모두 스캔을 필요로 할 때만 사용하지 않는 메모리를 한 번 반환하는지 확인합니다. 단일 버퍼 캐시로 재시도할 수 있으면 메모리를 유지합니다.

[다중 창 동시 검색 테스트](../../format/README.md#concurrent-window-searches-under-memory-pressure)는 창 4개 또는 8개에서 검색을 동시에 시작하고 평상시와 메모리 압박이 있을 때의 메모리 사용량과 결과가 표시되기까지 걸리는 시간을 측정합니다.

[메모리 한도별 반복 검색 테스트](../../format/README.md#repeated-searches-at-different-memory-limits)는 동일한 환경에서 창 8개로 각각 9번 연속 검색합니다. 메모리 할당량을 세 단계로 조정한 결과를 소프트 한도를 설정하지 않은 경우와 비교합니다.

[메모리 할당량 고정 테스트](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance)는 두 가지 데이터 크기에 대해 창 2개, 4개, 8개에서 검색 성능을 비교합니다. 예상 크기가 한도를 넘어 캐시 생성을 건너뛴 경우와 생성 도중 한도에 도달한 경우를 구분합니다.

[첫 검색 진단](../../format/README.md#diagnosing-the-first-search)은 같은 바이너리를 반복 실행해 소요 시간의 편차를 확인합니다. 이후 별도의 측정용 바이너리로 SQLite 읽기, 캐시 구성, 메모리 해제 시간을 각각 측정합니다.

[SQLite 스캔 방식 비교](../../format/README.md#comparing-sqlite-scan-plans)에서는 결과 순서, 필드 검증, 취소 동작을 확인한 뒤 전체 테이블 스캔 후 정렬에 드는 비용을 측정합니다.

[일치하는 행만 정렬하는 실험](../../format/README.md#sorting-only-matching-rows)에서는 세 가지 읽기 방식을 비교하고, 일치하는 행이 많거나 캐시를 재사용할 때 스캔 동작을 확인합니다.

[위치 비트맵 실험](../../format/README.md#dense-searches-with-a-position-bitmap)에서는 일치하는 행이 많을 때의 검색과 첫 페이지의 정렬 순서를 테스트하고 10만 행의 메모리 사용량을 확인합니다.

[세 구간 표본 추출 실험](../../format/README.md#selecting-a-scan-with-three-samples)에서는 첫 검색에서 한 번의 스캔으로 캐시를 만들 수 있는 조건과 추정이 빗나갔을 때의 동작을 확인합니다.

Shift를 누른 채 열 머리글을 클릭하거나 Ctrl+Shift+S를 누르면 정렬 기준 추가, 내림차순 변경, 해제 순으로 전환됩니다. 숫자는 우선순위입니다. Ctrl을 누른 채 열 머리글을 클릭하거나 셀에서 Ctrl+F를 누른 뒤 문자열 일부나 정수 비교식(예시 `>=14`)을 입력하고 Enter를 누르세요. 모든 조건에 맞는 행만 표시됩니다. 빈 값으로 제출하면 해당 조건이 해제됩니다. 편집을 마친 후 Ctrl+Shift+F를 누르면 모든 열 필터가 해제됩니다.

## 키보드 탐색

[레이어 예제](../../examples/layers.tsx)에서 대화 상자 안의 메뉴를 사용해 보세요. [검색 예제](../../examples/search.tsx)에서는 Ctrl+K로 명령 팔레트를 엽니다. 기본 스타일이 적용된 컴포넌트는 `@rattlenative/ui`에서 가져옵니다.

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab과 Shift+Tab으로 포커스를 옮기고 방향키로 항목을 고른 뒤 Enter로 확정합니다. Escape는 맨 위 레이어를 닫습니다. 연결된 필드의 편집 내용은 그대로 남습니다. 취소할 때 변경 내용을 버리려면 초안용 시그널을 따로 두세요.

## Rust와 SQLite 연결

[프로젝트 관리 예제](../../examples/planner.tsx)는 `model`과 `relation`으로 작업을 프로젝트 및 태그에 연결합니다. `query`에서 `lookup`을 사용하면 각 작업의 ID를 유지하면서 프로젝트 이름을 표시할 수 있습니다.

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

타입이 지정된 Rust 명령은 `request`로 호출하고 특정 레코드는 `requestRow`로 처리합니다. Rust 스키마를 바꾼 뒤 `./rattle-native bindings`를 실행해 TSX 타입을 다시 생성하세요. 같은 데이터 디렉터리를 열면 저장한 레코드가 나타납니다.

## DataTable 페이지 이동

새 예제 디렉터리를 사용하세요. [쓰기 예제](../../examples/table.tsx)가 도서 8권을 불러오고 [페이지 조회 예제](../../examples/paged.tsx)가 같은 데이터베이스를 엽니다. 아래의 두 열 레이아웃을 시험하려면 조회 예제에서 표만 바꾸세요.

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

열 머리글을 클릭할 때마다 오름차순, 내림차순, 원래 순서로 전환됩니다. 값이 같으면 원래 순서를 유지합니다. Page Up과 Page Down으로 선택한 행을 옮길 수 있습니다. 휠로 스크롤해도 `bind`에 저장된 ID는 바뀌지 않습니다.

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

`paging="sqlite"`를 설정하면 SQLite가 전체 데이터를 필터링하고 정렬합니다. `count`는 일치하는 전체 건수를 반환합니다. 런타임은 표마다 `visibleRows`개 행만 보관합니다(1~32, 기본값 8). 부분 문자열 검색이나 큰 오프셋을 사용하면 많은 행을 스캔할 수 있습니다.

데이터는 `persist` 또는 `model`로 저장합니다. 페이지 단위로 조회하는 컬렉션에는 페이지 방식의 표와 `count`를 사용할 수 있습니다. 목록, 차트, 그 밖의 집계에는 기본 인메모리 모드를 사용하세요. 외부에서 데이터를 변경했다면 뷰어를 다시 여세요.

### 셀 편집

모든 열은 기본적으로 읽기 전용입니다. 편집할 원본 필드에 `editable: true`를 지정하세요. ID와 다른 테이블에서 가져온 필드는 읽기 전용으로 유지됩니다. 텍스트는 UTF-8 기준 최대 512바이트의 한 줄로, 숫자는 부호 있는 64비트 정수로 입력하세요.

`./rattle-native demo-paging`을 실행하고 책 제목이나 페이지 수를 두 번 클릭하세요. 행에 포커스를 두고 F2를 눌러도 됩니다. Enter를 누르거나 셀 밖을 클릭하면 저장됩니다. Tab을 누르면 저장한 뒤 같은 행에서 편집 가능한 다음 필드로 이동합니다. Esc를 누르면 현재 입력을 취소합니다. 유효성 검사에 실패하면 빨간 테두리 안의 값을 수정하거나 Esc를 누르세요.

다음 명령은 임시 데이터베이스에서 1번 책을 수정한 뒤 새 제목을 검색합니다. 페이지 수가 543인 책 한 권만 표시됩니다.

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![잘못 입력한 페이지 수가 수정할 수 있도록 남아 있는 모습](../paged-edit.png)

### 여러 행 붙여넣기와 실행 취소

도서 예제는 `required: true`로 공백뿐인 제목을 거부하고 `maxLength: 120`으로 제목을 유니코드 코드 포인트 120개까지 허용합니다. 512바이트 제한도 적용됩니다. 페이지 수는 `min: 1`과 `max: 5000`으로 설정하며 양 끝값을 포함합니다.

행에 포커스를 두고 Ctrl+V를 눌러 탭으로 구분한 데이터를 붙여넣으세요. ID와 저자는 건너뛰고 편집 가능한 열을 왼쪽부터 채웁니다. 각 행의 필드 수가 같아야 하며 모든 데이터가 이미 불러온 행에 들어가야 합니다. 유효성 검사나 데이터베이스 쓰기에 실패하면 전체 작업이 취소됩니다.

텍스트 편집을 마친 후 Ctrl+Z로 저장한 변경 사항을 한 번에 취소하고 Ctrl+Y 또는 Ctrl+Shift+Z로 다시 실행할 수 있습니다. 최근 32회의 저장 기록은 다시 로드하거나 종료하면 지워집니다. 새 변경 사항을 저장하면 다시 실행 기록이 삭제됩니다. 다음 Bash 예제에서는 세 행을 붙여넣고 취소한 뒤 다시 실행합니다.

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![두 번째 행의 페이지 수가 잘못되어 기존 데이터가 그대로 유지된 모습](../paged-batch.png)

`./rattle-native bench-paging --edits`를 실행하면 책 10만 권을 대상으로 FTS5 사용 여부에 따라 붙여넣기, 실행 취소, 다시 실행 시간을 비교할 수 있습니다. 각 시나리오는 `out/` 아래에 별도의 임시 데이터베이스를 만듭니다. 미리 4회 실행한 뒤 40회 측정한 중앙값과 95백분위수를 밀리초 단위로 CSV에 기록합니다. 초기화와 화면 그리기는 제외합니다. Linux에서는 배치 사이에 전체 프로세스의 상주 메모리(RSS)를 KiB 단위로 측정하고 CPU 할당을 기다린 시간의 비율도 추정합니다.

**데스크톱 쓰기 대기열(실험 기능)**. `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts`를 실행하면 임시 데이터로 시험할 수 있습니다. 기본값은 동기 저장입니다. `run`으로 연 SQLite 페이지 단위 테이블에서는 실행 중인 작업을 포함해 최대 8개까지 받고 대기열이 가득 차면 알립니다. 편집, 붙여넣기, 실행 취소, 다시 실행을 순서대로 처리하고 커밋에 성공할 때마다 표를 갱신합니다. 다른 입력은 대기열이 빌 때까지 기다릴 수 있습니다.

창을 닫을 때는 접수한 쓰기 작업이 끝날 때까지 기다립니다. 실패하면 창을 열어 두고 대기 중인 후속 작업을 취소합니다. Ctrl+S로 실패한 작업만 다시 시도하거나 Esc로 오류를 확인하고 초안으로 돌아가세요. 처리가 끝나면 창을 다시 닫으세요.

### 입력하면서 검색하기

`./rattle-native demo-paging`을 실행하고 `Rust`를 입력하세요. 주황색 밑줄은 아직 적용되지 않은 입력을 나타냅니다. 입력을 120밀리초 동안 멈추면 백그라운드 스레드가 읽기 전용으로 SQLite를 검색합니다. Enter 키를 누르면 남은 대기 시간을 건너뜁니다. 다시 입력하면 이전 검색이 취소됩니다. 표와 결과 건수는 함께 갱신되고, 실패하면 이전 필터와 결과가 유지됩니다.

| 검색 대기 중 · 도서 10만 권 | 적용 후 · 검색 결과 2만 건 |
| --- | --- |
| ![검색 대기 중 · 도서 10만 권](../filter-pending.png) | ![적용 후 · 검색 결과 2만 건](../filter-applied.png) |

호스트 명령이나 목록 추가에 쓰이는 입력란, `inspect`, 정렬, 스크롤은 동기 방식으로 동작합니다. 벤치마크의 `deferred_edit`은 입력을 대기열에 넣는 시간을, `longest_poll_per_search`는 검색마다 가장 오래 걸린 `poll_filters` 호출 시간을 측정합니다. 두 수치 모두 결과가 표시되기까지의 전체 시간과는 다릅니다.

### 검색 결과의 위치로 선택하기

첫 번째 명령은 예제에서 도서 2만 권을 추려 쪽수로 정렬한 다음 마지막 결과와 첫 결과를 차례로 선택합니다. `@catalog:index:0`은 현재 정렬 순서에서 첫 번째 결과를 선택합니다. 특정 도서가 검색 결과에 있으면 `@catalog:select:104`처럼 ID로 지정할 수 있습니다.

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

두 번째 명령은 검색, 인접 페이지 이동, Home과 End를 번갈아 누르는 동작의 처리 시간을 측정합니다. 초기화와 화면 그리기를 제외한 시간의 중앙값과 95번째 백분위수를 마이크로초 단위로 표시합니다. 인접 페이지는 이미 불러온 행에서 이어서 조회합니다. 멀리 이동하면 많은 행을 스캔할 수 있습니다.

### FTS5로 도서 색인 만들기

FTS5 trigram 토크나이저를 지원하는 SQLite를 사용하세요. 조회 창을 닫고 앞에서 불러온 도서 8권의 색인을 만듭니다. 마지막 두 명령은 각각 따로 실행할 수 있습니다. 다국어 도서명을 검색하거나 같은 도서 10만 권을 대상으로 색인 생성 전후의 성능을 비교합니다.

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

출력에 `search FTS5 trigram`이 표시되면 색인을 사용한 것입니다. 소문자로 변환한 검색어가 유니코드 문자 3개 이상이면 연속된 문자열을 색인으로 찾습니다. 따옴표, `*`, `OR`도 문자 그대로 검색합니다. 검색어가 짧거나 관련 테이블의 필드가 포함되면 행을 직접 검사합니다.

처음에 `index`를 실행해 색인을 활성화합니다. 이후 Rattle Native에서 행을 추가, 수정 또는 삭제하면 같은 트랜잭션에서 색인도 갱신합니다. 컬렉션 전체를 교체하면 모든 행을 처리합니다.

외부 프로그램이 데이터를 변경하면 해당 컬렉션의 색인이 무효화됩니다. 페이지 단위로 데이터를 표시하는 데스크톱 뷰어를 다시 열면 무효화된 색인만 백그라운드에서 다시 만듭니다. 작업 중이나 작업이 실패한 뒤에도 행을 직접 검사해 검색할 수 있습니다. `inspect`는 복구 작업을 건너뜁니다. 모든 색인을 수동으로 다시 만들려면 `index`를 실행하세요.

다음 예제에서는 책 10만 권이 담긴 임시 목록을 외부에서 수정합니다. 창에 `Repaired`를 입력하면 502번 책만 표시됩니다.

```sh
./rattle-native demo-paging --repair
```

## 화면 배포

`cargo build --locked`를 실행합니다. 필요한 네이티브 라이브러리가 설치된 호환 데스크톱 환경으로 `target/debug/rattle-native`와 번들을 복사하세요. 두 파일이 있는 디렉터리에서 `./rattle-native run tailwind.tsx.rshb`를 실행합니다.

[시작하기](README.md)
