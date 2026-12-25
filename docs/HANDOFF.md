# HANDOFF — 2026-12-25 세션 스냅샷

최종 갱신 2026-12-25 · 대응 커밋 `9d49bce`(release: v1.0.6)와 이 문서와 함께 올라가는 문서 커밋. 이 문서는 항상 덮어쓴다. 바로 앞 판은 [history/2026-12-25-handoff-snapshot.md](history/2026-12-25-handoff-snapshot.md)(2026-11-19 작성), 그 앞은 `history/*-handoff-snapshot.md`.

사실이 의심되면 이 문서보다 코드와 `git log` 를 믿는다. Duet 이 한 작업(PR #1~#30)은 PR 과 커밋으로 확인했고 대화 원문은 읽지 못했다.

## 1. 프로젝트 한 줄 정의

R-BMS 는 Rust 로 만든 BMS 리듬게임 플레이어(beatoraja 형식 Lua 스킨 호환 + 자작 기본 스킨)와, 같은 저장소의 점수 서버 겸 웹사이트(`web/`, Next.js, https://bms.hyuns.uk)다.

## 2. 현재 상태

- 클라이언트 **v1.0.6** 이 게시돼 있다(2026-12-25 05:24 UTC, 버전 커밋 `9d49bce`). 노트에 v1.0.1~v1.0.6 의 기록을 모았다. v1.0.5 는 게시하지 않았고 draft 가 남아 있다.
- 운영 웹의 커밋은 `5fd99b6` 이고 그 뒤 `web/` 는 바뀌지 않았다. 운영 DB 마이그레이션은 0000~0015.
- 진행 중인 구현은 없다. 큰 줄기에서 남은 것은 온라인 대전 서버를 여는 일과 사용자 실기다.

## 3. 최근에 끝난 것

| 때 | 내용 | 기록 |
| --- | --- | --- |
| 2026-12-25 | 1.0.4 점검, 겹쳐 보이던 화면 두 곳 수정(#31), SQLite 보안 수정 병합(#30), v1.0.6 | [PROCESS.md](PROCESS.md) "상태 (2026-12-25)" |
| 2026-12-18 ~ 12-25 | Duet 작업: 보안 수정, 빌드 시간, 창 모드 끊김, 새 기능 20여 개, 온라인 대전 화면 | [history/2026-12-25-duet-work.md](history/2026-12-25-duet-work.md) |
| 2026-12-02 | 수직동기 제거와 프레임 간격, 내장 글자 최적화, v1.0.0 | [PROCESS.md](PROCESS.md) "상태 (2026-12-02)" |
| 2026-11-25 | 차트 차단 목록(서버 등록 거부) | [ADR](acknowledge/2026-11-25-adr-chart-blocklist.md) |
| 2026-11-24 | 리플레이 업로드 413 수리 | [bug](bug/2026-11-24-replay-upload-413-user-quota.md) |

그 전은 이전 스냅샷과 [PROCESS.md](PROCESS.md) 의 아카이브를 본다.

## 4. 의사결정 요약

정본은 [acknowledge/README.md](acknowledge/README.md) 다. 2026-12-24 의 결정은 ADR 23건이고, 자주 부딪히는 것만 옮긴다.

| 주제 | 지금 규칙 |
| --- | --- |
| 새 기능의 기본값 | 꺼진 채로 나가거나 이전과 같은 값이다 |
| 어시스트가 붙은 판 | 저장하고 보내되 최고 기록과 순위에서 뺀다(SCRATCH AUTO 는 따로 센다) |
| LR2 판정 판 | 저장하고 보내되 서버 순위에 넣지 않고, 같은 규칙의 기록하고만 견준다 |
| 단위 게이지·재생 속도를 바꾼 판 | 아무것도 기록하지 않는다 |
| 가져온 점수 | 따로 보관하고 서버로 보내지 않는다 |
| 온라인 대전 | 메시지 모양만 이 저장소에, 서버는 비공개 저장소에 둔다 |
| 변경을 올리는 법 | `dev` 로 가는 PR. 병합과 게시는 사용자가 하고, 맡기면 메인이 병합과 draft 까지 한다 |

## 5. 사용자 방향성 & 작업 규칙

- 응답: 한국어 존댓말만(짧은 상태 보고 포함), 간결, 첫 줄은 행동이나 답, 매 응답에 현재 상태 한 줄, 번호 목록, 이모지·글자 그림 금지. 확인하지 못한 것은 그렇다고 말한다.
- 새 실행 작업과 세션 경계(새 세션, resume, compact, clear, prepare-new)마다 workflow 사용 여부를 한 번 묻고 답을 기다린다. 선택은 승계하지 않는다.
- workflow 를 쓰면: Workflow 도구만, Fable·Haiku 금지, Opus 는 effort high 까지, Sonnet 은 xhigh 까지, 모든 agent 에 model·effort 명시, 에이전트는 커밋·푸시 금지, 에이전트가 `rbms-player` 를 실행하면 scratch HOME 과 `--server http://127.0.0.1:9`. 웨이브는 worktree 격리로 병렬, 메인이 병합·게이트·커밋. 세션 한도로 끊긴 단위는 남은 worktree 에서 이어받게 한다(2026-10-24 W6 처럼 worktree 가 남지 않았으면 같은 계약으로 다시 실행).
- 사용자가 "끝까지 진행", "세션 한도 뒤 알아서 이어서" 를 맡기면 세션 안 Cron(매시 점검, 7일 만료)을 걸어 둔다. 창을 닫으면 사라진다.
- **병합과 부분 커밋(2026-10-23 사고 뒤)**: worktree 패치는 `git apply`(`--3way` 금지)로 합치고, 충돌은 `git apply --reject` 뒤 메인이 손으로. 단위별 커밋은 `git apply --cached <단위 패치>` 로 올린 뒤 `git diff --cached --name-only` 를 **별도 명령으로** 읽고 커밋한다. 확인과 commit·push 를 한 줄에 잇지 않는다([feedback](feedback/2026-10-23-stage-check-before-commit.md)).
- 결정을 맡기는 말("추천대로")이면 추천안으로 정하고 ADR 에 남긴다. 답이 없는 결정은 추천안으로 정하고 알린다.
- 운영 반영: 자동 모드가 `web-db.yml` 의 쓰기 action·운영 사이트 GET·`gh release download` 를 거부할 수 있다. 우회하지 말고 명령을 보여 `!` 실행을 요청한다. 읽기 action(`status`, `*-count`)과 `release.yml` 실행(2026-10-24 사용자 지시 "드래프트까지 다만들어놔")은 메인이 실행했다. 새 웹 코드가 새 마이그레이션에 기대면 마이그레이션 파일만 먼저 커밋·적용하고 코드는 뒤에 푸시한다(2026-10-24 0013 은 이 순서로 했다).
- 근본 원인 수정, 떠는 테스트 0, 실제 측정·캡처·산출물로 확인한 뒤 됐다고 말한다. 판정·점수 의미가 원본과 달라지는 수정은 고치기 전에 확인한다(원본과 같아지는 수정은 진행하되 "지금 R-BMS 대비 바뀜" 으로 보고).
- 사람이 친 판은 전부 저장·전송(노트를 하나도 치지 않은 판만 제외), 메인이 제외 조건을 추천하지 않는다.
- Git: Conventional Commits, 한국어 설명, author 사용자 단독, AI 트레일러 금지(세션 링크 트레일러도 넣지 않는다), 선별 스테이징, force push 금지, 논리 단위 커밋, 푸시 뒤 `gh run list` 로 3 OS ci 와 web CI 확인. 진행 중인 ci 가 있으면 새 푸시가 그것을 취소하므로 끝난 뒤 푸시한다.
- Rust: `//` 주석 금지(`///`·`//!` 영어만), 매직넘버·새 `#[allow]`·`unsafe`·`todo!()`·새 의존성 금지(예외 승인: zip·typed-path, 웹 next-intl. 2026-11-19 메인이 정한 예외, 사용자 확인 전: `rbms-audio` 의 macOS 한정 `coreaudio-rs` 직접 의존, cpal 의 전이 의존성이라 새 크레이트는 없음), 표준 오류에 직접 쓰지 않음(`eprintln!` 을 막는 시험이 있다), rustfmt 160, `--locked`. 웹은 `web/AGENTS.md`. 설정에는 `#[serde(default)]`, `skip_serializing_if` 를 새로 쓰지 않는다.
- 새 사용자 표시 문구는 처음부터 세 언어 카탈로그로(앱 `translations!`, 스킨 `lua/i18n/*.lua`, 웹 `web/messages/{ko,en,ja}`), 용어집을 따른다. 영어 문구를 바꾸면 기존 골든이 깨진다.
- 비밀 파일(.env*, `~/.config/rbms/settings.ron` 등) 접근 금지, 시크릿 값이 대화에 남는 방법 금지. ModernChic·beatoraja 폴더는 읽기만. 외부 게시(다른 저장소 이슈·댓글·PR)는 초안 승인 뒤에만.
- 사용자가 직접 하라고 한 외부 계정 작업은 Claude in Chrome 으로 하고 결과를 화면으로 확인해 보고한다.
- 다른 사이트의 흔적을 싫어한다. 단 Stella·Satellite·단위 코스는 출처 표기, 발광 insane1 은 흔적 제거 유지. 선곡 UI 는 IIDX 식이지만 IIDX 문구·로고·마스코트는 쓰지 않는다(NOTES RADAR 만 사용자 표현).
- 지우라는 요청은 무엇이 함께 사라지는지 개수를 보여 확인하고 지운다.
- README 는 TAIDE·raw-viewer README 처럼 짧게. 릴리스 노트는 한글.


- (2026-11-19 추가) 이 세션의 진행 방식(사용자 원문): "모든 계획 및 검토는 Fable 로 하고 계획 -> 검토 -> 구현(opus + workflow) -> 테스트(sonnet + opus, 여기서는 Fable이 workflow에 필요한 모델선정해서 사용)", "workflow는 사용해도 subagent는 사용하지 말도록". 다음 작업에도 그대로인지는 묻는다.
- (2026-11-19 추가) Workflow 운용에서 배운 것: worktree 는 `origin/dev` 에서 만들어지므로 웨이브 사이에 푸시한다. 세션 임시 폴더는 사라질 수 있으니 단위 보고는 `docs/history/` 에 저장한다. 사용량 한도로 끊긴 실행은 변경이 없으면 같은 스크립트로 다시 띄운다. 기본 스킨 파일을 고친 뒤에는 다시 빌드해야 "포함된 표 = 폴더" 시험이 맞는다. 결과 화면은 레인 키를 키 표로 읽으므로 기본 레인 키를 새 단축키의 기본 키로 쓰지 않는다.
- (2026-12-24 추가) `dev` 에 바로 푸시하지 않고 PR 로 올린다. 버전은 `release.yml` 이 올리므로 PR 에서 바꾸지 않는다.
- (2026-12-25 추가) 병합이나 릴리스는 사용자가 지시했을 때 메인이 실행한다. 게시는 사용자가 한다. `rm -rf` 는 설정에서 막혀 있으니 다른 삭제 명령으로 돌려 하지 않는다.
- (2026-12-25 추가) 화면을 확인하려고 앱을 띄우면 창이 입력을 가져가 사용자가 치던 키가 들어갈 수 있다. 짧게 띄우고, 로그에 예상 밖의 입력이 있으면 그 결과는 버린다.

## 6. 사용자 확인이 필요한 것

1. **실기**: 2026-12-24 의 기능은 자동 시험과 캡처로만 확인하고 나갔다. 순서는 [테스트 부채](quality-assurance/2026-10-14-test-debt.md) 3.191~3.209, [실력 수치와 라이벌](quality-assurance/2026-12-24-rating-and-rival.md). 먼저 볼 것은 창 모드의 노트 움직임(3.191), 배경 동영상(3.198), 쓰던 점수 DB(3.199)다.
2. **온라인 대전**: 서버를 열지, 연다면 언제인지. 서버 PR(`r-bms-server` #1)이 열려 있다. 연 뒤 [점검표](quality-assurance/2026-12-24-online-match-checks.md) M1~M10.
3. **v1.0.5 draft** 를 지울지.
4. **이전부터 열린 것**: 메인 결정 M1~M21([acknowledge/README.md](acknowledge/README.md) 미확인 39~51), QA 3.20~3.29 실기, Vercel `CRON_SECRET`, 곡 미러(보류), 일본어 감수, 리플레이 62건 재전송 확인.

## 7. 환경과 전제

- 저장소 `/Users/hyunseokbyun/development/R-BMS`, 브랜치 `dev`, 원격 `B-HS/R-BMS`(공개). Rust 1.95.0, 웹 bun 1.4.x, Cargo 버전 1.0.6. 릴리스는 `gh workflow run release.yml --ref dev -f bump=patch` 이고 6~7분 걸린다([ci-release.md](ci-release.md) 2.2절).
- 게이트: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --no-fail-fast --locked`(2026-12-25: 7,692 통과·0 실패·6 무시), 스킨 `cargo run -q -p rbms-cli --locked -- skin-dump assets/skins/rbms-default --strict --frames 120`, 시트 `uv run assets/skins/rbms-default/tools/generate-images.py --check`, 계약 `RBMS_UPDATE_CONTRACT=1 cargo test --locked -p rbms-player --lib a_settings_upload`. 웹은 `cd web && bun run verify && bun run format:check && bun run build`(2,505 통과, DB 시험은 MySQL 이 있을 때만).
- CI: `ci.yml`(Rust 3 OS), `web.yml`, `release.yml`, `release-build.yml`(릴리스 바이너리와 캐시), `signing-check.yml`, `web-db.yml`. 진행 중인 ci 가 있으면 새 푸시가 그것을 취소한다.
- 에이전트가 앱을 띄울 때는 `HOME` 을 임시 폴더로 바꾸고 `--server http://127.0.0.1:9` 를 준다. 캡처 하니스는 한글과 일본어를 그리지 못해 실창으로 본다. 상수와 실행 규칙은 [memory/client-versions-and-run-rules.md](memory/client-versions-and-run-rules.md).
- 임시 파일은 `target/tmp-claude/`(git 이 무시, 다시 만들 수 없는 측정 자료가 있음)에 둔다. 차트 라이브러리는 `/Volumes/SSD/bms`(자주 빠짐).
- `.claude/worktrees/wf_*` 43개(약 11GB)는 패치가 모두 반영돼 지워도 된다.

## 8. 다음 할 일

1. 실기에서 나온 문제 수리(6절 1).
2. 온라인 대전 서버를 열기(6절 2). 순서는 [history/2026-12-25-duet-work.md](history/2026-12-25-duet-work.md) 6절.
3. FPS DISPLAY 를 TOP RIGHT 로 두면 결과 화면의 IR 문구를 덮는 문제([bug](bug/2026-12-25-connection-dot-covers-ir-line.md) "남은 것").
4. 나머지 후보는 [roadmap.md](roadmap.md).

## 9. 문서 지도

[README.md](README.md) 가 전체 색인이다. 새 세션은 이 문서, [PROCESS.md](PROCESS.md), [roadmap.md](roadmap.md) 순서로 읽는다.
