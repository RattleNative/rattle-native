# Rattle Native · 시작하기

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native는 네이티브 데스크톱 앱을 위한 실험적 프레임워크입니다. TSX로 UI를 작성하고 Rattle로 컴파일한 다음 생성된 `.rshb` 파일을 Rust로 실행합니다. 컴파일러는 `@rattlenative/core`와 `@rattlenative/ui`를 로컬에서 찾습니다. 기존 프로젝트에서는 `./rsh`, `rsh`, `rsh/ui`를 계속 사용할 수 있습니다.

`./rattle-native` 대신 짧은 명령어 `./rtn`을 사용할 수 있습니다. 두 명령어는 같은 인수를 받습니다. 환경 변수는 `RTN_*`을 우선합니다. 예를 들어 `RTN_RENDERER`가 설정되지 않은 경우에만 `RSH_RENDERER`를 읽습니다.

[TSX, 컴포넌트, 데이터](tsx.md)

## 개발 환경 준비

x86-64 Linux에서 먼저 `../rattle/rattle`에 Rattle을 빌드하세요. Bazel 9.3.1, 에디션 2024를 지원하는 Rust 도구 모음, Node.js, npm, `pkg-config`와 SDL3, Pango, Cairo, SQLite 개발 패키지를 설치합니다. 아래 명령은 저장소 최상위 디렉터리에서 실행하세요.

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

실행 스크립트는 `../rattle/rattle/build/bazel`을 우선 사용합니다. 다른 경로는 `BAZEL`로 지정할 수 있습니다. 첫 빌드에는 몇 분이 걸릴 수 있습니다. npm 패키지는 TSX에만 필요합니다. 창을 열려면 그래픽 환경과 표시할 언어를 지원하는 글꼴이 필요합니다.

## 첫 화면 실행

`./rattle-native`로 프로젝트의 실행 스크립트를 호출합니다. 화면이 없는 환경에서도 첫 번째 명령으로 초기 상태와 각 동작의 결과를 확인할 수 있습니다.

```sh
./rtn inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![진행 중인 카드가 한 장 있는 디자인 보드](../board.png)

[보드](../../examples/board.rsh)에서 **Finish**를 클릭하면 카드가 완료 열로 이동합니다. `@toggle`을 한 번 더 실행하면 카드가 원래 위치로 돌아옵니다.

## TSX 화면 편집

첫 번째 명령은 [점수판](../../examples/tailwind.tsx)에서 Violet에 2점, Mint에 1점을 더합니다. 두 번째 명령은 새 창을 열고 파일 변경을 감지합니다.

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

점수를 1점 올린 뒤 `bg-violet-100`을 `bg-amber-100`으로 바꾸고 저장하세요. 점수는 유지되고 배경색이 바뀝니다. 타입 오류가 발생해도 마지막으로 빌드에 성공한 화면을 계속 사용할 수 있습니다.

## 도서 10만 권 탐색

Python 3을 설치한 뒤 둘 중 하나를 실행하세요. 명령을 실행할 때마다 별도의 임시 SQLite 데이터베이스가 생성되고 종료 시 삭제됩니다. 첫 번째 명령은 [도서 목록](../../examples/paged.tsx)을 엽니다. 두 번째 명령은 터미널에서만 실행됩니다.

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

표에 포커스를 두고 End 키를 누르면 마지막 8개 행이 나타납니다. 터미널에서 `page 99992..100000 of 100000 (8 resident)`을 확인하세요. 쪽수로 정렬해도 ID 100000이 선택된 상태로 유지됩니다. 이어서 `099999`를 검색하면 한 권만 표시됩니다.

![마지막 도서 8권과 선택된 ID 100000](../paged.png)

## Cargo 및 Bazel 의존성

Cargo 패키지와 Bazel 모듈 이름은 `rattle_native`입니다. 기존 `use rsh::…` 구문을 유지하려면 `Cargo.toml`의 `rsh` 의존성에 `package = "rattle_native"`를 추가하세요. `@rsh//…` 레이블을 유지하려면 `bazel_dep(name = "rattle_native", repo_name = "rsh")`를 사용하고 재정의 설정의 모듈 이름도 변경하세요.

실행 스크립트는 `//compiler:rtnc`를 사용합니다. 기존 스크립트에서는 계속 `//compiler:rshc`를 빌드해 `bazel-bin/compiler/rshc`에서 동일한 컴파일러를 실행할 수 있습니다.

[설정 예시](../../README.md#cargo-and-bazel-dependencies)

## 변경 사항 검증

첫 번째 명령은 컴파일러와 런타임을 테스트합니다. 두 번째 명령은 TypeScript 타입, 두 TSX 엔진, 예제를 검사합니다.

```sh
./rattle-native test
npm test
```

창을 열지 않고 텍스트 클리핑을 확인하려면 `cargo test --locked --no-default-features --features software-drawing`을 실행합니다. [그리기 벤치마크](../software-drawing.md)는 처음 그린 뒤 스크롤 위치를 고정하고 너비 18픽셀인 영역을 반복해서 그리는 시간을 측정합니다.

[트리 업데이트 증명](../../diff/proofs/Lib.antt)은 패치를 적용하면 목표 트리가 복원된다는 것을 보입니다. Rust 이벤트 처리, 화면 그리기, SQLite 쿼리는 별도의 테스트로 확인합니다.

[TSX, 컴포넌트, 데이터](tsx.md)

## 라이선스

Rattle Native는 [Apache License 2.0](../../LICENSE)에 따라 배포됩니다.
