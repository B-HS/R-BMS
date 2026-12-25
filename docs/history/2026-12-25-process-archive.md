# PROCESS 보관 (2026-10-22 ~ 2026-11-04 구간)

2026-12-25 에 [PROCESS.md](../PROCESS.md) 가 300줄을 넘어 옮긴 완료 구간이다. 내용은 그대로이고 링크 경로만 이 폴더에 맞췄다. 열린 항목 하나(2026-10-23 의 R, 실기 결과 수리)는 [HANDOFF.md](../HANDOFF.md) 6절이 이어 받는다.

## 상태 (2026-10-24)

- 2026-10-24 "다국어·리플레이 대전·랭킹 보기·NOTES RADAR·선곡 UI"(아래 첫 체크리스트) 구현·문서 완료(`72726c7`~`0434628`, 웨이브 W1~W6). 클라이언트 v0.1.9(release run 40055763447, 버전 커밋 `49fe493`, 앱·dmg 공증 Accepted, 한글 노트)를 사용자가 받아 확인하고 게시했다(2026-10-24 03:59 UTC, Latest). 같은 날 "어시스트 단위 A-단위"(위 첫 체크리스트) 완료: 운영 마이그레이션 0013(run 40074383695), 소급 A-단위 1개(run 40074842429), 웹 배포. 사용자 "배포다했고 ... 잘 다되네". 남은 것: 실기 점검 QA 3.23(Y1~Y17)·3.24(Z1~Z7)과 3.20~3.22, 일본어 원어민 감수, `CRON_SECRET` 확인, 곡 미러(보류).

- 2026-10-24 끝: 문서 마무리 `80cac02` 의 Windows ci 에서 가끔 실패하던 GPU 동영상 시험을 근본 수리(장면 시계가 실제 시계였음, 시험만 변경, `ab6f7a4`, ci run 40094404863 3 OS 통과). 기록 [bug/2026-10-24-movie-test-scene-clock-flaky.md](../bug/2026-10-24-movie-test-scene-clock-flaky.md).

## 상태 (2026-10-23)

- 2026-10-23 "Stella·코스·단위와 클라이언트 보완"(아래 첫 체크리스트)과 Discord 상태 표시 완료: 구현 `9e39262`~`3d21944`, 운영 DB 0012(run 39909099575), GENOSIDE 44코스 등록(run 39946701885), Stella·Satellite 표 저장(run 39946847395), 클라이언트 v0.1.8(run 39970364536, `e92866a`, 로그로 서명·공증 확인, 한글 노트)을 사용자가 게시했다(Latest). 남은 것: R(실기 결과), Vercel `CRON_SECRET` 등록 여부 미확인, 곡 미러 질문 답.
- 2026-10-22 "클라이언트 기능 고도화"(아래 체크리스트) 구현과 웹 배포 완료: 운영 DB 마이그레이션 0011 적용(web-db run 39693988962), 웹 `64c6120`·`47a7f9c`, 운영 낡은 등급 행 0(run 39733088817). 클라이언트 v0.1.7(run 39812316178, `d438294`, 산출물 점검 통과, [ci-release.md](../ci-release.md) 2.3)은 사용자가 게시했다(Latest). v0.1.6 도 게시됨, v0.1.5 는 draft. (2026-10-22 기준 서술)

- 클라이언트 `v0.1.4` 는 2026-10-15 07:27 UTC 에 게시됐다(release run 38696475211, 버전 커밋 `87eacd0`). `v0.1.3`·`v0.1.0` draft 는 게시하지 않고 남겨 뒀다. 릴리스 이력은 [ci-release.md](../ci-release.md) 2.3절.
- 웹 운영 배포는 `51f3a1e`(`/api/version` 으로 확인, 이후 커밋은 `web/` 를 바꾸지 않음). 운영 DB 마이그레이션은 0000~0013 적용(0012 는 2026-10-23 run 39909099575, 0013 은 2026-10-24 run 40074383695. `web/drizzle/`, 실행은 `web-db.yml`. 이 줄의 웹 배포 `51f3a1e` 는 2026-10-15 관찰값).
- 2026-10-19 "웹 기록 표시와 구동기 Esc·목표 보완" 완료, 클라이언트 `v0.1.5` 는 draft 로 그대로 둔다(2026-10-23 결정 7). 열린 확인 사항은 [HANDOFF.md](../HANDOFF.md) 6절, 남은 일은 8절.

## 체크리스트 — 훈련곡 난이도·밀도 강화 (2026-11-04 오후)

사용자 요청 원문(2026-11-04): "생성된 훈련곡이 너무쉬운데 그리고 실제 밀도처럼 나오지도않는듯하고말이야 AI 곡 생성부분을 조금 더강화해봐 그리고 분석은 리플레이 기준으로 해야하는거아니야 아니면 이미 그거대로하고있나 ?" (분석은 판별 trace 기준이라고 답함).

결정(2026-11-04 사용자 답 "A / A / C"): 1 workflow 사용(HANDOFF 5절 규칙). 2 목표 난이도 = 기본은 내 밀도 한계의 100~110%, 최고 강도는 한계를 넘는 115~130%. 3 "실제 밀도처럼 안 나온다" = 표시 NPS 대비 체감이 낮은 것 + 실제 BMS 처럼 밀도가 오르내리는 흐름이 없이 단조로운 것 둘 다.

- [x] D1. 조사 — 훈련곡이 쉬운 원인 진단(보정·범위 자르기·종류별 실제 NPS·LLM 입력), 실제 곡의 밀도 흐름 통계(차트 배치는 저장소에 두지 않음)
- [x] D2. 설계 — [plan/2026-11-04-training-difficulty.md](../plan/2026-11-04-training-difficulty.md)(M1~M11, 단위 V1·V2·V3). 조사 wf_a77a1d3a-0e2, 보고서 04·05, 측정 스크립트 utils/2026-11-04-training-density
- [x] D3. 구현·게이트·문서·커밋·푸시·CI — V2 `efd431c`(한계 보간), V1 `1256944`(범위·흐름·보정·LLM 역할, wf_27721caa-fcf), V4 `555469e`(동시치기 채움·편한 밀도 자르기·생성기 3·프로필 3, wf_11e91586-a4d). 게이트: 웹 2,425 통과·0 실패·build, DB 훈련곡·프로필 15 통과, Rust 골든 `training_contract` 3·`rbms-download training` 1. 측정 6,480곡: 조건 밖 925 → 439(테스트 부채 3.160). 문서: ADR `2026-11-04-adr-training-difficulty.md`, 조사 04·05 구현 결과 절, QA 3.28, 테스트 부채 3.160~3.162(3.162 는 무관 커밋의 macOS ci 에서 본 `rbms-audio` 떠는 시험). GitHub 장애(Minor Service Outage)로 푸시가 500 으로 여러 번 거절돼 재시도함

## 체크리스트 — AI 훈련곡 생성·AI 분석 고도화·로그인 대시보드 (2026-11-04)

사용자 요청 원문(2026-11-04): "AI 기능으로, 1. 사용자가 친 패턴들을 분석해서 사용자가 못치는 패턴, 사용자가 못하는 밀도수준 등을 체계적으로 분석해서 단련용 곡 1분짜리를 생성하는 기능을 만들어줘 2. 현재 AI 분석기능은 매우매우매우 빈약하고 그 범위를 정확하게 커버하지못하고있어. 최대한 고도화시켜봐 3. 로그인한 사용자는 dashboard가 "/" 에서보여야해 iidx-rank 처럼 dashboard에서 보일수있는 내용을 최대한 보여봐".

결정(2026-11-04 사용자 답): workflow 사용(HANDOFF 5절: Workflow 도구만, Fable·Haiku 금지, Opus high·Sonnet xhigh 상한). 생성 방식 = LLM 이 패턴 구성안, 서버가 BMS 로 변환(결정론 분석 결과를 입력으로). 산출물 = 곡 생성 → 내 폴더의 훈련곡 → 구동기에서 바로 받아 플레이(클라이언트 변경 포함). `/` = 기존 홈 유지, 로그인 사용자에게만 대시보드. 다운로드 = 무작위 id 경로의 공개 GET. 훈련곡 판 = 랭킹·검색 포함 전부 반영(제외 조건 없음). 소리 = 클릭 키음 동봉. 분석 버전 올림 + 기존 판·발광표 특징 재계산(운영은 개수 확인 뒤 사용자 `!`). 보관 = 사용자당 20곡, 넘으면 직접 삭제 안내. 클라이언트 = 변경 뒤 release.yml draft 까지(게시는 사용자). 조사 [reference/2026-11-04-ai-training-dashboard/](../reference/2026-11-04-ai-training-dashboard/)(wf_154df280-a53).

- [x] T1. 조사 — 현재 AI 분석 격차, 훈련곡 전달 경로, 대시보드
- [x] T2. 설계 — `docs/plan/2026-11-04-ai-training-dashboard.md`(13단위 U1~U13, 웨이브 W1~W5, 메인 결정 M1~M33. wf_b910ecb0-c5c, 검토 지적 25건 반영, 커밋 `1ce1b5a`)

  진행 기록(2026-11-04): W1(wf_37e0468b-51e) 병합, 통합 게이트 Rust 7,193 통과·웹 2,159 통과(226 건너뜀)·DB 186 통과·빌드·계약 diff 없음. 푸시 `565724d`(0014 파일)·`716a38b`(합성기)·`754b33e`(클라이언트)·`1fd903b`(대시보드 서버), ci run 41751180843 3 OS 통과·web run 41751180821 통과. 로컬 보류 `1dba095`(분석 v3, 버전 상향). release.yml 은 자동 모드가 거부([Production Deploy]) → 사용자 `!` 대기(아래 T5). 노트 초안 scratchpad `release-notes-v0.1.11.md`.

  진행 기록(2026-11-04 W2): Workflow 의 worktree 는 로컬 HEAD 가 아니라 `origin/dev` 에서 만들어진다. 그래서 푸시하지 않은 U2 를 받으려던 U6 이 `git merge` 권한 확인에서 2시간 넘게 멈췄다(wf_cb2a4404-841 중지). U8·U12 결과는 받아 병합(웹 게이트 2,231 통과·build), 커밋 순서를 바꿔 대시보드 화면 `4abffcf` 만 푸시했다. 로컬 보류: `15400cc`(분석 v3), `d8359dd`(재계산 경로). **남은 단위(U6→U7→U9→U10→U11→U13)는 worktree 없이 메인 체크아웃에서 한 단위씩 실행하고 메인이 단위마다 게이트·커밋한다**(U6 wf_7fa5af25-3ad).

  푸시 순서(사용자 취침 중 결정): 0014 마이그레이션에 기대지 않는 커밋(U1 파일·U3·U4·U5, 필요 시 U8)만 먼저 푸시하고 클라이언트 release draft 를 만든다. U2(버전 상향)부터는 로컬 커밋으로 두고, 사용자가 0014 를 운영에 적용(`!`)한 뒤 푸시 → 재계산 count → 사용자 `!` 재계산.
- [x] T3. 구현 — 분석 고도화, 훈련곡 생성·전달(서버·DB 0014·웹), 클라이언트 내 폴더 받기, 대시보드. 13단위 전부. 로컬 커밋(푸시 보류): `15400cc` U2 분석 v3, `d8359dd` U12 재계산 경로, `b64b9b1` U6 약점 프로필(wf_7fa5af25-3ad), `a778d18` U7 훈련곡 서버, `f21727c` U9 점수 기능(wf_a5582232-239), `29d5d41` U10 AI 화면(wf_0821e53d-8ab), `ca4cbc1` U11 훈련곡 화면·대시보드 8·9 패널(wf_7acd0fb6-579). 최종 게이트(ca4cbc1 + 문서): 웹 verify 2,403 통과·240 건너뜀·0 실패, format, build, DB 198 통과. Rust 는 W1 뒤 바뀌지 않아 W1 결과(7,193 통과) 재사용
- [x] T4. 게이트·문서(ADR 5건, QA 3.27, 테스트 부채 3.145~3.159, 조사 문서 구현 결과 절)·커밋·푸시·CI — `647f0a8`·`0208bbe`, web run 41788285525 통과
- [x] T5. 운영 반영(자동 모드가 web-db `status` 읽기 action 과 release.yml 을 모두 거부해 전부 사용자 `!` 몫)
  1. (완료) 사용자 `!` migrate run 41788157636: 0014 `recorded=yes tables=3/3`, up to date
  2. (완료) 메인이 보류 커밋 8개 푸시(`15400cc`~`647f0a8`), web run 41788285525 통과(Rust 변경 없어 ci 는 돌지 않음)
  3. (완료) count run 41790377823(곡 특징 7,901, 판 분석 1,348) → 사용자 `!` analysis-recompute 7회(run 41790508006·41792565369·41793747144·41794800660·41799511420·41800747037·41802104520), 마지막 count 곡 특징 0·판 분석 0·skipped 0. 실측은 테스트 부채 3.149
  4. (완료) 사용자 `!` release run 41803552967 → draft v0.1.11(버전 커밋 `e0ab66f`, 공증 Accepted, 노트 교체 완료, 게시는 사용자). 원래 절차: 끝나면 메인이 `git pull`·`git fetch --tags` 뒤 노트를 [history/2026-11-04-release-notes-v0.1.11-draft.md](2026-11-04-release-notes-v0.1.11-draft.md) 로 교체(`gh release edit v0.1.11 --notes-file ... --draft=true`). 릴리스 실행 중에는 `dev` 에 푸시하지 않는다
  - 남은 정리: 중지한 W2 worktree `.claude/worktrees/wf_cb2a4404-841-{1,2,3}`(패치는 이미 반영)

## 체크리스트 — 발광표 곡 삭제·일별 플레이 시간·최근 활동 어시스트 (2026-11-02)

사용자 요청 원문(2026-11-02): "1. 웹에서, 발광표 10에 popcorian -EX- 의 난이도를 표에서 지워버려 2. 웹에서, 또 다른 분석 그래프로 하루하루 몇시간했는지 볼 수 있는 그래프 및 표도 보이게 해줘 (모드로 변경해서 보이게하면 되겠지) 3. 최근활동에도 어시스트 관련 활동이 보이게해놔".

결정(2026-11-02 사용자 답): 1 workflow 사용(HANDOFF 5절: Workflow 도구만, Fable·Haiku 금지, Opus high·Sonnet xhigh 상한). 2 발광표 삭제 범위 = 표 사본 + 운영 기록까지(SABOTHER 선례 `a6e7ffe`, 운영 삭제는 개수 확인 뒤 사용자 `!`). 3 일별 플레이 시간은 플레이어 페이지 통계 패널의 모드 전환(램프 분포 / 일별 시간). 4 시간은 판 간격 추정(앞 판 끝에서 10분 안이면 그 간격, 넘으면 2분), 한국 시간 자정 기준, 최근 30일, 서버에 저장된 모든 판(코스 포함), 화면에 "추정" 표기. 5 홈 최근 활동은 SCRATCH AUTO 판도 A-SCR 표지와 함께 보임(순위 반영 판만이라는 원칙은 유지). 조사 [reference/2026-11-02-web-three-requests/](../reference/2026-11-02-web-three-requests/README.md)(wf_db20f1ba-f79).

- [x] P1. 조사 — 세 요청의 근거 파일·데이터·결정 지점
- [x] P2. 구현 — U1 발광표 삭제(표 사본·제외 목록·고정 수치 시험·purge SQL), U2 일별 플레이 시간(API·캐시·그래프·표·모드 전환), U3 최근 활동 SCRATCH AUTO 포함
- [x] P3. 통합 게이트·문서(api-spec, web architecture·components, ADR, QA)·커밋·푸시·CI — 커밋 `28085a7`·`8af1a39`·`f737c4d`·`9a2febb`, web run 41332344406 통과, ci run 41332344383 3 OS 통과
- [x] P4. 운영 반영 — chart-purge-count 로 지울 행 수 확인 → 사용자 확인 → 사용자 `!` chart-purge-delete (count run 41332390599: chart 1, score 57, chart_best 1, replay 57, play_trace 57, play_analysis 57, submission_audit 57, chart_pattern 1, 표·코스·폴더·AI 0, 플레이어 1명. 사용자 `!` 삭제 run 41333488160 성공, 삭제 뒤 모든 대상 0)

진행 기록(2026-11-02):

- P2 구현: 워크플로 wf_b8383633-1c2. U1 발광표 삭제 `28085a7`(표 사본 1,033곡·★10 63곡, `ENTRY_MD5_REMOVED` 두 md5, `chart-purge.{count,delete}.sql` 두 md5 일반화, 웹·Rust 고정 수치 시험), U2 일별 플레이 시간 `8af1a39`(`GET /api/fe/players/[playerId]/play-days`, `player-play-days:{loginId}` 태그, 모드 전환 `PlayerStatsPanel`, `PlayDayChart`·`PlayDayTable`·`PlayerPlayDays`), U3 홈 최근 활동 `f737c4d`(`ranked` 판 전부, A-SCR 표지).
- P3 문서(이 작업): api-spec §7.1·§12, ci-release §6, web architecture §1·§5(코스 제출 무효화 서술을 코드에 맞춰 고침), web components §11, ADR 3건(`2026-11-02-adr-popcorian-ex-removed.md`, `-daily-play-time.md`, `-home-activity-scratch-auto.md`)과 acknowledge 색인, QA 3.26(T1~T6)과 테스트 부채 3.141~3.144, 조사 4문서의 구현 결과 절. 아직 남은 것: 문서 커밋·푸시·CI 확인(P3 의 [ ] 유지).
- 게이트(D): 웹 `bun test` 2,004 통과·0 실패(200 건너뜀, DB 통합), `typecheck`·`lint`·`format:check`·`build` 통과, `cargo test -p rbms-table` 93 통과, `rbms-player` `tablesrc::seed` 7 통과, `cargo fmt` 통과. 실행하지 못한 것: `tests/db/scratch-auto-ranking.test.ts` 의 바뀐 기대값(임시 MySQL 필요), play-days Drizzle 쿼리의 창 경계 DB 시험, 브라우저 실화면, 일본어 문구 원어민 감수(테스트 부채 3.141~3.144, QA 3.26).
- P4 는 그대로: 운영 `chart-purge-delete` 는 사용자 `!` 실행 전이다.

## 체크리스트 — 배치 지정·선곡 정보창·밀도·음량·배속 (2026-10-29)

사용자 요청 원문(2026-10-29): "1. 시작 전에 배치를 내가 정하고 미리보기를 하고 그 배치대로 플레이 가능한 기능을 넣어줘 (기록저장도 되어야해 어차피 계속뽑다보면 나올 배치라 그걸 편하게하려고 하는기능) 2. 곡 선택화면에서 곡 정보 표시하는거 조금 더 UI/UX 좋게 만들어봐 지금 너무 중구난방에 text overflow도보여서 좀 보기 힘들어 3. 곡 선택화면에서 밀도(note per second) 도 표시가능하면 좋을듯하네 4. 사운드 조절 (곡선택화면)이 제대로 먹히긴하나 ? 안먹는 느낌인데 5. 플레이 부가기능으로 플레이 배속기능 (100퍼가 기본이고 1퍼씩 조절해서 줄이거나 높이거나 하는 기능)도 만들어줘 / 워크플로우 사용하도록하고 작업 시작해봐".

결정(2026-10-29 사용자 답, 6 은 "2번으로"를 NPS·배치 기억 두 질문 모두 2번으로 읽음): 1 workflow 사용(HANDOFF 5절 규칙: Workflow 도구만, Opus high·Sonnet xhigh 상한, Fable·Haiku 금지). 2 직접 정한 배치의 판은 RANDOM 판으로 저장(그 배치를 내는 RANDOM 시드를 찾아 시드와 함께 저장, 서버·웹·리플레이 형식 변경 없음). 3 배속(100% 아님) 판은 기록을 저장하지 않음(사용자 명시 제외). 4 배속은 재생 속도 자체를 바꿔 피치도 함께 변함, 50~200%, 1% 단위. 5 배치 미리보기는 그 배치를 적용한 실제 노트를 레인에 그려 스크롤하는 형태 + 레인 번호 순서. 6 NPS 는 beatoraja 밀도 값 그대로(평균·최고), 배치 문자열은 앱이 켜져 있는 동안만 모드별 기억.

- [x] B1. 조사 — 배치(셔플·시드 역탐색·선곡 옵션 UI·미리보기), 선곡 정보창 배치와 넘침, 밀도 값 출처, 선곡 음량 경로 재현, 배속(오디오·시계·판정·동영상·기록 차단)
- [x] B2. 설계 — `docs/plan/2026-10-29-feature-upgrade.md`(결정 D1~D6, 메인 추천 M1~M11, 단위 U1~U4 소유권), 조사 wf_a0d0d04b-11f, 커밋 `fcff77c`
- [x] B3. 구현 — 배치 지정·미리보기, 정보창 개편과 밀도, 음량 수리, 배속 (웨이브 1 wf_ab1b5d4e-9fd: U3 `cf8afe5`, U4 `435839e`, U1 `c38a7ea`, U2 `9f1b484`. 병합 뒤 메인이 선곡 배속 표지·props 이름·시작 알림 문구를 더함. 통합 게이트 fmt·clippy 통과, Rust 7,178 통과·0 실패, 메인 수정 뒤 rbms-player 3,186·rbms-cli 142 통과)
- [x] B4. 문서(play-options 10.16·17.6·18절, skin.md, ADR 4건, QA 3.25 V1~V12, 테스트 부채 3.130~3.140, 용어집 6.9, reference-divergences 2026-10-29 절. 문서 wf_1c16adf2-3e9), 커밋 `84795cc`·푸시, ci run 40763070714 3 OS 통과·web run 40763070742 통과. 클라이언트 v0.1.10 draft(release run 40769936701, 버전 커밋 `28785e5`, 앱·dmg 공증 Accepted, 한글 노트, 사용자 `!` 실행), README 선곡 캡처 갱신. 남은 것: 실기 점검 QA 3.25, v0.1.10 게시(사용자)

## 체크리스트 — 어시스트 단위 A-단위 (2026-10-24)

사용자 요청 원문(2026-10-24): "추가 기능으로, 코스모드에서 어시스트 클리어를하면 그것도 웹에서 볼수있게해줘 A-단위 이런식으로". 결정(사용자 "전부 추천대로 그리고 workflow도 사용"): 1 workflow 사용, 2 어시스트 범위 = 지금 단위 인정에서 빠지는 판 전부(SCRATCH AUTO, ASSIST·LIGHT ASSIST 램프, 어시스트 옵션. 게이지가 남은 채 끝냈고 미러·LN 제약은 지킨 판), 3 정식 단위와 따로 기록, 정식이 더 높으면 정식만·A-단위가 더 높으면 둘 다 보임, 4 마이페이지에서 A-단위도 표시 단위로 고를 수 있음, 5 스테이지 정보가 있는 판(v0.1.8 이후)은 소급.

- [x] A1. 조사·설계 — 단위 판정·저장·표시 경로, 마이그레이션 필요 여부, 단위 분해(`docs/plan/2026-10-24-assist-dan.md`)
- [x] A2. 구현 — 서버 판정·저장·API, 웹 표시(배지·마이페이지·순위), 시험
- [x] A3. 운영 반영 — 마이그레이션이 있으면 파일 먼저 커밋·적용(사용자 `!`) 뒤 코드 푸시, 소급(`dan-recompute`)
- [x] A4. 문서·ADR·QA, 게이트, 커밋·푸시·CI

  진행 기록: 설계 wf_dafcd56d-d23 `53804d5`. 웨이브 1(wf_baf39040-fb2) 마이그레이션 0013 `35f77ae`(drizzle 이 낸 두 문장 기본 키 교체가 외래 키 때문에 MySQL 8.4.11 에서 1553 으로 실패해 한 문장으로), 서버. 웨이브 2(wf_0c4bb768-7f6) 웹·문서. 게이트: 웹 1,981 통과·0 실패, DB 161 통과, 빌드, `drizzle-kit generate` 변경 없음. 운영: status run 40073142588(0013 대기) → 사용자 `!` migrate run 40074383695 → status run 40074421795 최신 → 코드 푸시 `bfb4078`·`34e21d1`·`0a73e87`(web CI 40074454401 통과) → dan-recompute-count run 40074592117(scanned 2, eligibleAssisted 1, assistedLegacy 0) → 사용자 `!` dan-recompute run 40074842429(awardedAssisted 1, 정식 0). 클라이언트는 바꾸지 않았다(서버가 `A-` 를 붙인 label 을 보냄).

## 체크리스트 — 다국어·리플레이 대전·랭킹 보기·NOTES RADAR·선곡 UI (2026-10-24)

사용자 요청 원문(2026-10-24): "1. 다국어 지원 (한글, 영어, 일본어) 2. 리플레이를 볼때 해당 리플레이의 배치를 활용하여 나도 플레이하는 모드(battle모드였나? 그거랑비슷한거야) 3. 랭킹 보는 모드 (2, 4, 6 셋중 하나 누르면 해당 곡의 랭킹들을 볼수있어짐) 4. 곡선택에서, NOTES RADAR 구현도 가능하게해줘 CHORD, NOTES, PEAK, SCRATCH, SOF-LAN 이렇게해서 6각형 표시야 5. UI/UX 를 조금 더 꾸며봐봐. 또한 곡선택부분에 보면 곡 + 왼쪽에 스코어도 들어가있는데 이것도 구현하도록하고, 기타 화면에 있는것처럼 조금 더 iidx와 비슷하게끔 구현 진행해봐 현재 r-bms 에있는 내용도 표시 가능하게하고. rival 기능은 당장은 필요없는데 해당 UI 부분에 다른 수치를 넣는다던가 하면되겠지". 참고 화면: IIDX 선곡(NOTES RADAR 6각형 NOTES·PEAK·SCRATCH·SOF-LAN·CHARGE·CHORD, MUSIC DATA·SCORE DATA·RIVAL SCORE DATA 패널, 막대 왼쪽 등급). "restore 끝나면 지시 사항을 끝까지 진행하고, 5시간 세션때문에 멈추면 reset되는 타이밍에 알아서 이어서" — workflow 사용(Workflow 도구만, Fable·Haiku 금지, Opus high·Sonnet xhigh 상한). 세션 안 자동 재개: 매시 17분 Cron 점검(세션 한정, 7일 만료).

- [x] N0. 복원 결과 정리 — 문서-코드 동작 불일치 0, 표현 불일치 10건 문서 수리, 이전 세션 인수인계 커밋 `9fed3c0`
- [x] N1. 조사 — 5개 기능의 현재 코드·원본(beatoraja)·IIDX 기준 조사, 결과 `docs/reference/2026-10-24-*.md` (wf_77c97e35-052, `d2a636c`)
- [x] N2. 설계와 결정 — 통합 계획 `docs/plan/2026-10-24-five-features-plan.md`(wf_25f77f5a-21d, `bca5306`, 웨이브 W1~W6). 결정 묶음 1~21 사용자 답(2026-10-24 원문 "18번까지 전부 추천안대로 19번은 그럼 보류 20,21도 추천대로"): 1~18 추천안 A(웹 다국어·next-intl 포함), 19 곡 미러 보류, 20 미확인 13~18 지금대로, 21 표 코스 막대 PRACTICE 키 = 코스 시작. 확인 부탁 1~3(CRON_SECRET, 웹 화면, 실기)은 사용자 "아마 다 문제없을거야"(실제 확인 결과는 아님), CRON_SECRET 은 구현이 끝난 뒤 2026-10-24 오전 10시 43분에 다시 알림(세션 Cron 6e7a0ed0)
- [x] N3. 다국어(한·영·일)
- [x] N4. 리플레이 배치로 플레이하는 모드
- [x] N5. 랭킹 보기(2·4·6 키)
- [x] N6. NOTES RADAR(6축)
- [x] N7. 선곡 UI 꾸미기(막대 왼쪽 등급, MUSIC DATA·SCORE DATA·다른 수치 패널)
- [x] N9. 표 코스 막대 위 PRACTICE 키로 코스 시작(결정 21, 원본과 같게) (`5014bb6`)
- [x] N8. 통합 리뷰, 게이트, 문서·ADR·QA, 커밋·푸시·CI

  진행 기록: W1(wf_240136df-843) K0 `72726c7`, I0 `b7efac1`(LANGUAGE 행 포함, SETTING_COUNT 98, DISPLAY 탭도 스크롤), R1 `0e74d08`, RK-D `d727923`, RK-W `d74794b`. L1 은 호출부가 없어 clippy dead_code 8건이라 커밋하지 않고 W2 RP-P 가 먼저 적용(패치 보관). W1 게이트: Rust 6,765 통과·0 실패·6 무시, clippy·fmt 통과, 스킨 덤프 통과, 웹 1,818 통과·DB 153 통과(임시 MySQL 8.4.11)·빌드 통과. W2(wf_b6e33e9b-58c): 레이더 저장·칠하기(R2·R4) `54ff02c`, 랭킹 모드·오버레이·스킨 순위 슬롯(RK-M·RK-V·RK-S) `423484b`(SETTING_COUNT 99 RANKING KEYS), 배치 플레이 단축키 J·고스트·L1(RP-P) `30264b8`. 병합 충돌 2곳(`bridge.rs`, `text/mod.rs`)은 메인이 손으로. W2 게이트: Rust 6,866 통과·0 실패·6 무시, clippy·fmt·스킨 덤프·설정 계약 234 통과. W3 로 넘김: 외부 스킨 순위 목록 스크롤(rate 8 쓰기, RK-S 미완) → S3, 기록 모달의 로컬 기록 고스트 진입·내장 선곡 랭킹 머리 곡 제목 → L2. W1 푸시 CI 통과(ci 40001562553, web 40001562460). W3(wf_94f5727d-90f): 색·배치 토큰(D0) `038481b`, 기록 모달·랭킹 줄 배치 치기(L2) `eba8a73`, 커서 차트 분석·스킨 언어(A3·I1) `d75b819`, 막대 등급·썸네일·선곡 보조 값·순위 스크롤(BAR·S3) `b5f15df`. 손으로 합친 곳: `skin_host/tests.rs`(NOT_YET_FILLED 가 비어 상수 삭제), `stage/select/mod.rs` 3줄. W3 게이트: Rust 6,968 통과·0 실패·6 무시, clippy·fmt·스킨 덤프·시트 검사 통과. W2 푸시 CI 통과(ci 40006501338, web 40006501405). N9(표 코스 막대 PRACTICE 키)는 W5 I4 에 넣음. W4(wf_459eabfb-920): 선곡 목록 IIDX 식(D1) `c0bebfa`, 정보창·NOTES RADAR·기록(D2) `90d57d1`, 설정·렌더·메뉴·알림 번역(I2·I3·I5·I6) `7c9bb0d`. 손으로 합친 곳 `text/mod.rs`, `tablesrc.rs`. W4 게이트: Rust 7,062 통과·0 실패·6 무시, clippy·fmt·스킨 덤프·시트·선곡 캡처 통과(캡처를 메인이 직접 봄). W5 로 넘김: 확장 불린을 `op` 에 쓰면 스킨 옵션으로 오인되는 로더(`loader/track.rs` `is_builtin_option`), 경로 이중 표시(`info.lua` 머리와 목록 위), 남은 영어(설정 미리보기·스킨·플레이 메뉴 값, ir_session·ir_sync·record_sync IR 줄, 키 편집기 줄 이름, 스테이지 알림의 notify_text 이전), 용어집 새 용어 → DOC. W5(wf_61981d30-e03): 선곡 번역·코스 막대 PRACTICE 키(I4, N9) `5014bb6`, 기본 스킨 세 언어·확장 불린 op 로더 수리·경로 이중 표시(I7) `eadde84`, 남은 플레이어 문구(I8, 계획 밖 정리 단위) `f82e6a9`, 웹 다국어 기반 next-intl 4.14.9(WI0) `eb5ddbb`. 충돌 0. W5 게이트: Rust 7,129 통과·0 실패·6 무시, clippy·fmt·스킨 덤프(세 언어)·시트 통과, 웹 1,834 통과·빌드 통과. 메인 결정: 루트 레이아웃이 언어 쿠키를 읽어 웹 전 페이지가 요청마다 렌더(정적 셸 없음, `instant = false`, 데이터 캐시는 유지)되는 것을 받아들임(M11 쿠키 방식의 대가, 대안 `app/[locale]` 이동은 ADR 에 기록). W6(wf_2498787d-a5b 는 세 시간 한도로 5단위가 모두 시작 직후 끊겼고 남은 worktree 가 없어 wf_4b3aa1c6-c35 로 다시 실행): AI·설정 화면(WI1) `8d01908`, 셸·탐색 화면과 사이드바 언어 선택(WI2) `c9404f7`, AI 결과 언어·오류 코드 번역 도우미(WI4) `0405496`, 페이지·메타데이터·공용 기능(WI3)과 메인 수리 `b0cf509`, 문서(DOC) `0434628`. 메인 수리: 내비게이션 라벨을 `NAV_ITEMS.labelKey` + `common.nav` 하나로(WI2·WI3 겹침), 셸 바닥 단추 수를 공용 상수 3 으로, 리치 텍스트 태그를 못 읽는 중복 ICU 시험 삭제(WI2 의 `i18n-icu-format.test.ts` 가 같은 검사를 태그까지 함), next-intl 요청 설정과 시험 공급자에 `timeZone`(표시 시간대 Asia/Seoul)을 넣어 `ENVIRONMENT_FALLBACK` 제거. W6 게이트: 웹 1,930 통과·0 실패, DB 153 통과(임시 MySQL 8.4.11), 포맷·빌드 통과. Rust 는 W6 에서 바뀌지 않아 W5 게이트(7,129 통과)를 그대로 씀. 마지막 푸시 CI: `ea205f6` 의 ci 3 OS 통과(40045739584), web 은 시험 1개 실패(40045739556: `mutation-error-toast.test.ts` 가 sonner 전역 저장소에 다른 시험 파일이 남긴 토스트를 읽음, CI 파일 순서에서만 드러남). 시작 때도 비우게 고쳐 로컬에서 그 순서로 재현·해소 확인 뒤 `69d86a7`, web CI 통과(40046745698).

## 체크리스트 — Stella·코스·단위와 클라이언트 보완 (2026-10-23)

사용자 요구 원문 8개와 조사 보고는 [reference/2026-10-23-stella-course-dan-survey.md](../reference/2026-10-23-stella-course-dan-survey.md). 사용자 결정(2026-10-23 원문): "1-11 추천대로 / 12. st, sl 둘 다 구현 / 13 - 16 추천대로 / 17. 아마 전곡 다 업로드가능할건데 일단 업로드할 준비만해두고 조사한 기록을 나한테 맨마지막에 알려줘 / 18. DP도 포함 / 19. 맞어 / 20. 추천대로 / 21. 좋아 너가말하나 3개 다 iidx까지 구현 하고 나머지도 추천대로 (0%)". workflow 사용(Workflow 도구만, Opus high·Sonnet xhigh 상한, Fable·Haiku 금지). v0.1.7 실기(QA 3.20) 결과는 아직 받지 않았다(요구 1~3 을 실기 보고로 다룬다).

결정(질문 번호 그대로): 1 패널 키 배치·확장 id 지금대로. 2 9키 행 이름 공유 지금대로. 3 등급 이름·색·ASSIST EASY 게이지 = 등급 0·웹 순위 키 지금대로. 4 Inter Bold 유지. 5 panels-1: 스킨 헤더의 확장 지원 표시가 있을 때만 재배정 키. 6 코스 제출에 게이지 종류를 더해 `course_best.assist_grade` 를 채움. 7 v0.1.5 draft 그대로 둠. 8 SCRATCH AUTO 노트 색 = PLAY 전역 RGBA 한 값(외부 스킨 포함, 알파 = 불투명도, 저장값 없으면 `#30E050`). 9 노트를 1개 이상 친 판의 Esc 는 로그인과 상관없이 결과 화면, 코스 도중 Esc 는 FAILED 코스 결과까지, 결과 판정 수는 저장값과 같게. 10 폴더 스택(원본 BarManager)으로 커서 복원. 11 임의 깊이 폴더 = 표 묶음 > 표 > 레벨, 표 코스 폴더. 12 Stella st 와 Satellite sl 둘 다. 13 Vercel Cron(UTC 15:00)이 원본을 받아 운영 DB 에 저장, 클라이언트도 원본 직접·하루 지나면 다시 받음. 14 Stella·단위는 출처 표기, 발광 insane1 은 흔적 제거 유지. 15 직접 zip 링크만 앱이 받아 풀고(새 의존성 `zip` 승인) rar·7z·HTML 은 브라우저로, 모달에 "차분만, 음원은 곡 URL" 안내. 16 표 레벨 안 흐린 없는 곡 막대 + 설정의 전용 다운로드 폴더(곡 폴더 목록에 자동 포함). 17 곡 미러는 업로드 준비(도구·설계)만 하고 조사 기록을 마지막에 보고. 18 GENOSIDE 2018 SP 22 + DP 22 + Stella·Satellite 표 코스. 19 서버가 코스 기록으로 단위를 자동 판정해 `user_dan` 에 넣고 마이페이지에서 표시할 단위를 고름. 20 단위 인정 = 게이지가 남은 채 끝낸 판, 미러·LN 제약 준수, 어시스트·SCRATCH AUTO 제외. 21 코스 게이지 설정 LR2(기본)/BEATORAJA/IIDX, 설정이 코스 제약 `gauge_lr2` 보다 우선, IIDX 실패선 0%.

운영 반영 승인(2026-10-23 사용자 원문 "3번은 승인 그냥 바로 진행해놔"): 이 체크리스트의 운영 반영(마이그레이션 0012 운영 적용, Vercel 환경 변수 등록)은 다시 묻지 않고 진행한다. 자동 모드가 거부하면 우회하지 않고 명령을 보여 `!` 실행을 요청한다. 시크릿 값은 대화·로그에 남기지 않는다. 클라이언트 release.yml 실행은 이 승인에 들지 않는다.

- [x] F0. 결정 기록 — 2026-10-22 ADR 5건 상태를 사용자 확인으로, 미확인 목록 정리, 요구 원문·조사 보고 저장 (`e2da295`, `1169efb`)
- [x] F1. 설계 — 묶음별 상세 설계(`docs/plan/2026-10-23-*.md`), 파일 소유권, 마이그레이션 계획 (workflow wf_98aa6bb9-ae7, `3c0cd22`: 설계서 5개 `docs/plan/2026-10-23-{client-small,select-tree-download,course-gauge-data,web-course-dan-tables,song-mirror-prep}.md`, 교차 검토와 메인 결정 `design-review.md` 10절, 실행은 그 3.2절 웨이브 1~7)
- [x] F2. 클라이언트 작은 묶음 — 8 SCRATCH AUTO 색, 9 Esc 결과 화면, 5 패널 키 스킨 opt-in (웨이브 1 `9e39262`, 통합 게이트 Rust 6,382 통과·0 실패)
- [x] F3. 선곡 폴더 스택과 표 — 10·11 폴더 스택·커서 복원, 12 Stella·Satellite 기본 표, 13 클라이언트 자동 다시 받기, 표 코스 폴더
- [x] F4. 없는 곡과 다운로드 — 16 흐린 없는 곡 막대·다운로드 폴더, 15 모달·zip 받기·브라우저 열기
- [x] F5. 코스 게이지와 코스 원천 — 21 코스 게이지 LR2/BEATORAJA/IIDX, 6 제출 게이지 종류, 18 GENOSIDE 2018 SP·DP 44 + 표 코스 가져오기
- [x] F6. 웹 — 6 `course_best.assist_grade`, 18 코스 등록·출처(14), 19·20 단위 자동 판정·마이페이지, 13 표 매일 갱신(Vercel Cron + DB), 12 Stella·Satellite 표 페이지. 마이그레이션 파일 먼저 커밋 → 사용자 승인으로 운영 적용 → 코드 푸시
- [x] F7. 곡 미러 준비 — 17 R2 업로드 도구·설계와 조사 기록(실행하지 않음, 마지막 보고)
- [x] F8. 통합 리뷰와 수리 (wf_10322c71-7d7: 확인 5건 수리 `45d09fd`·`76e026a`, 반박된 작업장 스캔도 근본 수리)

  진행 기록: 웨이브 1(wf_53d3eb78-f46) F2 U-A·U-B·U-C, F5 C1, F3 D1, F6 W1 → `9e39262`(커밋 사고: 마이그레이션 전용 커밋에 웨이브 전체가 섞임, [feedback](../feedback/2026-10-23-stage-check-before-commit.md)), `db0aa7c`. 운영 0012 적용(사용자 `!` 실행, run 39909099575, 7/7). 웨이브 2(wf_8fbc1c6e-18e) F5 C2 `9f8dfbc`, C5 `f174f2b`, F3 U1 `fc23232`, F6 W2 `db534d1`(게이트 Rust 6,465·웹 1,512 통과, 0 실패). F6 W5 는 W6 과 함께 B2 로 보류(패치 보관). 웨이브 3(wf_088ab9d0-3ca, 세션 한도로 5단위가 끊겨 wf_a67f8781-768 이 같은 worktree 에서 이어받음) F3 U2 `2787264`, DP 제목 88개 `ea5829d`, U6 `6998d95`, U3 `519d7d6`, F5 C3 `c4fcdfa`, F7 U1 `fbae422`, F6 W3 `c79f53f`(게이트 Rust 6,550·웹 1,590 통과, 0 실패). Windows 해제 수리 `a6dc73c`(ci 3 OS 통과). 사이에 사용자 요청으로 `架空ユリカゴ　 [SABOTHER]` 웹 삭제(`a6e7ffe`, 운영 run 39927201095, [ADR](../acknowledge/2026-10-23-adr-chart-removed-at-owner-request.md)). 웨이브 4(wf_9f61ed7d-64e) C6 `a52d9a3`, U4 `0ff2077`, C4 `47e8f70`(코스 시작 때의 COURSE GAUGE 로 스테이지 판정, 메인 수정 포함), W4 `d57c6c2`. 웨이브 5(wf_ceae3e00-e38) U5 `0247561`, W6(보류한 W5 포함) `942ed71`. 웨이브 6(wf_6dc77b43-fac) D2 `8d0a62a`, W7 `f2d8ce5`, W8 `608eae7`, W9 `df52b3c`. 웨이브 7(wf_1b82225e-f89) D3 `5a0eacf`(게이트 Rust 6,611 통과·0 실패, 스킨 덤프 통과, 웹 마지막 1,808 통과). 운영: courses-seed-count(run 39938376095: SP 22·DP 22 inserted), tables-refresh-count(run 39938388900: st 2,350·sl 2,497 저장 가능) 끝, courses-seed·tables-refresh-force 는 그 뒤 사용자 `!` 로 실행했다(run 39946701885, 39946847395). CRON_SECRET 등록은 사용자. F8 통합 리뷰는 wf_10322c71-7d7.
- [x] G. ADR·문서, 전체 게이트, 커밋·푸시, CI, 운영 반영(사용자 승인), 실기 점검표(QA) 추가 (`92a0caa`, 운영: courses-seed run 39946701885, tables-refresh-force run 39946847395. CRON_SECRET 은 사용자)
- [ ] R. 실기 결과(QA 3.20 은 v0.1.7, 3.21·3.22 는 v0.1.8) 수리 — 결과를 받으면
- [x] D. Discord 상태 표시(2026-10-23 사용자 요청 "discord에 게임으로 인식되게하는 기능", 답 "좋아 1번대로 하도록하고 Application 만들어서 아이디는 1563156237539999865 / 아이콘이나 기타 꼼꼼하게"). 결정: workflow 사용, v0.1.8 draft 전에 넣음, Rich Presence(로컬 IPC, 새 의존성 없음)로 곡 제목·난이도·모드·코스·경과 시간, 설정 DISCORD STATUS 기본 켬(2~4 는 답이 없어 메인이 추천안으로 정함, 사용자 미확인). Application ID 1563156237539999865(비밀 아님, `apps/rbms-player/src/discord_presence.rs` 의 `DISCORD_APPLICATION_ID`). Developer Portal(앱 아이콘·설명·태그·Art Asset `rbms`)은 사용자 요청 "너가 직접 미리 다 해놔" 로 메인이 Claude in Chrome 으로 설정했다. 설계 `d7892ad`, 구현 `3d21944`, 문서 `41f1a1b`, [ADR](../acknowledge/2026-10-23-adr-discord-rich-presence.md)

## 체크리스트 — 클라이언트 기능 고도화: 옵션 패널·램프·색상·글꼴 (2026-10-22)

사용자 지시(2026-10-22) 요지: (1) SCRATCH AUTO 등 플레이 옵션 토글을 A(START)·A+W 패널에서 바로 바꾸게, (2) A·W·A+W 패널을 IIDX 옵션 화면(키 그림 + 연결선 + 값 전체를 세로로 나열, 고른 값 주황 강조) 처럼, (3) 클리어 램프 세분화(ASSIST HARD·ASSIST EXHARD 등), (4) 레인·노트 색상과 불투명도를 각각 조절, 스킨 세부 조절 확대, (5) 글꼴 가독성(안티에일리어싱, 저화질 느낌 해소). 참고 이미지는 IIDX 옵션 화면 3장. 사용자 결정: workflow 사용(이 프로젝트 규칙: Workflow 도구만, Opus high·Sonnet xhigh 상한, Fable·Haiku 금지).

- [x] E0. 조사 — [option-panels](../reference/option-panels.md), [clear-lamps](../reference/clear-lamps.md), [skin-color-customization](../reference/skin-color-customization.md), [font-rendering](../reference/font-rendering.md)(workflow wf_90e33476-4e9, 종합 검토가 코드 대조로 4건 정정)
- [x] E1. 설계 확정 — 사용자 지시 "끝까지 다 구현해놔"(2026-10-22)에 따라 질문 없이 종합 검토 추천안 L1~L4·P1~P5·C1·C2·F1 을 모두 A(P2 는 A')로 정함. 2026-10-09 사설 id 철거 결정의 일부 변경(불린·이벤트 확장 대역 21000~)은 ADR 로 남기고 보고
- [x] E2-1. 1단계(병렬, workflow wf_7444d7a7-d9f): W1a 글꼴 엔진 `f03beb3`, W1c 색 데이터 층 `49dfbd3`, W1b 램프 등급 클라이언트 `4d57c2a`(통합 게이트 Rust 6,206 통과·0 실패). W2c 웹 램프 등급: 사용자 승인(2026-10-22 "마이그레이션도 니가하고") 뒤 마이그레이션 `8d85b32` 운영 적용(web-db run 39693988962, 0011 recorded) → 웹 코드 `64c6120`(웹 1,485 통과·0 실패)
- [x] E2-2. 2단계(병렬, workflow wf_83280bf0-bdb): W2a 패널 Rust·확장 id(이벤트 21000~, 불린 21100~)·F1 홀드 키·IR 등급 `7746932`, W2b 노트 색 곱셈·색 행 메뉴 `7459bf7`(통합 게이트 Rust 6,238 통과·0 실패). 푸시는 3단계(기본 스킨 라벨)와 함께
- [x] E2-3. 3단계(병렬, workflow wf_59a0a66f-73f): W3a 기본 스킨 IIDX 식 패널·램프 등급 표시·굵은 글꼴 `0c450db`, W3b 플레이 색 행·순백 노트 시트 `5192bbb`(저장값 없을 때 캡처 94장 화소 동일, 통합 게이트 Rust 6,244 통과·0 실패, 스킨 덤프 경고 0). 2~3단계 푸시
- [x] E2-4. 통합 리뷰(발견→검증, workflow wf_efddd39c-0ee: 확인 7·거절 2·검증 미완 7)와 수리(workflow wf_ed445327-c90). 수리 13건: lamps-1~3 `242397f`(코스 스테이지를 실제로 끝난 CLASS 계열 게이지로 저장·전송, 재전송 게이지 수리 포함, refold 스캔 좁힘, 내장 막대 LED 등급 색), panels-2~4 `3f058f4`, colors-1·2와 LN 전용 색 행 `c1c992e`, font-1~3 `f52e170`, web-1·3와 등급 백필 액션 `47a7f9c`. `panels-1`(외부 스킨 위 표시 없는 설정 변경)은 고치지 않고 남김(HANDOFF 6절 13). 운영 낡은 등급 행 0(web-db run 39733088817).
  - 수리 단계는 2026-10-22 사용자 지시("된곳까지만 일단 스톱 나중에 다시재개")로 한 번 정지했고, 재개 후 완료했다.
- [x] E2-5. ADR 5건(`acknowledge/2026-10-22-adr-{assist-lamp-grade,option-panel-layout,rbms-extension-ids,skin-colour-rows,ui-text-device-pixels}.md`: 램프 등급, 옵션 패널 배치, 확장 id 대역 21000~ 로 2026-10-09 결정 부분 변경, 색 행, UI 글자 장치 화소·굵은 글꼴 에셋)와 문서 갱신(reference 4종, `ir-api`, `ai-features/server`, `backend/{data-model,api-spec}`, `web/architecture`, HANDOFF, PROCESS 와 play-options·skin·theme·crates·architecture·QA 수동 점검표). 문서 커밋은 메인이 한다.
- [x] G. ADR·문서 갱신, 전체 게이트(마지막 Rust 6,269 통과·0 실패, 웹 1,491·DB 122 통과), 단계별 커밋·푸시(`f03beb3` ~ `47a7f9c` 와 문서 커밋), 운영 DB 마이그레이션 0011(run 39693988962), CI(ci run 39733082740·web run 39733082784 통과). 설정 설명 문구의 옛 램프 이름 `ASSIST EASY at best` 도 문서 커밋에서 고침. 남은 것은 사용자 실기와 확인(HANDOFF 6절 13·14, 8절)
