# R-BMS 로드맵

최종 갱신 2026-12-25 · 대응 `v1.0.6`. 남은 일과 후보만 둔다. 끝난 일의 근거는 [PROCESS.md](PROCESS.md)와 [history/](history/)에 있다.

## 끝난 단계

| 때 | 내용 | 기록 |
| --- | --- | --- |
| 2026-09 | Phase A~H(정확성, 오디오, 구조, 판정, 스킨, 화면, DB·코스·연습), 스킨 시스템 | [Phase G](history/2026-09-16-phase-g-data-long-tail.md), [Phase H](history/2026-09-16-phase-h-minor-followups.md), [스킨](history/2026-09-17-skin-system-completion.md) |
| 2026-10 | Lua 스킨 호환, 웹 배포, 첫 게시(v0.1.4), 옵션 패널, 코스·단위, 다국어, 랭킹, NOTES RADAR | [Lua 스킨](history/2026-10-11-lua-skin-compat.md), [보관](history/2026-12-25-process-archive.md) |
| 2026-11 | AI 훈련곡과 대시보드, 기능 고도화 12건, 차트 차단 목록 | [PROCESS.md](PROCESS.md), [보관](history/2026-12-25-process-archive.md) |
| 2026-12 | v1.0.0, Duet 작업(v1.0.1~v1.0.4), v1.0.6 | [Duet](history/2026-12-25-duet-work.md), [PROCESS.md](PROCESS.md) |

## 남은 일

| 일 | 누가 | 기록 |
| --- | --- | --- |
| 온라인 대전 서버를 열고 두 컴퓨터로 점검 | 사용자 결정 뒤 | [Duet 기록 6절](history/2026-12-25-duet-work.md), [점검표](quality-assurance/2026-12-24-online-match-checks.md) |
| 2026-12-24 기능의 실기 | 사용자 | [테스트 부채](quality-assurance/2026-10-14-test-debt.md) 3.191~3.209 |
| 이전 기능의 실기(QA 3.20~3.29) | 사용자 | [수동 점검표](quality-assurance/2026-10-11-default-skin-manual-check.md) |
| FPS DISPLAY 가 TOP RIGHT 일 때 결과 화면의 IR 문구를 덮음 | 다음 수정 때 | [bug](bug/2026-12-25-connection-dot-covers-ir-line.md) |
| macOS 에서 약 10초에 한 번 프레임 하나가 늦음 | 원인을 찾지 못함 | 테스트 부채 3.188 |
| Windows 코드 서명 | 사용자(인증서) | [ci-release.md](ci-release.md) 3절 |

## 후보

- LAYOUT PICK 미리보기의 소리, 웹의 램프 반 쪼개기와 `EX-HARD` 표기, Windows·Linux 의 출력 지연 자동 조회.
- 곡 미러: 업로드 준비만 했고 보류 중이다([설계](plan/2026-10-23-song-mirror-prep.md)).
- 2026-12-24 에 고르지 않은 것: LR2 스킨, ASIO·WASAPI 독점, Windows 블루투스 보정, `/random` 입력.
