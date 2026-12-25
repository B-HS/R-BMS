# R-BMS — PROCESS (작업 체크리스트와 상태)

최종 갱신 2026-12-25 · 대응 커밋 `9d49bce`(release: v1.0.6). 2026-12-24 부터 변경은 `dev` 로 가는 PR 로 올린다.

이 문서는 체크리스트와 현재 상태만 둔다. 끝난 구간의 세부 결과, 웨이브 기록, 사용자 결정 원문은 `docs/history/` 로 옮긴다(ai-process 2.1). 옛 0~9절과 Phase 0~7 로드맵도 같은 곳에 있다(아래 "아카이브").

> 새 세션은 [HANDOFF.md](HANDOFF.md)(맥락, 결정, 작업 규칙, 우선순위 TODO. 항상 덮어쓴다)를 먼저 읽고 이 문서로 체크리스트를 확인한다. 이전 스냅샷은 `history/*-handoff-snapshot.md`.
> 베이스 룰: 프로젝트 작업 규칙의 단일 출처는 HANDOFF 5절이다. 코딩 컨벤션은 사용자 전역 컨벤션을 따르되 Rust 에는 TS/JS 전용 규칙을 적용하지 않고, 웹(`web/`)은 `web/AGENTS.md` 를 따른다.
> 위치: 저장소 루트 `/Users/hyunseokbyun/development/R-BMS`, 원격 `B-HS/R-BMS`, 작업 브랜치 `dev`. `prod` 브랜치는 만든 적이 없고(`release.yml` 은 `prod` 푸시도 받게 돼 있지만 쓴 적이 없다) 릴리스는 `dev` 에서 `release.yml` 을 수동 실행한다([ci-release.md](ci-release.md) 2절).
> 명령: 빌드, 테스트, 게이트는 [development.md](development.md)의 "Build / run / test", 실행 정본은 루트 `README.md`. 툴체인은 `rust-toolchain.toml` 로 `1.95.0` 고정이고 CI 는 `cargo fmt --all --check` 와 `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` 를 통과해야 한다. 테스트 수는 시점 값이라 여기에 적지 않는다(마지막 게이트 기록은 2026-12-25 Rust 7,692 통과·0 실패, 웹 2,505 통과·0 실패).
> Git: Conventional Commits, 설명은 한국어([acknowledge/2026-09-17-commit-language.md](acknowledge/2026-09-17-commit-language.md)), author 사용자 단독, AI 트레일러 금지, 선별 스테이징, force push 금지. 게이트를 통과하면 논리 단위로 커밋해 브랜치로 올리고 `dev` 로 PR 을 연 뒤 `gh pr checks` 로 CI 를 확인한다. 병합과 게시는 사용자가 한다. `Cargo.lock` 은 추적한다(2026-10-11 부터, 결정 D12). `target/` 과 곡 차트는 커밋하지 않는다.

## 상태 (2026-12-25)

- 2026-12-25 기능·버그 점검과 빌드 캐시 비우기. 사용자 요청 원문: "기능 및 버그점검 해보고 별문제없으면 빌드캐시 비워". 대상 `4e4631f`(1.0.4).
  - [x] K1. Rust: fmt·clippy 통과, 7,690 통과·0 실패·6 무시, 기본 스킨 덤프 `--strict` 통과, 릴리스 빌드
  - [x] K2. 웹: typecheck·lint·format·build 통과, 2,505 통과·0 실패·259 건너뜀(DB 시험은 로컬 MySQL 이 없어 건너뜀)
  - [x] K3. 릴리스 바이너리 실행(격리한 HOME): 자동 플레이 EX 16/16 과 결과 화면, 선곡 화면. 발견 2건은 K5 에서 고침
  - [x] K4. `cargo clean` 으로 `target/debug`·`target/release` 삭제(7.5GiB). `target/tmp-claude` 는 남김
  - [x] K5. K3 에서 찾은 표시 문제 2건 수정(브랜치 `fix/overlapping-labels`. 사용자 요청 원문: "문제도 수정해서 올리는게 좋지않을까 ?"): 결과 화면의 IR 문구를 연결 표시가 가림([bug](bug/2026-12-25-connection-dot-covers-ir-line.md)), 선곡 목록의 `COMMAND` 라벨이 이름에 붙음([bug](bug/2026-12-25-bar-word-touches-title.md)). fmt·clippy·전체 시험 7,692 통과·0 실패. PR #31 로 병합(`66c7d26`)
  - [x] K6. v1.0.5 draft(사용자 요청 원문: "병합하고 draft (realease.yml)까지 다해놔"). `bump=patch`, run 51725321248, 버전 커밋 `395cda9`. 산출물 점검과 한글 노트 교체 완료([ci-release.md](ci-release.md) 2.3절)
  - [x] K7. PR #30(rusqlite 0.41.1, SQLite 3.54.1, CVE-2026-119375) 병합(`7629a24`)과 v1.0.6 draft. 사용자 결정: v1.0.5 는 게시하지 않고 v1.0.6 으로 낸다(원문 "2번으로가자"). run 51729024827, 버전 커밋 `9d49bce`. 1.0.5 의 곡·점수 DB 가 그대로 이어지는 것을 확인
  - [x] K8. v1.0.6 노트에 v1.0.1~v1.0.6 의 기록을 모음(사용자 요청 원문: "1.0.0부터 6까지의 업데이트기록을 모아서 6에다가 넣어줘 / 아니다 0은 이미 쓰고있었으니 .1부터겠다"). v1.0.0 앱의 곡·점수 DB 도 그대로 이어지는 것을 확인. 사용자가 게시(05:24 UTC)
- 2026-12-25 문서 정리와 Duet 기록. 사용자 요청 원문: "docs/ 완벽하게 업데이트하고 duet에서 업데이트한것들도 기록읽어서 잘 docs/ 에 히스토리 적어놓도록하고"(duet 은 Claude Duet).
  - [x] L1. Duet 이 한 작업(PR #1~#30)을 읽어 [history/2026-12-25-duet-work.md](history/2026-12-25-duet-work.md) 에 정리
  - [x] L2. HANDOFF 를 새로 쓰고 이전 판은 history 로, 이 문서의 2026-10-22~11-04 구간도 history 로 옮김
  - [x] L3. 색인([README.md](README.md)), [roadmap.md](roadmap.md), [ci-release.md](ci-release.md) 릴리스 이력, 상수표, 구조·크레이트·개발 문서를 지금 코드에 맞춤
  - [ ] L4. v1.0.5 draft 를 지울지(사용자)

## 상태 (2026-12-24)

- 2026-12-24 온라인 대전(ONLINE MATCH). 사용자 요청과 답의 원문, 결정은 [ADR](acknowledge/2026-12-24-adr-online-match.md), 설계는 [plan/2026-12-24-online-match.md](plan/2026-12-24-online-match.md). `dev` 로 가는 PR 로 나누어 올리고 병합은 사용자가 한다. 서버는 비공개 저장소 `r-bms-server` 다.
  - [x] I1. 약속: `crates/rbms-match` 와 `contract/match`(브랜치 `feat/online-match-protocol`)
  - [x] I2. 웹의 입장권: `POST /api/match/ticket`, `online_match` 기능 표시(브랜치 `feat/online-match-ticket`). 환경 변수 둘이 비어 있는 동안은 꺼져 있다
  - [x] I3. 통신, 방, 공개방 목록, 랜덤 매칭, 차트가 없을 때의 안내(브랜치 `feat/online-match-rooms`, I4 도 같은 브랜치)
  - [x] I4. 같은 시각의 시작, 방 규칙, 플레이 중 순위, 결과 화면
  - [ ] I5. 사용자 실기([점검표](quality-assurance/2026-12-24-online-match-checks.md))
- 2026-12-24 추가 기능 8개. 사용자 요청 원문: "1-7번, 12번 이렇게하면 좋겠네 구현해봐"(동영상 BGA, LR2 판정 폭, DP 옵션, 플레이 중 재시작, 보조 옵션, 점수 가져오기, 외부 랭킹, 스크린샷 키). LR2 스킨, ASIO·WASAPI 독점, Windows 블루투스 보정, `/random` 입력은 고르지 않았다.
- 진행 방식: `dev` 로 가는 PR 여섯을 차례로 쌓아 올리고 병합은 사용자가 한다. 버전은 `release.yml` 이 올리므로 바꾸지 않는다.
  - [x] H1. DP 옵션 FLIP·BATTLE 과 NO MINE·BPM GUIDE·JUDGE AREA(브랜치 `feat/play-options`). [ADR](acknowledge/2026-12-24-adr-lane-option-and-note-assists.md), [play-options.md](play-options.md) 26절
  - [x] H2. LR2 판정(브랜치 `feat/lr2-judge`). [ADR](acknowledge/2026-12-24-adr-lr2-judge-rule.md), [play-options.md](play-options.md) 27절
  - [x] H3. 플레이 중 재시작과 스크린샷 키(브랜치 `feat/quick-retry-and-screenshot`). [ADR](acknowledge/2026-12-24-adr-quick-restart-and-screenshot.md), [play-options.md](play-options.md) 28절
  - [x] H4. 동영상 BGA(브랜치 `feat/video-bga-formats`). [ADR](acknowledge/2026-12-24-adr-video-bga.md), [play-options.md](play-options.md) 29절
  - [x] H5. LR2·beatoraja 점수 가져오기(브랜치 `feat/score-import`). [ADR](acknowledge/2026-12-24-adr-score-import.md), [play-options.md](play-options.md) 30절
  - [x] H6. 외부 랭킹 전송(브랜치 `feat/external-ranking`). [ADR](acknowledge/2026-12-24-adr-bokutachi.md), [play-options.md](play-options.md) 31절
  - [ ] H7. 사용자 실기
- 2026-12-24 연습·설정·결과·음량 기능 8개. 사용자 요청 원문: "2, 3, 5, 6 만들거야 다음 목록", "7, 8, 11, 15   16, 17"(기능 조사 목록의 번호. 16·17 은 다른 작업). 2 A-B 구간 반복과 실시간 오차, 3 설정 프리셋과 설정 검색, 5 결과 그래프, 6 FAST/SLOW 기준, 7 오늘의 요약, 8 단위 게이지로 한 곡, 11 차트별 오프셋과 배속, 15 차트별 음량 맞추기.
- 진행 방식: `dev` 로 가는 PR 을 차례로 쌓아 올리고 병합은 사용자가 한다. 버전은 `release.yml` 이 올리므로 바꾸지 않는다.
  - [x] I1. FAST/SLOW 기준(브랜치 `feat/fast-slow-threshold`). [ADR](acknowledge/2026-12-24-adr-fast-slow-threshold.md), [play-options.md](play-options.md) 32절
  - [x] I2. 결과 그래프(브랜치 `feat/result-graphs`). [ADR](acknowledge/2026-12-24-adr-result-graphs.md), [play-options.md](play-options.md) 33절
  - [x] I3. A-B 구간 반복과 실시간 오차(브랜치 `feat/practice-loop`). [ADR](acknowledge/2026-12-24-adr-practice-loop.md), [play-options.md](play-options.md) 34절
  - [x] I4. 오늘의 요약(브랜치 `feat/today-summary`). [ADR](acknowledge/2026-12-24-adr-today.md), [play-options.md](play-options.md) 35절
  - [x] I5. 단위 게이지로 한 곡(브랜치 `feat/grade-gauge`). [ADR](acknowledge/2026-12-24-adr-grade-gauge.md), [play-options.md](play-options.md) 36절
  - [x] I6-1. 차트별 오프셋과 배속, 배속 절반과 두 배 키(브랜치 `feat/chart-memory`). [ADR](acknowledge/2026-12-24-adr-chart-memory.md), [play-options.md](play-options.md) 37절
  - [x] I6-2. 설정 프리셋(브랜치 `feat/setting-presets`). [ADR](acknowledge/2026-12-24-adr-presets.md), [play-options.md](play-options.md) 38절
  - [x] I6-3. 설정 검색(브랜치 `feat/setting-search`). [ADR](acknowledge/2026-12-24-adr-setting-search.md), [play-options.md](play-options.md) 39절
  - [x] I7. 차트별 음량 맞추기(브랜치 `feat/volume-match`). [ADR](acknowledge/2026-12-24-adr-volume-match.md), [play-options.md](play-options.md) 40절
  - [ ] I8. 사용자 실기
- 2026-12-24 성능 개선, 빌드 시간, 설정 정리, 판정 인디케이터. 사용자 요청 원문: "R-BMS 의 성능 개선작업을 할거야 / 맥북 단독으로 맥북의 모니터 (16인치) + QHD 이상의 해상도 + 전체화면 + 게임모드 on 이 되었을떄는 성능 저하가 없었는데 창모드, borderless + 외부모니터(이건 확인이 덜되긴함) 시에는 프레임 드랍이 되는게 눈에 보이게끔 나와 (뚝뚞끊김) / 먼저 성능 점검 및 개선작업해놓고 / github action으로 CI/CD 할 때, rust build시간이 너무 길기도해서 용량이 조금 늘어나는걸 감수하더라도 thin-lto형식으로 빌드하는것을 방식을 바꿔서 빌드시간을 획기적으로 줄이도록해 저번에 다른곳에서 테스트해보니 14분짜리가 caching + thin-lto방식으로하니까 거의 4분까지 줄어들더라고 / 그리고 setting 페이지쪽 (tab으로 들어가는곳) 의 play setting, skin setting에서 skin에있을게 play에, play에 있어야할게 skin에 있는경우도 있떤데 그것도 잘 해결하고 또한 버전업 하면서 replay 재생이 불가능해지는 경우도있던데 이것도 호환 잘되는가도 확인하고 / 그리고 판정 인디케이터 기능도 만들거야 … / 그리고 현재 r-bms의 판정선도 정확한지도 또 한 번 검토하도록하고 / 추가 세팅기능으로 수직동기화, fps 표시하기, 더욱더 직관적인 keysetting( keysetting을 시각화하면 더 좋을듯함 )". 이어진 지시: "코드만보고 일단 수정만 해놓도록해 실기 확인은 내가 다 한다는걸로 기억하고", 시안에 대해 "시안 아주좋네 다만 인디케이터는 opacity를 조절할수있게 해줘야해".
- 진행 방식: `dev` 로 가는 PR 셋을 차례로 올리고 병합은 사용자가 한다. 뒤의 PR 은 앞의 PR 위에 쌓여 있다. 버전은 `release.yml` 이 올리므로 PR 에서 바꾸지 않는다.
  - [x] G1. 릴리스와 CI 의 빌드 시간(브랜치 `ci/release-build-time`). 원인과 수치는 [ci-release.md](ci-release.md) 2.4절
  - [x] G2. 창 모드·테두리 없는 창의 끊김(브랜치 `perf/windowed-frame-pacing`). 원인은 프레임 수가 아니라 노트를 그리는 시각의 흔들림. 노트 필드를 주사 시각에 그리고 마이크로초로 센다. macOS 정밀 타이머 요청. 결정 [ADR](acknowledge/2026-12-24-adr-vsync-setting-and-display-clock.md), 근거 [reference/frame-pacing.md](reference/frame-pacing.md) 8절
  - [x] G3. 수직동기화(VSYNC, 기본 OFF)와 FPS DISPLAY 설정. [play-options.md](play-options.md) 25절
  - [x] G4. 판정선 점검: 판정·키 입력·소리는 같은 시계를 쓰고 어긋남이 없다. 그려지는 노트만 정수 ms 로 잘려 최대 1ms 늦었고 G2 에서 고쳤다. 노트의 아래 끝이 판정선의 위 끝에 닿는 순간이 정확한 시각인 것은 원본과 같다. 모니터 지연은 JUDGE OFFSET 이 맡는다
  - [x] G5. PLAY·SKIN 메뉴의 행 다시 나누기(브랜치 `feat/judge-indicator`, G6~G8 도 같은 브랜치). [ADR](acknowledge/2026-12-24-adr-play-and-skin-menu-rows.md)
  - [x] G6. 리플레이 호환: 파일 형식은 문제없음. 곡을 옮기면 못 찾던 것과 받은 리플레이가 LN 방식을 잃던 것을 고침. [bug](bug/2026-12-24-replay-not-found-after-moving-songs.md)
  - [x] G7. FAST/SLOW 개선과 판정 인디케이터(위치·투명도 조절 포함). [ADR](acknowledge/2026-12-24-adr-judge-indicator.md)
  - [x] G8. 키 설정 화면의 레인·키보드 그림. [ADR](acknowledge/2026-12-24-adr-key-config-picture.md)
  - [ ] G9. 사용자 실기(테스트 부채 3.191~3.194)

- 2026-12-24 종합 실력 수치와 라이벌 대결. 사용자 요청 원문: "7, 8, 11, 15   16, 17"(기능 조사 목록의 번호이고 여기서는 16·17). `dev` 로 가는 PR 로 나누어 올리고 병합은 사용자가 한다.
  - [x] J1. 종합 실력 수치와 올리기 좋은 곡(브랜치 `feat/player-rating`). [ADR](acknowledge/2026-12-24-adr-player-rating.md). 마이그레이션과 재계산 없음
  - [x] J2. 라이벌이 실제로 친 순서로 점수 차 보기(브랜치 `feat/rival-replay-battle`). [ADR](acknowledge/2026-12-24-adr-rival-note-by-note.md), [play-options.md](play-options.md) 11.7절
  - [x] J3. 라이벌이 내 점수를 넘기면 알림(브랜치 `feat/rival-overtake-notice`). [ADR](acknowledge/2026-12-24-adr-rival-overtake-notice.md). 마이그레이션 없음
  - [ ] J4. 사용자 확인([목록](quality-assurance/2026-12-24-rating-and-rival.md))

## 상태 (2026-12-02)

- 클라이언트 v1.0.0 이 게시돼 Latest 다(2026-12-02, release run 46816485125, 버전 커밋 `6caa752`, `gh release list` 로 확인). Cargo 버전 1.0.0.

- 2026-12-02 프레임 끊김 진단과 성능 최적화. 사용자 요청 원문: "성능개선을 진행할거야 플레이하다 자꾸90프레임으로 떨어져서 끊기는 느낌이 멈추질않아 실제로 debug모드 켜서 녹화해봐도 90프레임으로 떨어지는거 확인했고. 목표는 항시 360fps 를 유지하는거야 모든 성능상 문제를 점검하고 최적화를진행해". 추가 지시(같은 날): "360fps의 목표는 UHD기준", "수직동기 기능 없애", "360은 목표프레임이지 이 이상나와도 상관없어", "곡은 nps 30 평균으로 가진곡 + (default 의) wide스킨으로 확인", "우회는 금지야 근본적으로 원인을 찾고 수정", workflow 는 필요할 때 메인이 모델을 골라 쓰되 subagent 는 쓰지 않음. 진행 방식: 메인 단독(측정 위주라 workflow 를 쓰지 않음). 측정 기록은 [reference/frame-pacing.md](reference/frame-pacing.md).
  - [x] F1. 프레임 루프·표시 경로 조사(수직동기 `AutoVsync`, 표시 스레드, 이미지 3장)
  - [x] F2. 계측 추가: 프레임별 로그 `RBMS_FRAME_LOG`, 0.5초 창의 프레임률과 최악 프레임(디버그 오버레이)
  - [x] F3. 실창 측정(4K 120Hz, 기본 스킨 wide, 평균 밀도 30 곡, 앱 번들): 수직동기에서 90fps 고정 재현과 원인 확인
  - [x] F4. 수직동기 제거(`AutoNoVsync`)와 표시 스레드의 프레임 간격 조절(초당 480, 이미지 3장 유지). 결정 [ADR](acknowledge/2026-12-02-adr-no-vsync-frame-pacing.md)
  - [x] F5. 프레임 비용: BGA 자리의 검정 1x1 텍스처를 매 프레임 다시 올리던 것을 한 번만 올림. 닫을 때의 패닉 수리([bug](bug/2026-12-02-exit-panic-image-dropped-after-surface.md)). 디버그 오버레이 글자(4K 에서 프레임당 쿼드 65,800개)와 흩어진 플레이 프레임 CPU 는 고치지 않고 기록(테스트 부채 3.190, reference 5절)
  - [x] F6. 게이트(fmt·clippy 통과, Rust 7,356 통과·0 실패·6 무시)·문서(ADR, reference, bug, architecture·development·play-options, 테스트 부채 3.188~3.190, feedback 2건)·커밋 `6ecb838`(BGA 검정 텍스처)·`f376904`(수직동기 제거·프레임 로그)·푸시. ci run 46807501470
  - [x] F7. 사용자 실기(2026-12-02, 두 곡): 평균 209~210fps, 두 주기 표시 0.2%(수직동기 때 20.4%). 사용자 "꽤 괜찮아보인듯하는데 아주 살짝 끊기는게 있긴한데 예전에 프레임 쫙내려가는느낌은 거의없어진듯". ci run 46807501470 3 OS 통과. 기록 reference 6절
  - 사용자 결정(2026-12-02): "2번은 하지말고 1번은 내가 불편함을 느끼면 그떄 수정하기로하고 3번은 ... 최적화해봐". 화면에 내지 않는 프레임은 그리지 않는다(ADR 3번 확정). 약 10.4초 주기 끊김은 보류(테스트 부채 3.188). 시스템 알림 배너가 뜨는 동안 110~120fps 인 것은 앱 밖의 원인(reference 6절)
  - [x] F9. 내장 글자를 글리프 페이지로(글리프당 텍스처 쿼드 1개, GPU 렌더러에서만. CPU 캔버스와 골든은 그대로). 디버그 켠 4K 플레이 화면의 쿼드 67,313 → 746개, 오버레이가 프레임에 더하는 CPU 1,106 → 287µs(패널 문자열을 0.1초마다만 다시 만드는 것 포함). 화소는 구간 경로와 같음을 테스트로 고정(CPU 캔버스 바이트 동일, 실제 GPU 에서 불투명 0·반투명 1/255 이내). 기록 reference/frame-pacing.md 7절, font-rendering.md 9절 O2
  - [x] F10. F9 의 게이트: fmt·clippy 통과, Rust 7,362 통과·0 실패·6 무시. 커밋 `edc6c5f` 푸시, ci run 46812183871
  - 사용자 실기(F9 빌드, 두 곡): 평균 220.9·211.5fps, HUD 의 두 주기 표시 0.1%. 사용자 "110fps부근 저건 시스템알람 ... 뜰 때 저렇게 프레임 확내려가는게느껴지더라 나머지는 아주 가끔 틱 틱 끊기는데 그리 신경쓰이는 부분은아니고" → 마무리 결정
  - 사용자 지시(2026-12-02): "그럼 이대로 마무리해 release + draft까지 다 잘 해놔 이제 버전은 1.0.0에서 시작하면 될것같아", "README.md 도 잘 갱신해두는거 잊지말고"
  - [x] F11. README(창·프레임률, 알림 배너, `RBMS_FRAME_LOG`)와 릴리스 노트 초안([history/2026-12-02-release-notes-v1.0.0-draft.md](history/2026-12-02-release-notes-v1.0.0-draft.md))
  - [x] F12. v1.0.0 draft: ci run 46814292618(3 OS 통과)·`signing-check` run 46814317166 확인 뒤 메인이 `gh workflow run release.yml --ref dev -f bump=major` 실행(run 46816485125, 네 잡 success, 버전 커밋 `6caa752`, 태그 `v1.0.0`). 내려받아 점검(SHA-256, 공증 티켓, Gatekeeper, 서명, `x86_64 arm64`, 버전 1.0.0, Game Mode 키), 노트를 한글로 교체. 이력 [ci-release.md](ci-release.md) 2.3절
  - [x] F13. v1.0.0 게시됨(2026-12-02 05:57 UTC 에 `gh release view` 로 `isDraft` false·Latest 확인. 메인은 draft 까지만 만들었다). 마지막 문서 푸시 `364d4ff` 의 ci 3 OS 통과
  - 측정 요지(사용자 조건: 4K 120Hz, 기본 스킨 wide, 평균 밀도 30 곡, 앱 번들): 수직동기 평균 111.8fps·가장 나쁜 0.5초 68fps·두 주기 표시 20.4% → 수직동기 끔 115~189fps·90~108fps·2.1~10.9%. 원인은 이미지 3장이 수직동기에서 3~4주기씩 묶이는 것(4주기면 90fps). macOS 는 120Hz 에서 약 240fps 가 상한이라 360 은 화면에 내는 프레임으로는 나오지 않는다. 표시가 합성 경유 상태에 머무는 실행(115fps, 10.9%)의 조건은 확인하지 못했다

## 상태 (2026-12-01)

- 2026-12-01 IIDX 33(LDJ) 스킨 제작(개인 사용 한정). 사용자 요청 원문: "/Users/hyunseokbyun/development/R-BMS 에 쓸 스킨을 만들거야. 현재 폴더의 33버전 iidx의 asset을 정확하고 빠짐없이 분석해서 스킨을 정확하게 똑같이 만들어봐. 나만 쓸거야". 진행 방식: workflow A(다중 에이전트), subagent 모델 pen 상속(`omlx/Qwen3.8-Flash-Next-UD-Q4_K_XL`). 원본 데이터: `/Users/hyunseokbyun/Downloads/LDJ-010-2026081900/contents/data`(graphic 122GB, IFS 컨테이너 마법수 6CAD8F89·암호화).
  - [x] A1. R-BMS 스킨 스펙 파악 — 위임 `rbms-skin-spec`(explore-pen) PARTIAL 회수. 팩 레이아웃·luaskin 2패스·Lua API·atlas/image/destination 규칙·화면 type 매핑·로드/선택·skin_dump 전부 file:line 근거 확보. 빈 부분(이미지=PNG/BMP/JPEG, 사운드=symphonia, motion/i18n)은 메인 직접 확인 완료
  - [x] A2. IFS 포맷·추출 도구 조사 — 위임 `iidx-ifs-format`(doc-pen) PARTIAL 회수(PARTIAL인 이유는 문서 작성 전에 단계 상한). 근거로 메인이 [reference/2026-12-01-iidx-ifs-format.md](reference/2026-12-01-iidx-ifs-format.md) 작성. 결론: IFS는 무암호 AVS2 아카이브, `mon/ifstools`로 추출 가능(avslz=LZ77+u32BE 헤더). 선행 사례: 사용자 `custominfinitas`(ifstools 3.2, docs/IFS.md)
  - [x] A3. LDJ asset 인벤토리·UI 그래픽 후보 선별(메인). 결과: graphic/0 276개·graphic/1 259개 UI ifs(기본=무접미사·_j 일본어·_a 영어·_k 한국어는 info의 sub_customize.xml에서 확인. 1은 33 확장분: stepup_j·gmframe33_om·event2 등), 번호 ifs 3870(곡 그래픽), movie mp4 1136, sound 번호 ifs 1670+system sd9 1847(평문 SD9 매직), font 17(commadorwide·DF 고딕 계열·popmix 등). 인벤토리 JSON: temp/ldj/inventory.json
  - [x] A4. IFS 복호화·추출 파이프라인 확정: uv venv(Python 3.14)+ifstools. `title_j.ifs`→PNG 3장+manifest 검증 통과
  - [x] A5. asset 추출·변환 — graphic/0+1 535개 전수 추출 완료(532 성공. 실패 3건은 256B 스텁 깨진 소스: `1/mselect_onemore_j`·`1/result_exboss01`·`1/result_onemore01`). 폰트 ttc→ttf 30종(temp/ldj/fonts), SE sd9→wav 14종(본문 0x20 오프셋에 RIFF). 추출물 temp/ldj/extracted(2.8GB)
  - [x] A6. 스킨 제작 — 정책 분기: R-BMS 원격은 PUBLIC이라 게임 자산(PNG/폰트/SE)을 저장소에 커밋하지 않는다(사용자 "나만 쓸거야"와 모순). 선행 사례 `~/.config/rbms/skin/rbms-infinitas`(개인 스킨·저장소 밖)와 동일하게 **`~/.config/rbms/skin/iidx33`** 에 제작. 구성: rbms-default 골격 + LDJ 폰트(Commador Wide·DF고딕) + LDJ SE 14 + IIDX 팔레트(검정/금/마젠타) + LDJ 스코어/콤보 숫자 스트립(`tools/vendor` 벤더 아티스트립) + 선곡 배경(title의 bg_base1+파티클 합성) + `image_file` 헬퍼. skin_dump --strict 9화면 0 경고·0 실패. README(출처·비커밋 정책·재생성/검증법) 동봉
  - [x] A7. 검증 — `skin_external` 캡처 테스트 통과(14/21 샷, lua 실패 0, 로드 경고 0, 폰트·텍스처 디코드 정상). 픽셀 검증: 선곡 상단 마젠타 밴드 2.5%·금색 1.7만 px, 플레이 빨강 5.3만·금색 7.5만 px. 캡처: `temp/ldj/iidx33-capture/`. 저장소 커밋은 문서(이 파일 + reference)만
  - 2026-12-01 재작업(사용자 지적 "iidx와 똑같은 스킨" 요구, 사진은 모델이 볼 수 없음). 원인: 1차 iidx33은 rbms-default 배치에 소재만 교체. AFP(게임 2D 씬) 디코딩으로 전환: bemaniutils `afp/bsi/geo/tex` 쌍 렌더러 자체 구현(`temp/ldj/afp_render.py`, 루프 애니메이션 무한 yield 버그 수정). 렌더 성공: title·result·d_result/x_merge_test 1920x1080(2~5분/씬, Python 블렌딩). 실패/한계: mselect `x_music_sel`=820x120 헤더 조각, `x_merge_test`=빈 화면, `bpm`/`mlist_sel`=런타임 값 없이 검정, `sp_rnd_lane_1p`=25분+ 과부하. 선곡 배경·캐릭터는 3D/동영상+`sub_customize_bg`(덤프에 없음)라 평면 추출 불가 판명
  - [x] A8. 스킨 2차 반영: 리절트/코스 배경에 실제 게임 렌더(bg_result/bg_course), 선곡 배경(title bg_base1+파티클 합성, bg_select), 플레이 레인 배경을 실제 `rnd_lane_use`로 교체. 함정 기록: `image_file`로 등록한 소스는 `reference`가 아니라 `image`로 배치해야 그려진다(1차 캡처에서 안 그려져 픽셀로 발견·수정). skin_dump 9화면 0 경고, skin_external 통과(캡처 40장, result avg 20→38·select avg 26→113로 배경 반영 확인)

- A3 포맷 조사 실측(메인): LDJ .ifs = AVS2 imagefs(게임 DLL 내부 `vfs-driver-imagefs.c`,avs2-core.dll). 헤더 0x40: 0x00 마법수 6CAD8F89·0x04 버전(0003FFFC)·0x08+0x14~0x23 MD5 지문 추정·0x0C/0x10/0x28 u32 테이블 오프셋(평문)·0x24 이후 상수부. 파일 꼬리 super 인덱스는 평문: `u32BE 길이+C문자열` 토큰(`avslz` 코덱·`argb8888rev` 픽셀 포맷·`nearest`/`clamp`·텍스처 이름 tex000·u16BE 가로/세로·쿼드 좌표) + 푸터 버전 문자열(1.3.83/linux). 본문은 평문 매직 없음·deflate 아님·`fe 1e`류 이스케이프 토큰 반복 → avslz(AVS LZ77 계열) 압축 추정. INFINITAS(macfinitas)의 .ifs는 같은 마법수의 v7(0007FFF8) 평문 세대로 LDJ와 다름. macfinitas 저장소에는 디코더 없음(Wine/DXVK 설치 스크립트뿐)

## 상태 (2026-11-25)

- 2026-11-25 차트 차단 목록(서버 등록 거부). 사용자 요청 원문: "서버에 등록안되게하는 기능이필요해 예를들어서 iidx 본가의 곡들은 등록이 되지않아야해 ... 먼저 웹랭킹서버에 등록안되게하는 기능을 추가하고 이 두개폴더에서 모든 곡들을 분석해서 서버에 블랙리스트 곡으로 등록하게해줘". 진행 방식: 메인 단독(workflow 안 씀). 기존 기록은 개수 확인 뒤 삭제(사용자 "1번이야. 근데 아마없을거야 플레이한기록은 없거든").
  - [x] B1. 차단 목록 생성 스크립트(`web/scripts/chart-blocklist.ts`, 폴더를 읽어 차트 파일의 md5·sha256 을 `web/data/chart-blocklist/<id>.json` 으로)
  - [x] B2. IIDX18 Resort Anthem·IIDX19 Lincle 목록 생성(391·353개, 겹침 없음, 합 744)
  - [x] B3. 서버 차단: 점수 제출·차트 upsert·리플레이·판별 기록·차트 패턴 업로드가 목록의 차트를 `IR_CHART_BLOCKED`(422)로 거절([ADR](acknowledge/2026-11-25-adr-chart-blocklist.md))
  - [x] B4. 운영 기존 기록 정리 스크립트(`chart-blocklist-purge.ts count|delete`)와 `web-db.yml` 액션
  - [x] B5. 시험·웹 게이트(typecheck·lint·format·build 통과, `bun test` 2,437 통과·0 실패·246 건너뜀. 새 DB 시험 `tests/db/chart-blocklist.test.ts` 는 로컬 MySQL 이 없어 web CI 에서 확인)
  - [x] B6. 문서(ADR, API 명세, web 구조)·커밋·푸시·CI(`f1c5f0a`, web run 45593334083 통과, 새 DB 시험 4개가 MySQL 잡에서 통과)
  - [x] B8. 추가 스크립트 정리(사용자 추가 요청 "추후에 블랙리스트 곡을 올리기위한 스크립트도 제대로 잘 정리해놔 수집하는대로 바로 등록해버리게"): `bun run blocklist:add <폴더>... [--publish]`, 폴더 이름에서 id 자동, 중복 제외·같은 id 합치기, 서버 모듈 자동 생성, `blocklist:check`. 출처별 고정 개수 시험을 없애 추가 때 시험을 고치지 않게 함. 임시 묶음으로 추가 경로를 돌려 보고 되돌림
  - [x] B7. 운영 배포 확인과 정리. 배포: 운영 `/api/version` 의 `commit` 이 `f5e5795`(2026-11-25 관찰), web run 45595976228 통과. count: web-db run 45595998606(목록 744개) — `chart_pattern` 1행만 있고 `score`·`replay`·`play_trace`·`play_analysis`·`chart_best`·`submission_audit`·`chart`·표·폴더·코스는 0행(사용자 예상대로 플레이 기록 없음). 패턴 1행 삭제는 DB 전환 뒤(C7)
  - 사용자 지적(2026-11-25): "chart-blocklist를 파일로했구나? 나는 DB에 넣는걸 원했는데 이러면 push할때마다 계속 갱신해야해서 불편해". 메인이 묻지 않고 파일 방식을 정한 것이 잘못이었다(메인 메모리에 피드백 저장). 사용자 결정: DB 설계 "이대로 진행", 패턴 1행 "삭제".
  - [x] C1. 마이그레이션 0015 `chart_blocklist`(sha256 PK, md5 유일, 출처 색인)와 파일 시험 → 커밋·푸시(`6d29ed6`). 운영 status run 45598784172: 0015 만 대기
  - [x] C2. 운영 적용: 사용자 `!` migrate run 45599298074(0015 `tables=1/1`, up to date)
  - [x] C3. 관리자 API `PUT`·`GET /api/admin/chart-blocklist`(관리자 API 토큰), 서버 거절 검사를 DB 조회로(`compose/chart-blocklist.ts`)
  - [x] C4. `blocklist:add` 를 서버 업로드로(키체인 토큰, 1,000개씩), `blocklist:list`, 정리 스크립트가 DB 목록을 읽게, 저장소 JSON·생성 모듈 제거. 로컬 게이트: typecheck·lint·format·build 통과, `bun test` 2,442 통과·0 실패·250 건너뜀(DB 시험은 CI)
  - [x] C5. 시험·게이트·문서·커밋·푸시·CI: `c24ccd1`, web run 45599438227 두 잡 통과(DB 시험 9개 MySQL 통과), 운영 `/api/version` 의 `commit` 이 `c24ccd1`
  - [x] C6. `bun run blocklist:add` 로 운영 등록: `iidx-18-resort-anthem` 391·`iidx-19-lincle` 353 added, 서버 2 lists 744 charts. 다시 돌리면 0 added·353 already listed
  - [x] C8. 사용자 모음 폴더 `/Volumes/SSD/iidxbms`(IIDX18·19·20 곡 폴더 221개)로 시험 등록. 스크립트가 곡 폴더 이름의 버전으로 묶음을 나누게 고침. 결과: 18·19 는 0 added(391·353 already listed), `iidx-20-tricoro` 586 added, 서버 3 lists 1,330 charts
  - [x] D4. SP 12 폴더(2026-11-26, 사용자 "…12렙 서열표도있어 … 해당 곡의 12렙들을 따로 폴더로 또 만들어줘", 답: 12렙만 한 폴더·서열표 매칭+헤더 12·지금 기준 스냅숏·메인 단독): 서열표 SP12 674개 중 23까지 297개를 로컬과 매칭(186항목→204차트) + 헤더 SP12 51개 = 255개를 `web/data/chart-blocklist-sp12.json` 으로, 차단 표 맨 앞 레벨 `SP 12`. 보조 스크립트 `docs/utils/2026-11-26-iidx-sp12/`
  - [x] D3. IIDX 23 추가(2026-11-26, 사용자 "더 추가했어 23이야. 실행해봐"): 접두어 없는 새 곡 폴더 94개(552개)를 운영 표 md5 와 대조해 골라 `iidx-23-copula` 로 등록(`--id` 를 폴더 여럿에 쓰게 함). 서버 25 lists 8,574 charts, 미등록 0, count run 45724180839 모두 0
  - [x] D2. 추가 등록(2026-11-26, 사용자 "곡 더 추가했어 스크립트 돌려봐"): 드라이런에서 곡명의 `~…~` 를 버전으로 읽는 버그(`iidx-1-dirty-mix` 등)와 숫자 없는 `IIDX Substream`·`Beatmania IIDX` 미인식을 고침(버전은 첫 ` - ` 앞에서만, `--id`·`--label` 은 버전 없는 차트의 묶음). 미분류 1,103개는 사용자 선택으로 `iidx-unsorted`. 서버 24 lists 8,022 charts, count run 45720578043 모두 0, 운영 `/tables/blocked` 24레벨 반영
  - [x] D1. 차단 곡 폴더(사용자 요청 "blocked 곡은 따로 폴더로 모아서 볼수있게해줘", 결정: 난이도표·웹만·메인 단독): `/tables/blocked` 표(묶음별 레벨). `42910e7`, web run 45606104664 두 잡 통과, 운영 배포 `42910e7`. 운영 `header.json` 의 레벨 3개, `data.json` 1,330항목(391·353·586), 페이지의 `bmstable` 메타 확인. 클라이언트 실창에서 표를 더해 본 것은 아님(사용자 확인)
  - [x] C7. 정리 count(DB 목록) run 45599854472·45601926550(1,330개): `chart_pattern` 1, 나머지 0 → 사용자 `!` delete run 45602670750: 지운 뒤 모든 대상 0

## 상태 (2026-11-24)

- 2026-11-24 리플레이 업로드 413 진단과 수리. 2026-11-23 02:19 부터 리플레이 업로드가 전부 413 으로 거절됐다(62건). 원인은 본문 크기가 아니라 서버의 사용자별 리플레이 개수 한도 2,000개(`REPLAY_USER_QUOTA.COUNT_MAX`) 도달이다. 점수 제출과 로컬 리플레이 저장은 정상이었다. 사용자 결정으로 한도를 20,000개·4GiB 로 올렸다(웹 상수만, 마이그레이션 없음). 기록 [bug/2026-11-24-replay-upload-413-user-quota.md](bug/2026-11-24-replay-upload-413-user-quota.md), 결정 [acknowledge/2026-11-24-adr-replay-user-quota-raised.md](acknowledge/2026-11-24-adr-replay-user-quota-raised.md).
  - [x] 원인 진단(로컬 `ir_sync` 와 purge 기록 대조)
  - [x] 한도·보관 정책 결정(사용자): 한도 상향
  - [x] 웹 수리(`REPLAY_USER_QUOTA`)와 문서 갱신
  - [x] 웹 배포 확인: 수리 커밋 `50e1b38`, `web` CI run 45371661171 성공, 운영 `/api/version` 의 `commit` 이 `50e1b38`(2026-11-24 관찰)
  - [ ] 거절 62건 재전송 확인(사용자: 구동기를 켜거나 `SYNC RECORDS NOW`)

## 상태 (2026-11-19)

- 2026-11-19 "기능 고도화 12건"(아래 첫 체크리스트)과 추가 요청 "램프 반 쪼개기" 구현·테스트·수리·문서 완료(`df80201`~`c29c407` 과 문서). 클라이언트만 바뀌었고 웹·DB 는 바꾸지 않았다. 클라이언트 v0.1.12 는 사용자가 게시했고(2026-11-19 13:40 UTC, Latest), 그 뒤 사용자 보고로 고친 램프 반 쪼개기 조건을 담은 v0.1.13 이 draft 다(release run 44547568815, 버전 커밋 `cd82edb`, 공증 Accepted, 한글 노트, 게시는 사용자). 남은 것: v0.1.13 게시(사용자), 메인 결정 M1~M21 의 사용자 확인(acknowledge 미확인 39~51), 실기 점검 QA 3.29(G1~G17), 테스트 부채 3.163~3.187.

## 체크리스트 — 기능 고도화 12건 (2026-11-19)

사용자 요청 원문(2026-11-19) 요지: 1 블루투스(에어팟 등) 오디오 최적화, 2 플레이 화면에 출발 폴더 표시, 3 플레이 화면에 선택한 옵션(랜덤·정배치·게이지) 표시, 4 스크래치 오토로 깬 normal·hard·exhard 램프 색 구분, 5 창 모드 window·borderless·fullscreen, 6 컨트롤러 Esc 지정, 7 key config 조합키, 8 Layout pick 실제 재생 미리보기, 9 결과 화면 capture 와 저장 배치 플레이(Layout pick 통합 가능), 10 판정 표시 위치가 해상도에 따라 달라짐, 11 판정 위 줄 오른쪽에 NPS on/off, 12 곡 선택 화면 UI/UX 개선(머리·바닥·제목 크기, 자체 심사).

진행 방식(사용자 지시): "모든 계획 및 검토는 Fable 로 하고 계획 -> 검토 -> 구현(opus + workflow) -> 테스트(sonnet + opus, 여기서는 Fable이 workflow에 필요한 모델선정해서 사용) 까지 마치는걸로", "workflow는 사용해도 subagent는 사용하지 말도록". 계획 [plan/2026-11-19-feature-upgrade-12.md](plan/2026-11-19-feature-upgrade-12.md)(메인 결정 M1~M18, 단위 U1~U8), 조사 [reference/2026-11-19-feature-upgrade-12/](reference/2026-11-19-feature-upgrade-12/README.md).

- [x] K1. 조사 — 12건의 근거 코드, 블루투스 지연 실측(AirPods Pro 2: 7,680 프레임), Game Mode 조건
- [x] K2. 계획 — 메인 결정 M1~M18, 단위 U1~U8, 웨이브 2개 + 테스트 웨이브
- [x] K3. 검토 — 계획을 코드와 대조(계획 6절: 고친 점 5건, 방향 확인 1건, 남긴 위험 3건)
- [x] K4. 구현 웨이브 1 — U1 블루투스 지연, U2 FULLSCREEN, U3 패드 Esc·조합키, U4 어시스트 등급 램프 색, U5 판정 위치(원인 확인, 수리는 웨이브 2 의 U9)
- [x] K5. 구현 웨이브 2 — U6 플레이 화면(폴더·옵션·NPS), U7 LAYOUT PICK 재생·capture, U8 선곡 화면 개편, U9 사용자 오프셋을 문서 단위로(M19)
- [x] K6. 테스트 웨이브 — 수용 기준 검증(Sonnet), 반례 찾기·수리(Opus), 추가 요청 U10 램프 반 쪼개기(M20: 어시스트 없는 클리어 램프와 더 높은 어시스트 등급이 함께 있으면 목록 막대 램프를 위아래로 나눠 둘 다 표시)
- [x] K7. 문서(ADR 9건, play-options·skin·crates·architecture, QA 3.29, 테스트 부채 3.163~3.187, 조사 갱신, 버그 기록, HANDOFF)·최종 게이트·커밋·푸시·CI
- [x] K8. v0.1.12 draft(사용자 지시 2026-11-19 "참고로 draft 도 잘 해놔") — ci run 44525846754 3 OS 통과 뒤 사용자가 `!` 로 release run 44529321802 실행. 첫 시도는 `build-macos` 가 공증 계정 확인에서 Apple `403 A required agreement is missing or has expired` 로 실패(약관 동의 필요). 사용자 동의 뒤 `signing-check` run 44530911482 통과, 사용자 `! gh run rerun 44529321802 --failed` 로 네 잡 success. 버전 커밋 `039d21a`, 태그 `v0.1.12`, draft 에 dmg·zip·sha256 둘. 메인이 내려받아 점검(SHA-256, 공증 티켓, Gatekeeper, 서명, 버전 0.1.12, Game Mode 키)하고 노트를 한글로 교체. 게시는 사용자. README 본문·캡처, 제3자 고지의 직접 의존 표도 갱신(`6ab54cb`·`4beebbe`·`e14dbc7`, ci run 44531772461 통과)
- [x] K9. 램프 반 쪼개기 조건 개정(사용자 보고 2026-11-19 "흠 어시스트 / 일반플레이 램프가 나눠서 표시안되는느낌인데") — 사용자 점수 DB 사본으로 진단: 저장·소급은 정상, 둘 다 있는 차트 68개 중 M20 의 처음 조건(어시스트 쪽이 더 높은 게이지)에 맞는 것이 3개. 조건을 "둘 다 있으면 쪼갬"으로 넓힘(`rbms_store::split_assist_grade`, 메인이 직접 수정). 게이트: fmt·clippy 통과, Rust 7,347 통과·0 실패. v0.1.12 draft 에는 들어 있지 않아 v0.1.13 으로 다시 릴리스 필요(노트 초안 `history/2026-11-19-release-notes-v0.1.13-draft.md`)
- [x] K10. v0.1.13 draft — 사용자가 v0.1.12 를 게시(2026-11-19 13:40 UTC)한 뒤 램프 조건 수정(`ee300cf`)을 내는 패치. ci run 44539288947 3 OS 통과 뒤 사용자가 `!` 로 release run 44547568815 실행, 네 잡 success, 버전 커밋 `cd82edb`. 메인이 내려받아 점검(SHA-256, 공증 티켓, Gatekeeper, 서명, 버전 0.1.13)하고 노트를 "v0.1.12 이후의 변경"으로 다시 써 교체. 게시는 사용자
- [ ] R. 사용자 확인과 실기(미확인 39~51, QA 3.29) — 결과를 받으면

  진행 기록(2026-11-19): 조사·계획·검토 문서 `cac3795` 푸시. 웨이브 1 실행 wf_70a42bf1-788(Opus high 5 병렬, worktree 격리). 웨이브 1 병합: 패치 5개 충돌 없이 적용. 메인 수정 4건(패드 표식을 이벤트와 함께 넘김, 조합키 안내 표기, 판정 위치 시험 크기 축소, 표준 오류 직접 출력 제거). 게이트: fmt·clippy 통과, Rust 7,248 통과·0 실패·6 무시(첫 실행의 실패 2건은 표준 오류 출력 규칙과 시험 도중 고친 스킨 파일, 수정 뒤 플레이어 3,236 통과), 스킨 덤프·시트 검사 통과, 설정 계약 재생성 뒤 웹 DTO 시험 234 통과. 판정 위치(요구 10)의 원인은 사용자 오프셋이 화면 물리 화소 단위인 것(계획 M19). 웨이브 1 푸시 `df80201`~`4cbb323`, ci run 44391494818 3 OS 통과·web run 44391494680 통과. 웨이브 2 실행 wf_805372b8-c60(Opus high 4 병렬). 병합: U6·U9 가 `judge_sizes.rs` 한 줄에서 겹쳐 메인이 손으로 합침. 게이트: fmt·clippy 통과, Rust 7,284 통과·0 실패·6 무시, 스킨 덤프·시트 검사·설정 계약 시험 통과. capture 기본 키는 `P`(계획의 `C` 는 5번째 레인 키라 결과 화면을 떠남, 계획 6절 5 정정). 웨이브 2 푸시 `51f4884`~`b4444b1`, ci run 44398612164 3 OS 통과. 테스트 웨이브 첫 실행(wf_45702168-567)은 9개 에이전트가 모두 5시간 사용량 한도로 시작 직후 끊김(변경 없음). 사용자 추가 요청(2026-11-19 "Assist와 assist가 없는 클리어램프가 2개 있는경우 클리어램프를 반으로 쪼개서 두 개 다 표시")을 U10 으로 더해 다시 실행. 구현 단위 보고 원문은 `docs/history/2026-11-19-feature-upgrade-unit-reports/`(세션 임시 폴더가 사라져 저장소로 옮김). 테스트 웨이브 재실행 wf_3df278ff-bb7(Opus 5·Sonnet 4): 결함 22건 수리와 U10 구현, 패치 9개 충돌 없이 병합, 게이트 Rust 7,322 통과·0 실패, 커밋 `4874930`~`fe9d387` 과 문서 푸시(계획 9절). 사용자 결정(2026-11-19 "2. 그럼 수리지 3. 이것도 그럼 지금 수정인가 ? 남은것도 다 잘 처리하고 다 잘 처리해놔")으로 열린 건을 수리 웨이브 wf_08935ad2-8ca 에서 고침. 수리 웨이브 결과(계획 10절): F1 오디오(기본 출력 장치 따라가기, 장치 샘플레이트 환산, 판 기준점을 예약 축으로, 알림 규칙 M21, 연습 화면의 스트림 다시 열기 차단), F2 입력(스킨 결과 화면·LAYOUT PICK 의 조합, 조작 키가 레인에 양보), F3 빌린 배치 재시도 기록, F4 스킨·문구. 패치 4개 충돌 없이 병합, 메인 수정 1건(알림 상태를 `AppShared` 로). 최종 게이트: fmt·clippy 통과, Rust 7,347 통과·0 실패·6 무시, 스킨 덤프·시트 검사 통과. 커밋 `864ef42`·`4d1ce8e`·`733ba62`·`c29c407`. 테스트 웨이브 푸시의 ci run 44476099005 3 OS 통과.

## 아카이브

| 파일 | 담긴 것 |
| --- | --- |
| [history/2026-12-25-process-archive.md](history/2026-12-25-process-archive.md) | 2026-10-22 ~ 11-04: 옵션 패널·램프·색상·글꼴, Stella·코스·단위, 다국어·랭킹·NOTES RADAR·선곡 UI, A-단위, 배치 지정·밀도·배속, 발광표 곡 삭제·플레이 시간, AI 훈련곡·대시보드 |
| [history/2026-12-02-process-archive.md](history/2026-12-02-process-archive.md) | 2026-10-14 ~ 10-19 체크리스트 셋: 웹 AI 기능 기획, 웹 기록 표시와 구동기 Esc·목표 보완, 웹 배포 준비와 클라이언트 보완 |
| [history/2026-10-15-process-archive.md](history/2026-10-15-process-archive.md) | 2026-10-14 ~ 10-15 작업 구간 S1~S19의 세부 결과·웨이브 기록·사용자 결정 원문, 보존 이력(전체 로드맵 Phase 0~7, 2026-06-03~), 옛 0~9절(목표, 확정 결정, 모드 프로파일, 크레이트 맵, 완료 기능, 실행, 검증 메모, 알려진 한계, docs 맵, 작업 규칙) |
| [history/2026-10-14-process-archive.md](history/2026-10-14-process-archive.md) | 2026-09-09 ~ 10-14 완료 구간: 전면 고도화 Phase A~I, 스킨 시스템과 기본 스킨, Lua 스킨 호환(웨이브 1~8, L1~L7), 첫 실행 피드백과 SKIN 메뉴(M1~M7), 플레이 기능 추가(N·O·Q·R, 웨이브 9~15), 첫 릴리스 v0.1.0 |
| [history/](history/) | Phase 별 이력, 인수인계 스냅샷(`*-handoff-snapshot.md`, 가장 최근은 `2026-12-25-handoff-snapshot.md`) |

## 다음 세션

[HANDOFF.md](HANDOFF.md) 8절의 순서를 따른다.
