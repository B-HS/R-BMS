# 앱을 닫을 때 `Surface[Id(0,1)] does not exist` 패닉 (받아 놓은 이미지가 서피스보다 늦게 해제됨)

최종 갱신 2026-12-02 · 상태: 수리함

## 대상 파일

- `apps/rbms-player/src/gpu/present.rs` (`Came`, `Presenter`)
- `apps/rbms-player/src/gpu/mod.rs` (`Target::Window` 의 필드 순서)

## 증상

- `event_loop.exit()` 로 끝나는 종료(Esc 로 나가기 등)에서 메인 스레드가 패닉하고 종료 코드가 101 이다. 2026-12-02 측정 실행 대부분에서 났다. macOS 메뉴·Dock 의 종료는 이벤트 루프 안에서 프로세스가 끝나 이 경로를 지나지 않는다.
- 역추적: `drop(App)` → `drop(Gpu)` → `drop(Presenter)` → `drop(Receiver<CurrentSurfaceTexture>)` → `SurfaceTexture::drop` → `wgpu_core::registry::Registry::get` 패닉.
- 기록 저장은 그 전에 끝나므로(`wind_down`) 잃는 것은 없다.

## 원인

- 표시 스레드는 닫히는 중에도 요청받은 이미지를 받아 채널에 넣는다. 이벤트 루프는 그것을 가져가지 않는다.
- `Target::Window` 의 필드가 `surface` 가 `presenter` 보다 먼저 해제되는 순서였다. 채널에 남은 이미지는 `presenter` 와 함께, 서피스가 사라진 뒤 해제됐다.
- wgpu 29.0.4 는 서피스 텍스처를 해제할 때 서피스를 찾고, 없으면 패닉한다.
- 수직동기에서는 이미지 요청이 거의 항상 대기 중이라 닫을 때 남는 이미지가 흔했다. 이번 변경 이전부터 있던 결함이다.

## 수리

- 채널로 건너가는 이미지가 서피스를 붙든다(`Came { image, arrival, _chain }`, 이미지가 먼저 해제됨).
- `Target::Window` 의 필드를 해제 순서대로 적었다: 손에 든 이미지, 표시 스레드, 서피스, 창.

## 확인

- 단위 테스트 `an_image_never_taken_is_let_go_of_before_its_surface`.
- 실창 종료 3회 모두 종료 코드 0(고치기 전에는 101).
