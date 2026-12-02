# 프레임 간격 측정 보조 스크립트 (2026-12-02)

측정 기록은 [reference/frame-pacing.md](../../reference/frame-pacing.md).

- `frame-log-stats.py <frames.csv>...` — `RBMS_FRAME_LOG` 로 남긴 프레임 로그를 화면(stage)별로 요약한다: 프레임률, 가장 나쁜 0.5초 구간, 간격 분위, 열별 분위.
- `metal-hud-intervals.py <stderr 로그>...` — `MTL_HUD_ENABLED=1 MTL_HUD_LOG_ENABLED=1` 로 실행한 앱의 표준 오류에서 `metal-HUD:` 줄을 읽어, macOS 가 보고한 표시 간격의 분포와 GPU 시간을 낸다. 주사 주기 격자(8.33ms 의 배수)에 붙은 묶음은 `C`, 떨어진 묶음은 `D` 로 표시한다.

## 실행 예

```bash
RBMS_FRAME_LOG=/tmp/frames.csv MTL_HUD_ENABLED=1 MTL_HUD_LOG_ENABLED=1 \
  /Applications/R-BMS.app/Contents/MacOS/rbms-player 2> /tmp/hud.log
python3 docs/utils/2026-12-02-frame-pacing/frame-log-stats.py /tmp/frames.csv
python3 docs/utils/2026-12-02-frame-pacing/metal-hud-intervals.py /tmp/hud.log
```

- 프레임 로그는 앱을 닫을 때 한 번에 쓰인다. 강제 종료하면 남지 않는다.
- Game Mode 는 앱 번들을 전체 화면으로 띄웠을 때만 켜진다. 켜졌는지는 `xcrun gamepolicyctl game-mode status`.
- 2026-12-02 측정에서는 실행을 자동으로 끝내고 창을 4K 120Hz 모니터에 고정하려고 임시 환경 변수(`RBMS_FRAME_TEST*`)를 넣은 빌드를 썼다. 그 코드는 커밋하지 않았다.
