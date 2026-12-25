# 결과 화면의 IR 문구 끝 글자를 연결 표시가 가림 (2026-12-25)

상태: 고침(PR #31, v1.0.6 에 들어감). 1.0.4(`4e4631f`) 점검에서 발견.

## 증상

스킨으로 그린 결과 화면에서 오른쪽 위 IR 문구의 마지막 글자가 서버 연결 표시(작은 사각형)에 가린다. 확인한 문구는 `IR: 건너뜀 (AUTOPLAY 사용)` 이다. `IR: RANK #n` 도 같은 자리에 오른쪽 정렬로 그리므로 마지막 숫자가 가릴 수 있다(코드로 판단). 점수와 기록에는 영향이 없다.

## 재현

기본 스킨, 점수 서버 주소가 있는 상태에서 `rbms-player samples/preview-demo/autoplay-demo.bms --auto` 를 실행하고 결과 화면을 본다. 연결되면 초록, 아니면 빨간 사각형이다.

## 원인

두 자리가 따로 정해져 있었다. 1280x720 기준이다.

- 연결 표시: `apps/rbms-player/src/lib.rs` 의 `BUILT_IN_DOT_ORIGIN`(1258, 10), 크기 10. 스킨 위의 자리(`SKIN_DOT_ORIGIN`)는 선곡 화면에서만 쓴다.
- IR 문구: `apps/rbms-player/src/stage/result.rs` 의 `IR_OVER_SKIN_RIGHT`(1264)와 문구 뒤 어두운 띠(1270 까지).

## 해결

`IR_OVER_SKIN_RIGHT` 를 `BUILT_IN_DOT_ORIGIN` 에서 계산한다. 띠의 오른쪽 끝이 연결 표시보다 4 앞(1254), 글자의 끝은 1248 이다. 연결 표시를 옮기면 문구도 따라간다.

시험: `the_submission_line_over_a_skin_stops_short_of_the_connection_dot`. 고치기 전 코드에서 실패하는 것을 확인했다.

## 남은 것

FPS DISPLAY 를 TOP RIGHT 로 두면 FPS 판(`fps_overlay.rs`, 오른쪽 끝 1250, y 8~30)이 IR 문구의 첫 줄(y 12~32)을 덮는다. 전부터 그랬고 이번에 고치지 않았다. v1.0.5 앱에서 `fps_display` 를 `top_right` 로 두고 화면으로 확인했다(2026-12-25). 다른 자리로 두면 겹치지 않는다.
