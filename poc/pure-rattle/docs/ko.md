# Pure Rattle Desktop

Rattle로 다국어 인사말과 카운터를 표시하는 독립 실험입니다. 600 × 420 창에서 **Add one**을 누르면 숫자가 1씩 증가하고 창을 닫으면 값이 사라집니다. TSX와 기존 Rust 런타임을 사용하지 않으며 앱 데이터에 접근하지 않습니다.

x86-64 Linux 데스크톱에 Bash, C 컴파일러, pkg-config, SDL3, PangoCairo 및 Cairo 개발 파일과 Noto Sans CJK 글꼴을 준비하세요. 빌드가 끝난 `../rattle/rattle`에 `build/rattle`과 `build/stage5`가 있어야 합니다. 다른 경로는 `RATTLE_ROOT`에 절대 경로로 지정하세요. 저장소 루트에서 실행합니다.

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

`./poc/pure-rattle/test.sh`는 별도의 Wayland 세션을 시작합니다. Sway, grim, wayland-scanner, Wayland 클라이언트 개발 파일, binutils, Python 3, ImageMagick 7도 필요합니다. 프로토콜 파일을 찾지 못하면 `POINTER_XML`에 `wlr-virtual-pointer-unstable-v1.xml`의 절대 경로를 지정하세요.

테스트는 누락된 글리프, 버튼 바깥 클릭, 두 번의 증가 및 정상 종료를 확인합니다. 화면 캡처, 로그 및 링크 정보는 `out/pure-rattle/test.*`에 남습니다. 화면 차이는 452 × 114 카운터 영역에 한정되지만 SDL 내부에서는 더 넓은 범위를 갱신할 수 있습니다.

컴파일러에는 Rust로 빌드한 AnTT가 포함됩니다. 앱은 Rattle 표준 라이브러리와 C ABI를 사용하며 SDL 이벤트 공용체만 C로 읽습니다. 독립 링크에는 `--unproved`가 필요하며 이 실험에는 형식 증명이 없습니다. 심벌 검사만으로 모든 간접 의존성의 구현 언어를 판별할 수는 없습니다.
