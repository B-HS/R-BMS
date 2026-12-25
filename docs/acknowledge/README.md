# docs/acknowledge — 결정 기록 색인

> 최종 갱신 2026-12-25 (2026-12-02 와 2026-12-24 절이 더해져 있다. 2026-12-24 의 ADR 23건은 Duet 작업의 결정이고 흐름은 [history/2026-12-25-duet-work.md](../history/2026-12-25-duet-work.md)) · 이전: 최종 갱신 2026-11-19 · 대응 커밋 `b47398a`·`e62240d`·`c4e75c2`·`df80201`·`80ca8d5`·`1eb4768`·`3c546d3`·`37e8ddd`·`51f4884`(구현)와 `fe1f427`(계획·진행 기록. 램프 반 쪼개기 U10 은 구현 전) (2026-11-19 절과 ADR 아홉 건, 미확인 39~47번을 더했다. 아홉 건 중 램프 반 쪼개기는 계획만 있는 ADR 이다. 이전: 최종 갱신 2026-11-04 · 대응 커밋 2026-11-04 AI 훈련곡 작업(커밋 예정) (2026-11-04 절과 ADR 다섯 건, 미확인 34~38번을 더했다. 이전: 최종 갱신 2026-11-02 · 대응 커밋 `28085a7`·`8af1a39`·`f737c4d` (2026-11-02 절과 ADR 세 건을 더했다. 이전: 최종 갱신 2026-10-29 · 대응 커밋 `cf8afe5`·`435839e`·`c38a7ea`·`9f1b484`(웨이브 1)(2026-10-29 절과 미확인 30~33번을 더했다))))

사용자 결정, 합의, 전제를 둔다. 2026-10-14 부터 새 결정은 결정 1건 = 파일 1개의 ADR(`YYYY-MM-DD-adr-<슬러그>.md`, 머리: `최종 갱신 · 대응 커밋` 과 `상태 · 결정일 · 결정자 · 커밋`, 절: 배경 / 결정 / 이유 / 기각된 대안 / 영향과 관련 파일 / 날짜와 사용자 원문)로 쓴다. 그 전의 파일은 여러 결정을 한 파일의 표로 묶는다. 결정이 바뀌면 옛 파일의 결정 문장은 고치지 않고, 바뀐 행 끝에 "대체됨: <새 파일>" 을 더하고 그 파일의 상태 줄과 이 색인의 상태를 함께 바꾼다.

상태: 유효 = 지금 코드와 운영의 근거. 일부 대체됨 = 파일 안의 표시된 행만 대체됨. 대체됨 = 이력으로만 둔다.

## 2026-10-12 ~ 10-19 세션의 ADR

결정일 순서. 같은 날은 결정이 나온 순서에 가깝게 둔다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-10-14-adr-scratch-auto-rule.md](2026-10-14-adr-scratch-auto-rule.md) | SCRATCH AUTO: 턴테이블 노트는 초록·판정에서 빠진 없는 노트, 그 판도 최고 기록·이력·리플레이·전송, 램프 LIGHT ASSIST(2026-10-14 사용자 확인), 규칙 세대 3, 옛 세대의 SCRATCH AUTO 판(사용자 DB 37판)은 램프·이력만 | 2026-10-14 | 유효(결정 4 의 램프 LIGHT ASSIST 는 그대로이고 그 안을 등급으로 나눈다: [어시스트 등급](2026-10-22-adr-assist-lamp-grade.md)) |
| [2026-10-14-adr-save-and-send-every-played-run.md](2026-10-14-adr-save-and-send-every-played-run.md) | 사람이 친 판은 어시스트와 상관없이 전부 저장·리플레이·전송. 넓힌 판정 판은 최고 기록·순위만 제외(2026-10-14 사용자 확인) | 2026-10-14 | 유효 |
| [2026-10-14-adr-assisted-course-submission.md](2026-10-14-adr-assisted-course-submission.md) | 어시스트 곡이 낀 코스도 코스로 보낸다(`scratch_auto`·`assist` 선택 필드), 서버는 단일 곡과 같은 정책 | 2026-10-14 | 유효 |
| [2026-10-14-adr-scratch-auto-ranking-toggle.md](2026-10-14-adr-scratch-auto-ranking-toggle.md) | SCRATCH AUTO 판도 순위에 올림. 최고 기록을 SCRATCH AUTO 여부로 나눔(마이그레이션 0002), 서버 API 의 목록은 기본 숨김 + `include_scratch_auto` 토글(클라이언트가 파라미터를 싣지 않아 그대로), 웹 화면의 토글은 2026-10-19 부터 기본 켬, `A-SCR` 표지 | 2026-10-14, 화면 기본값 변경 2026-10-19 | 유효(웹 화면의 기본값은 켬으로 바뀜: [웹 클리어·플레이 기록](2026-10-19-adr-web-clear-and-play-history.md)) |
| [2026-10-14-adr-score-target-fallback.md](2026-10-14-adr-score-target-fallback.md) | 목표 점수가 없을 때의 TARGET FALLBACK(기본 RATE AAA)과 RATE CUSTOM, 화면이 실제 목표를 말함 | 2026-10-14 | 유효 |
| [2026-10-14-adr-settings-enter-next-value.md](2026-10-14-adr-settings-enter-next-value.md) | 설정 화면의 스위치·선택 행 Enter = 다음 값, 닫기는 Esc 만 | 2026-10-14 | 유효 |
| [2026-10-14-adr-same-layout-retry.md](2026-10-14-adr-same-layout-retry.md) | 결과 화면에서 파란 건반 + START = 같은 시드·옵션으로 다시 | 2026-10-14 | 유효 |
| [2026-10-14-adr-default-insane-table.md](2026-10-14-adr-default-insane-table.md) | 발광 난이도표: 스냅샷 커밋, 웹 사본 주소 제공, 실행 파일 내장, 한 번만 등록(`seeded_default_tables`) | 2026-10-14 | 일부 대체됨: 결정 2 의 출처·삭제 요청 문구와 출처 표기 → [표 페이지](2026-10-14-adr-table-page-no-source-notice.md) |
| [2026-10-14-adr-user-folders.md](2026-10-14-adr-user-folders.md) | 사용자 폴더: 웹 편집, 클라이언트 전용 읽기 API, 선곡의 MY FOLDERS, v1 비공개 | 2026-10-14 | 유효 |
| [2026-10-14-adr-production-db-operations.md](2026-10-14-adr-production-db-operations.md) | 운영 DB 작업은 `web-db.yml` + 저장소 시크릿 `WEB_DATABASE_URL`, 실행은 메인(파괴적 작업은 승인 뒤). `vercel env` 경로 기각 | 2026-10-14 | 유효 |
| [2026-10-14-adr-vercel-git-deploy.md](2026-10-14-adr-vercel-git-deploy.md) | Vercel Git 연결, 운영 브랜치 `dev`, 루트 `web`, Preview 없음, `prod` 기각 | 2026-10-14 | 유효 |
| [2026-10-14-adr-release-policy.md](2026-10-14-adr-release-policy.md) | 릴리스는 태그 + draft 까지 자동, 게시는 사용자. 자격 증명은 빌드 전에, 로컬 검증 스크립트, `signing-check` | 2026-10-12 ~ 10-14 | 유효(`v0.1.3` draft 를 지우지 않은 예외는 [v0.1.4 릴리스](2026-10-14-adr-v0-1-4-release.md)) |
| [2026-10-14-adr-macos-app-bundle-dmg.md](2026-10-14-adr-macos-app-bundle-dmg.md) | macOS 는 공증 티켓을 붙인 `R-BMS.app` + dmg. 맨 실행 파일은 티켓을 붙일 수 없어 기각 | 2026-10-14 | 유효 |
| [2026-10-14-adr-layout-seed-range.md](2026-10-14-adr-layout-seed-range.md) | 새 배치 시드는 2^53 미만, 서버는 범위 밖 시드를 0 으로 받아 판을 거절하지 않음. KNOWN ISSUE 1건 | 2026-10-14 | 유효 |
| [2026-10-14-adr-release-toolchain-pin.md](2026-10-14-adr-release-toolchain-pin.md) | 릴리스 빌드 툴체인을 `rust-toolchain.toml` 과 같은 1.95.0(`dtolnay/rust-toolchain@master`)으로 | 2026-10-12 | 유효 |
| [2026-10-14-adr-table-page-no-source-notice.md](2026-10-14-adr-table-page-no-source-notice.md) | 발광 표 페이지·응답·곡 데이터에서 다른 사이트의 흔적을 뺀다(출처·삭제 요청 문구, 정보 패널·카드의 출처, `original_url`·`mirror_of`, 곡 `comment`·artist 주소). 곡 다운로드 링크(`url`·`url_diff`·`name_diff`)는 남긴다 | 2026-10-14, 추가·정정 2026-10-15 | 유효(파일 안: 첫 결정의 "정보 패널 출처 유지"는 추가 결정이, 추가 결정 2 의 다운로드 링크 삭제는 정정이 대체. 현재 상태 절이 정본) |
| [2026-10-14-adr-judge-count-consumed-notes.md](2026-10-14-adr-judge-count-consumed-notes.md) | 점수 제출의 판정 수 검사는 노트를 소비한 판정만(空POOR 제외, 9K 는 BAD 제외). 空POOR 400 사고의 수정 | 2026-10-14 | 유효 |
| [2026-10-14-adr-ir-error-field-display.md](2026-10-14-adr-ir-error-field-display.md) | 서버는 운영에서도 오류 `details` 의 `field`·`reason` 만 내고, 결과 화면 `IR ERROR:` 줄과 기록 상세가 코드·필드·이유를 보인다 | 2026-10-14 | 유효 |
| [2026-10-14-adr-v0-1-4-release.md](2026-10-14-adr-v0-1-4-release.md) | `v0.1.0`·`v0.1.3` draft 는 두고, 다음 릴리스는 S19 고도화까지 넣은 `v0.1.4`(2026-10-15 게시됨) | 2026-10-14 | 유효 |
| [2026-10-14-adr-record-sync.md](2026-10-14-adr-record-sync.md) | 로컬 이력 전체를 서버로 동기화(자동+수동, 리플레이 포함), 판별 서버 상태 기록, 거절 판은 다시, 옛 SCRATCH AUTO 제외, 서버는 같은 초 멱등 | 2026-10-14 | 일부 대체됨: 결정 2 의 거절 재전송 시점 → [거절 재전송](2026-10-15-adr-record-sync-refusal-resend.md) |
| [2026-10-14-adr-abandoned-run-saved.md](2026-10-14-adr-abandoned-run-saved.md) | Esc 중도 포기 판도 FAILED 로 저장·전송(남은 노트는 놓침) | 2026-10-14 | 일부 대체됨: 결정 2(판정 없는 판 제외)·결정 3 의 코스 부분(코스 도중 Esc 무기록) → [Esc 판 ADR](2026-10-15-adr-escape-keeps-every-run.md). 결정 2 는 2026-10-19 에 사용자가 "노트를 하나도 치지 않은 판"이라는 새 기준으로 되살렸다(그 ADR 의 결정 7) 결정 1 의 "결과 화면 없이"는 2026-10-23 [Esc 결과 화면 ADR](2026-10-23-adr-escape-shows-the-result.md) 가 대체 |
| [2026-10-14-adr-play-hitch-criteria.md](2026-10-14-adr-play-hitch-criteria.md) | 플레이 중 렉의 기준: 프레임 스레드에 I/O·큰 할당·잠금·동기 네트워크 없음, 헤드리스 프레임 처리 p99 1 ms 미만, 오디오 언더런 0, 로딩·결과 진입 끊김 없음 | 2026-10-14 | 유효 |
| [2026-10-15-adr-avgjudge-reference-definition.md](2026-10-15-adr-avgjudge-reference-definition.md) | `avgjudge` 는 원본 정의(평균 절대 오차, 놓친 노트 1초), 치우침은 `extra.mean_offset_us`, 본문에 `extra.rule_version`. 규칙 세대 4, 옛 행 값은 최고 기록에서 빼고 재전송은 0 | 2026-10-15 | 유효 |
| [2026-10-15-adr-event-time-judging.md](2026-10-15-adr-event-time-judging.md) | 입력은 들어온 시각(키는 받은 순간, 컨트롤러는 gilrs 시각)으로, 스윕·지연 릴리스·지뢰·HCN 틱·GAS 는 그 시각 순서로. HCN 틱은 경과 시간, 게이지가 빈 순간 판정 멈춤, 리플레이 `clock` 세대(EVENT/FRAME) | 2026-10-15 | 유효(배경의 원본 서술은 정정 표기 있음. 결정 6 의 컨트롤러 버튼 디바운스 방식은 [키보드 시각](2026-10-15-adr-keyboard-input-timing.md) 남은 한계 4 가 대체, 남은 한계 PERF-2 는 같은 ADR 이 해소) |
| [2026-10-15-adr-total-override-assist.md](2026-10-15-adr-total-override-assist.md) | TOTAL 덮어쓰기(>0)는 넓힌 판정과 같은 어시스트(저장·전송, 최고 기록·순위 제외), 리플레이에 TOTAL 기록·재생은 기록값, 업로드는 안 함 | 2026-10-15 | 유효 |
| [2026-10-15-adr-failed-run-bp-unreached.md](2026-10-15-adr-failed-run-bp-unreached.md) | 게이지 사망 판의 BP 에 도달하지 못한 노트를 넣는다(`min_bp_with_unreached`), 옛 행은 판정 수에서 계산해 비교 | 2026-10-15 | 유효 |
| [2026-10-15-adr-course-stage-combo.md](2026-10-15-adr-course-stage-combo.md) | 코스 곡별 기록의 max_combo·풀콤은 스테이지 콤보로, 화면·다음 스테이지는 코스 콤보. 코스 램프는 원본 규칙(코스의 끊김 없는 연속, 2026-10-15 사용자 확인) | 2026-10-15 | 유효 |
| [2026-10-15-adr-full-combo-condition.md](2026-10-15-adr-full-combo-condition.md) | 풀콤 = 끝에 남은 콤보가 지나간 노트 수(원본 `BMSPlayer.java:868`). 5K·PMS 의 마지막 노트 뒤 空POOR 는 풀콤을 깬다 | 2026-10-15 | 유효 |
| [2026-10-15-adr-long-note-body-notes.md](2026-10-15-adr-long-note-body-notes.md) | 같은 레인 롱노트 몸통 안의 일반 노트는 원본처럼 레인에서 빼 배경음으로(지뢰는 버림), 머리 칸·삼킴 규칙도 원본대로. 곡 DB `PARSER_VERSION` 3(지금은 5) | 2026-10-15 | 유효 |
| [2026-10-15-adr-unpaired-long-note-heads.md](2026-10-15-adr-unpaired-long-note-heads.md) | 끝나지 않은 롱노트 머리는 디코더가 지우고 노트 수 정의를 `rbms-model` 한 곳에. 판정 엔진 `total_notes` 와 같은 값 | 2026-10-15 | 유효 |
| [2026-10-15-adr-escape-keeps-every-run.md](2026-10-15-adr-escape-keeps-every-run.md) | Esc 판은 노트를 하나라도 쳤으면 FAILED 저장·전송, 노트를 하나도 치지 않은 판(PG·GR·GD·BD 0, 쥔 롱노트 없음, 지나간 노트의 POOR·빈 POOR 만 있어도)은 저장·전송하지 않음(결정 7, 2026-10-19 사용자 지시). 코스 도중 Esc 는 남은 노트가 없으면 정상 판정, 있으면 곡 기록 + FAILED 코스 기록까지(그 스테이지에서 친 노트가 없으면 그 곡은 뺌). 앱 종료·코스 스테이지 사이에서 나감도 같은 규칙 | 2026-10-15, 결정 7 추가 2026-10-19 | 일부 대체됨: 결정 1·2 의 "선곡으로 나감"과 기각 대안 "코스 Esc 때 코스 결과 화면" → [Esc 결과 화면 ADR](2026-10-23-adr-escape-shows-the-result.md). 무엇을 저장·전송하는지와 결정 3~7 은 유효 |
| [2026-10-15-adr-record-sync-refusal-resend.md](2026-10-15-adr-record-sync-refusal-resend.md) | 저절로 시작한 동기화는 같은 클라이언트·서버 빌드에서 이미 거절된 판을 다시 보내지 않는다. 빌드가 바뀌거나 SYNC RECORDS NOW 면 다시 | 2026-10-15 | 유효(사용자 미확인) |
| [2026-10-15-adr-app-icon.md](2026-10-15-adr-app-icon.md) | 앱 아이콘: 스크립트로 만든 무채색 레인 그림, macOS `.icns`, Windows 는 `rc.exe` + `build.rs`(새 의존성 없음), 창 아이콘, 웹 파비콘 | 2026-10-15 | 유효 |
| [2026-10-15-adr-keyboard-input-timing.md](2026-10-15-adr-keyboard-input-timing.md) | 화면 대기(present)를 전용 스레드로 떼어 이벤트 루프가 키를 오는 즉시 받고 그 순간으로 판정(LR2·beatoraja·osu! 의 원리). KEY DEBOUNCE·PAD DEBOUNCE(기본 16 ms, LR2 `inputinterval` 형: 누름은 즉시, 누른 뒤 창 안의 뗌만 미룸), 아날로그 턴테이블은 원본 양방향 잠금 유지 | 2026-10-15 | 유효(기본값 16 ms·컨트롤러 LR2 형·턴테이블 잠금 유지는 사용자 확인 끝. 메뉴의 PAD DEBOUNCE 는 확인 대기) |
| [2026-10-15-adr-wgpu-metal-main-thread.md](2026-10-15-adr-wgpu-metal-main-thread.md) | THR2-1: present 스레드의 wgpu Metal 획득이 AppKit 메인 스레드 API 를 읽는 위반은 구조를 유지하고 알려진 위험으로, 상류 gfx-rs/wgpu#10627 을 기다린다 | 2026-10-15 | 유효 |
| [2026-10-15-adr-accidental-sync-records-kept.md](2026-10-15-adr-accidental-sync-records-kept.md) | 감사 에이전트의 실수로 운영 서버에 간 판 49개(리플레이 43 대기)는 지우지 않고 둔다. 재발 방지는 scratch HOME 규칙과 `--help`·`--version` 처리 | 2026-10-15 | 유효 |
| [2026-10-15-adr-bga-resident-texture-cap.md](2026-10-15-adr-bga-resident-texture-cap.md) | BGA 상주 텍스처 상한 `RESIDENT_BYTES` 256 MiB 유지(메모리보다 플레이 프레임 p99) | 2026-10-15 | 유효 |
| [2026-10-19-adr-web-clear-and-play-history.md](2026-10-19-adr-web-clear-and-play-history.md) | 웹: 클리어 = NO PLAY·FAILED 가 아닌 모든 램프(ASSIST·L-ASSIST 포함, `MIN_CLEAR_LAMP_ID`), 화면의 SCRATCH AUTO 포함 토글은 기본 켬(서버 API 기본은 끔 그대로: Rust 클라이언트가 파라미터를 싣지 않음), 플레이어 페이지 "플레이 기록"을 `?page=` 로 나눠 전체 판을 보임(`GET /api/fe/players/{id}/recent?page&limit`) | 2026-10-19 | 유효(홈 최근 활동의 SCRATCH AUTO 제외는 대체됨: [2026-11-02-adr-home-activity-scratch-auto.md](2026-11-02-adr-home-activity-scratch-auto.md)) |
| [2026-10-19-adr-record-target-follows-its-run.md](2026-10-19-adr-record-target-follows-its-run.md) | 구동기: LOCAL BEST·이 기기에서 친 IR BEST 목표와 스킨 BEST 칸의 진행 중 값은 그 기록 판의 리플레이를 다시 판정한 노트별 판정(원본 passnotes 기준)을 따르고, 얻지 못하면(리플레이 없음, 다른 차트·노트 수·PG/GR, 옛 FRAME 시계 리플레이, 연습) 선형 비례로 물러남. 결과 화면의 값은 그대로. 조사: [record-target-pace.md](../reference/record-target-pace.md) | 2026-10-19 | 유효(요청과 물러남 규칙만 사용자 확인. 나머지 여섯 질문은 아래 미확인 목록 7번) |

## 2026-10-22 세션의 ADR

사용자 지시 "끝까지 다 구현해놔"(2026-10-22)에 따라 메인이 추천안으로 정했고 결정마다 사용자에게 묻지 않았다. 아래 다섯 ADR 의 결정은 2026-10-23 사용자가 확인했다("1-11 추천대로", 패널 키의 외부 스킨 적용과 코스 등급은 새 결정으로 바뀜). 사용자가 직접 승인한 것은 운영 DB 마이그레이션 0011 의 적용 하나다("마이그레이션도 니가하고"). 확인이 필요한 질문은 아래 "아직 확인받지 않은 메인의 결정" 8~12번에 모았다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-10-22-adr-assist-lamp-grade.md](2026-10-22-adr-assist-lamp-grade.md) | SCRATCH AUTO 클리어의 어시스트 등급: 램프 id·와이어·강등 규칙은 그대로 두고 LIGHT ASSIST 안에 등급 0~4(ASSIST EASY/CLEAR/HARD/EXHARD, 끝난 게이지로 파생, ASSIST EASY 게이지는 등급 0). 비교 키 `(clear, 등급, EX, BP)`, DB 를 열 때 다시 접어 소급, 코스 스테이지는 CLASS 계열 게이지로 저장·전송, 웹 마이그레이션 0011(운영 적용됨)과 응답의 `assist_grade`, 외부 스킨에는 0~10 만. [2026-10-14 SCRATCH AUTO 규칙](2026-10-14-adr-scratch-auto-rule.md)의 LIGHT ASSIST 를 확장한다. 램프 이름 통일(HANDOFF 6절 8번 해소) | 2026-10-22 | 일부 대체됨: 6절의 `course_best.assist_grade` 항목 → [코스 제출 게이지](2026-10-23-adr-course-submission-gauge.md). 5절의 "코스 스테이지는 언제나 CLASS 계열"은 [코스 시작 슬롯](2026-10-23-adr-course-stage-start-and-ln.md)이 좁힘. 나머지는 유효(사용자 확인 2026-10-23). 표시를 선곡 목록 막대·MY RECORDS 줄·랭킹 줄로 넓힘 → [등급 램프 목록 ADR](2026-11-19-adr-assist-grade-lamps-in-lists.md) |
| [2026-10-22-adr-option-panel-layout.md](2026-10-22-adr-option-panel-layout.md) | 선곡 옵션 패널: 원본 키 표의 죽은 칸 열 곳만 재배정(SCRATCH AUTO·KEEP GREEN NUMBER·LANE COVER·LIFT·HIDDEN+·JUDGE ALGORITHM·GAUGE 이전·HI-SPEED FIX 이전), DP OPTION 숨김, BGA 두 값, 패널 연 뒤의 턴테이블 눌림만 인정, F1 오버레이 홀드 키는 패널이 떠 있으면 무시, 5키·10키 닿지 않는 칸 흐림, IIDX 식 기본 스킨 패널. 외부 스킨의 키 재배정은 2026-10-23 부터 헤더 표시가 있을 때만 | 2026-10-22 | 일부 대체됨: 7절의 외부 스킨 키 재배정 → [패널 키 opt-in](2026-10-23-adr-panel-keys-opt-in.md). 키 배치 자체와 나머지는 유효(사용자 확인 2026-10-23) |
| [2026-10-22-adr-rbms-extension-ids.md](2026-10-22-adr-rbms-extension-ids.md) | R-BMS 확장 id: 이벤트 21000~21099(SCRATCH AUTO·KEEP GREEN NUMBER 켬끔), 불린 21100~21199(켬끔 값, 어시스트 등급, 닿지 않는 키)와 id 표 전체. 2026-10-09 사설 id 철거 결정의 부분 변경(옛 20001~20316 은 되살리지 않음) | 2026-10-22 | 일부 대체됨: 정수·Float·Rate·텍스트·참조 이미지 공간 개방, 이벤트 21002~21099 와 불린 배정, 확장 불린의 `op` 사용 → [확장 id 공간](2026-10-24-adr-rbms-extension-id-spaces.md). 나머지는 유효(사용자 확인 2026-10-23) |
| [2026-10-22-adr-skin-colour-rows.md](2026-10-22-adr-skin-colour-rows.md) | 스킨 색 행: 헤더 `color`·dst/노트 `tint`·`long_tint` 확장 키(beatoraja 는 무시), 저장값이 있을 때만 흰 바탕 x 곱셈이고 "있음" 여부가 바뀔 때만 문서를 다시 읽음, 알파는 오프셋을 먼저 더한 뒤 틴트를 곱함, 메뉴의 프리셋·16진·R/G/B/A, 기본 스킨 행 17(9키 22)개와 순백 노트 시트 | 2026-10-22 | 유효(사용자 확인 2026-10-23) |
| [2026-10-22-adr-ui-text-device-pixels.md](2026-10-22-adr-ui-text-device-pixels.md) | 내장 UI 글자를 장치 배율의 물리 화소로 래스터(배율 1 은 화소 동일), 굵기 API, 기본 스킨 팩의 Inter Bold 에셋(OFL), 감마·서브픽셀 미적용 | 2026-10-22 | 유효(사용자 확인 2026-10-23) |

## 2026-10-23 세션의 ADR

사용자 결정 1~21(2026-10-23, 원문은 [PROCESS](../PROCESS.md) 의 "Stella·코스·단위와 클라이언트 보완" 체크리스트)을 구현한 뒤 결정마다 남긴 것이다. 각 ADR 의 상태 문구는 사용자가 정한 것과 메인이 정한 세부(`M…`, `J-…`)를 갈라 적고, 사용자가 확인하지 않은 것은 "사용자에게 아직 확인받지 않은 메인의 결정" 13~17번에 모았고, 2026-10-24 에 사용자가 13~16·18 을 지금대로 확정했다(아래 상태 문구의 "사용자 확인 2026-10-24", 17 곡 미러는 보류). 운영 반영은 사용자가 미리 승인했고(원문 "3번은 승인 그냥 바로 진행해놔") 자동 모드가 거부하는 실행은 사용자가 `!` 로 한다. 마이그레이션 0012 는 적용됐고(run 39909099575) `courses-seed`(run 39946701885)·`tables-refresh-force`(run 39946847395)도 실행됐다. Vercel 의 `CRON_SECRET` 등록 여부는 확인하지 못했다. 마지막 행은 작업 중간에 사용자가 요청한 삭제다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-10-23-adr-escape-shows-the-result.md](2026-10-23-adr-escape-shows-the-result.md) | 노트를 하나라도 친 판의 Esc 는 로그인과 상관없이 닫힘 연출 없이 결과 화면으로 간다(FAILED, 남은 노트를 늦은 POOR 로 센 판정 수가 화면·이력·전송·스킨에서 같고 게이지 그래프는 나간 자리부터 0). 코스 도중 Esc 는 그 스테이지를 FAILED 로 접어 코스 결과(불합격)까지 간다. 노트를 하나도 치지 않은 판, 오토플레이, 리플레이, 연습, 스테이지 사이, 앱 종료는 지금대로 화면 없음. 알림 두 개와 이중 전송 경로를 없앴다 | 2026-10-23 | 유효(결정 9 는 사용자 결정, 세부 M9-1~M9-5 는 메인 결정이고 사용자 확인 2026-10-24). [Esc 포기 판](2026-10-14-adr-abandoned-run-saved.md) 결정 1 과 [Esc 판](2026-10-15-adr-escape-keeps-every-run.md) 결정 1·2 의 "결과 화면 없이"를 대체 |
| [2026-10-23-adr-scratch-auto-note-colour.md](2026-10-23-adr-scratch-auto-note-colour.md) | SCRATCH AUTO 노트 색은 PLAY 전역 RGBA 한 값(`play.scratch_auto_color`, 없으면 `#30E050`, 알파가 불투명도, 롱노트 몸통은 알파의 160/255). 외부 스킨과 내장 필드에 모두 적용하고 스킨의 색 행은 닿지 않는다. F8 CHART 의 `SCRATCH AUTO COLOR`·`SCRATCH AUTO CHANNELS`, 설정 묶음 계약 한 줄 | 2026-10-23 | 유효(결정 8 은 사용자 결정, 세부 M8-1~M8-8 은 메인 결정이고 사용자 확인 2026-10-24). [스킨 색 행](2026-10-22-adr-skin-colour-rows.md) 4절의 "초록 고정"을 이어받음 |
| [2026-10-23-adr-panel-keys-opt-in.md](2026-10-23-adr-panel-keys-opt-in.md) | 선곡 옵션 패널의 재배정 키는 스킨 헤더 `rbms_extensions` 가 1 이상인 스킨에서만 쓴다(기본 스킨 선곡 문서가 표시). 표시 없는 외부 스킨은 원본 키 표(`NEXT_REPLAY` 제외)로 읽고 죽은 칸은 무동작·무소리. 확장 id 는 모든 스킨에 답한다 | 2026-10-23 | 유효(결정 5 는 사용자 결정, 세부 M5-1~M5-4 는 메인 결정이고 사용자 확인 2026-10-24). [옵션 패널 배치](2026-10-22-adr-option-panel-layout.md) 7절을 대체 |
| [2026-10-23-adr-select-folder-stack.md](2026-10-23-adr-select-folder-stack.md) | 선곡 폴더 스택(`select_path`)과 나올 때 커서 복원(원본 `BarManager` 방식), 표 묶음 > 표 > 레벨의 임의 깊이, 표 안 `COURSE` 폴더(발광 아래 GENOSIDE 2018 포함), 표·스캔 갱신이 들어와도 위치 유지, 레벨 폴더 제목 = 표 기호 + 레벨(발광 `LV 12` → `★12`) | 2026-10-23 | 유효(결정 10·11 은 사용자 결정, 레벨 제목 J-14 와 세부는 메인 결정이고 사용자 확인 2026-10-24) |
| [2026-10-23-adr-stella-default-tables.md](2026-10-23-adr-stella-default-tables.md) | Stella(`st`)와 Satellite(`sl`)를 기본 표로 등록해 `STELLA` 묶음에 둔다(발광 표 바로 뒤, `seeded_default_tables` 로 한 번만). 실행 파일에 사본을 싣지 않고 원본 주소에서 받으며, 주소 표의 하루 지난 저장본(받은 시각을 모르는 것 포함)은 실행마다 한 번 백그라운드로 다시 받는다(알림 없음) | 2026-10-23 | 유효(결정 12·13 의 클라이언트 쪽은 사용자 결정, 넣는 자리·내장 여부·다시 받기 범위와 알림은 메인 결정이고 사용자 확인 2026-10-24). [발광 기본 표](2026-10-14-adr-default-insane-table.md) 의 "스냅샷 내장"은 이 표들에 적용하지 않음 |
| [2026-10-23-adr-missing-charts-and-download.md](2026-10-23-adr-missing-charts-and-download.md) | 표에 있고 라이브러리에 없는 곡을 레벨 폴더 안에 흐린 막대로 보이고(`MISSING CHARTS`, 기본 켬), 고르면 안내 모달(차분만이고 음원은 곡 URL)에서 직접 zip 은 앱이 받아 다운로드 폴더에 풀고 그 폴더만 부분 스캔해 막대를 살리며 그 밖의 링크는 브라우저로 연다(셸 없이 `open`·`rundll32`·`xdg-open`). 전용 다운로드 폴더는 곡 폴더 목록에 자동 포함되는 기기 값이다. 새 크레이트 `rbms-download`(`zip`). 수리 `45d09fd` 가 다시 띄운 부분 스캔이 받은 차트를 잊어 받기가 끝나지 않던 것, 표 사본 덮어쓰기 경쟁, 작업장 폴더를 전체 스캔이 훑던 것을 고쳤다 | 2026-10-23 | 유효(결정 15·16 은 사용자 결정, 받기·풀기 상한과 이름 규칙 등 세부는 메인 결정이고 사용자 확인 2026-10-24) |
| [2026-10-23-adr-course-gauge-modes.md](2026-10-23-adr-course-gauge-modes.md) | 코스 게이지 설정 COURSE GAUGE `LR2`(기본)·`BEATORAJA`·`IIDX`. 코스는 이 설정의 표로만 돌고 코스 자신의 게이지 제약은 배지로만 남으며(설정이 우선), 코스를 시작할 때의 값으로 모든 스테이지를 판정한다. IIDX 표는 DAN·EX-DAN(30% 이하 감소 절반, 0% 실패). 내장 코스 결과에 `GAUGE RULE` | 2026-10-23 | 유효(결정 21 은 사용자 결정, IIDX 수치의 세부와 모드별 대응은 메인 판단이고 사용자 확인 2026-10-24) |
| [2026-10-23-adr-course-stage-start-and-ln.md](2026-10-23-adr-course-stage-start-and-ln.md) | 코스 스테이지의 시작 게이지는 GAUGE 설정을 따르고(NORMAL 이하 CLASS, HARD EXCLASS, EXHARD 이상 EXHARDCLASS), 곡 사이에 아홉 게이지를 모두 이월하며, 코스의 `ln`·`cn`·`hcn` 제약을 플레이에 적용한다. 세 가지 모두 이전 R-BMS 의 동작을 바꾼다 | 2026-10-23 | 유효(코드 반영, 사용자 확인 2026-10-24: 시작 슬롯 J-4, LN 제약 J-7, 9슬롯 이월 J-6). [어시스트 등급](2026-10-22-adr-assist-lamp-grade.md) 5절의 "코스 스테이지는 언제나 CLASS 계열"을 좁힘 |
| [2026-10-23-adr-genoside-2018-course-data.md](2026-10-23-adr-genoside-2018-course-data.md) | GENOSIDE 2018 SP 22 + DP 22 단위 코스(4스테이지씩)를 데이터 파일 `web/data/courses/genoside-2018/courses.json` 과 생성기(`rbms-cli course-snapshot`)로 만들어 빌드에 싣고 COURSE 탭 앞과 발광 표 안 COURSE 폴더에 보인다. 웹이 같은 파일을 등록하고 `/courses` 에 출처를 표기한다(결정 14) | 2026-10-23 | 유효(결정 18 은 사용자 결정, 데이터 파일 구조·제약과 트로피의 원천·DP 값·표시 위치는 메인 결정이고 사용자 확인 2026-10-24. 공식 코스 파일의 재배포 허락 문구는 찾지 못함) |
| [2026-10-23-adr-course-submission-gauge.md](2026-10-23-adr-course-submission-gauge.md) | 코스 제출 본문에 끝난 게이지 종류(`gauge`), 시작 때의 COURSE GAUGE(`course_gauge`), 스테이지별 `{gauge, random, lntype}`(`stages`)를 싣고, 서버가 게이지로 등급을 파생해 `course_best.assist_grade` 를 채운다(마이그레이션 0012). 옛 클라이언트의 판은 등급 0 | 2026-10-23 | 유효(결정 6 은 사용자 결정, 와이어 모양·필드 이름·스테이지 항목 구성은 메인 결정이고 사용자 확인 2026-10-24). [어시스트 등급](2026-10-22-adr-assist-lamp-grade.md) 6절의 "항상 0" 항목을 대체 |
| [2026-10-23-adr-dan-auto-award.md](2026-10-23-adr-dan-auto-award.md) | 서버가 코스 기록으로 단위를 자동 판정해 `user_dan` 에 준다(체계 넷: GENOSIDE SP·DP, Stella, Satellite). 조건: 게이지가 남은 채 클리어, 코스의 미러·랜덤·LN 제약, 어시스트·SCRATCH AUTO·순위 밖 판 제외, 스테이지 정보가 있는 판만, 처음 얻은 판만 남김. 마이페이지 `단위` 탭에서 표시 단위를 고르고 프로필·순위에 배지 | 2026-10-23 | 일부 대체됨: 어시스트 판의 거절(인정 조건 3절 1~3번), `user_dan` 의 기본 키, 표시 모드 → [A-단위 ADR](2026-10-24-adr-assisted-dan.md). 나머지는 유효(결정 19·20 은 사용자 결정, 인정 조건의 세부는 메인 결정이고 사용자 확인 2026-10-24: 게이지 모드 무관 인정 J-11, 소급 범위 등 J-13) |
| [2026-10-23-adr-table-daily-refresh.md](2026-10-23-adr-table-daily-refresh.md) | Vercel Cron(`0 15 * * *` = UTC 15:00 = KST 0:00)이 Stella·Satellite 원본을 받아 검증(첫 사본 500곡 이상, 90% 이상 유지, 변경 25% 이하)하고 운영 DB `table_snapshot` 에 저장한다. 큰 변경은 `tables-refresh-count` → `tables-refresh-force` 로 사람이 받아들인다. 표 header 의 코스를 카탈로그에 등록하고 새 단위 코스는 소급 판정한다. 표 페이지에 출처 표기 | 2026-10-23 | 유효(코드 반영. 결정 13 은 사용자 결정, 검증 상수·저장 방식·큰 변경 수용 경로는 메인 결정이고 사용자 확인 2026-10-24. `tables-refresh-force` 로 첫 저장은 됐다(run 39946847395). `CRON_SECRET` 등록과 Cron 경로의 첫 실행은 확인 못 함) |
| [2026-10-23-adr-song-mirror-prep.md](2026-10-23-adr-song-mirror-prep.md) | 곡 미러는 업로드하지 않고 준비만 한다. `rbms-cli mirror-pack` 이 곡 폴더를 표 md5 로 골라 결정적 zip 과 매니페스트를 저장소 밖에 만들고(네트워크 없음), R2 업로드·서버·클라이언트 버튼은 설계만 있다. 권리 조사 기록과 사용자 질문 8개를 마지막에 보고한다 | 2026-10-23 | 유효(결정 17 은 사용자 결정, 도구의 세부와 설계 선택 D-1~D-10 은 메인 결정이고 사용자 확인 2026-10-24. 곡 미러 자체는 보류: 2026-10-24 "19번은 그럼 보류") |
| [2026-10-23-adr-chart-removed-at-owner-request.md](2026-10-23-adr-chart-removed-at-owner-request.md) | 架空ユリカゴ　 [SABOTHER] 를 웹의 표 사본과 운영 DB 에서 모두 지운다(발광 표 1,035 → 1,034곡, 운영 행 삭제 run 39927201095). 사용자 PC 의 로컬 기록과 v0.1.7 에 내장된 표에는 남는다 | 2026-10-23 | 유효(사용자 요청. 2026-11-02 에 두 번째 곡이 같은 장치로 더해짐: [PopCoRian -EX- ADR](2026-11-02-adr-popcorian-ex-removed.md)) |
| [2026-10-23-adr-discord-rich-presence.md](2026-10-23-adr-discord-rich-presence.md) | Discord Rich Presence(로컬 IPC, 새 크레이트 없음, 전용 스레드, 설정 DISCORD STATUS 기본 켬, Art Asset `rbms`, Portal 은 메인이 설정) | 2026-10-23 | 유효(2~4·M1~M11 사용자 확인 2026-10-24) |

## 2026-10-24 세션의 ADR

사용자 요청 다섯(다국어, 리플레이 배치 플레이, 랭킹 보기, NOTES RADAR, 선곡 UI)의 결정 묶음 1~21 에 사용자가 "18번까지 전부 추천안대로 19번은 그럼 보류 20,21도 추천대로"(2026-10-24)라고 답했다: 1~18 은 추천안(웹 다국어와 next-intl 추가 포함), 19 곡 미러 보류, 20 미확인 13~18 지금대로 확정, 21 표 코스 막대 위 PRACTICE 키는 코스 시작. 결정의 정본은 [다섯 기능 계획](../plan/2026-10-24-five-features-plan.md) 1절이고, 각 ADR 은 사용자가 정한 것과 메인이 정한 세부(`M…`, 통합 결정)를 갈라 적었다. 메인이 사용자에게 따로 묻지 않은 결정은 아래 "사용자에게 아직 확인받지 않은 메인의 결정" 19~27번에 모았다. 구현은 웨이브 W1~W5(`72726c7` ~ `eb5ddbb`)까지 dev 에 있고 이 절의 ADR 일곱은 그 뒤 문서 웨이브가 썼다. 웹 문구 추출(WI1~WI4)은 같은 웨이브에서 진행 중이다. 표의 마지막 행(A-단위)은 이 다섯 기능과 별개인 같은 날의 요청이고, 결정 5개는 사용자가 "전부 추천대로 그리고 workflow도 사용"으로 확인했다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-10-24-adr-rbms-extension-id-spaces.md](2026-10-24-adr-rbms-extension-id-spaces.md) | 확장 id 를 정수·Float·Rate·텍스트·참조 이미지로 넓힘(모두 21000~21199, Float 와 Rate 는 한 공간처럼 번호를 나눔), 문 다섯 곳을 `implements` 하나로, 다섯 기능의 번호 배정표(랭킹 모드, 형제 차트, 언어, 레인 노트, 레이더, 내 기록 6줄 등), 확장 불린을 `op` 에 직접 쓰게 로더 수리. 외부 스킨 선곡에서 350~353·92·순위 슬롯 등이 값을 냄 | 2026-10-24 | 유효(사용자 확인 2026-10-24). [2026-10-22 확장 id](2026-10-22-adr-rbms-extension-ids.md) 의 일부를 대체. 2026-11-19 에 정수 21085·21087~21102, 텍스트 21010~21014 를 배정(아래 2026-11-19 절의 ADR 들) |
| [2026-10-24-adr-ui-language.md](2026-10-24-adr-ui-language.md) | 클라이언트 UI 다국어(영어·한국어·일본어): `Language`, `translations!` 카탈로그(세 언어 필수·자리표 검사), 설정 LANGUAGE(AUTO 기본, `RBMS_LANGUAGE`), 같은 프레임 적용, 알림 번역 기준, 기본 스킨 `t(key)`(키 234개), 용어집, 게임 용어는 원어 | 2026-10-24 | 유효(구조·범위는 사용자 확인 2026-10-24. 한국어 검수와 일본어 원어민 감수 전) |
| [2026-10-24-adr-layout-play.md](2026-10-24-adr-layout-play.md) | 리플레이의 배치 옵션과 시드만 빌려 새 판을 치는 배치 플레이: 진입은 보는 중 `J`·기록 모달·IR 랭킹 패널, 거절 규칙, 같은 배치 재시도에서만 유지, 로컬 리플레이 고스트, 서버 리플레이 고스트는 안 함, 배치 순열 골든 | 2026-10-24 | 유효(질문 1~7 과 고스트는 사용자 확인 2026-10-24. 키 `J` 와 거절 세부는 메인 결정) |
| [2026-10-24-adr-ranking-mode.md](2026-10-24-adr-ranking-mode.md) | 선곡의 랭킹 모드: 파란 건반 300 ms 이상 누르면 열림, 설정 RANKING KEYS, 순위 100줄 쪽 받기·10분 만료·제출 뒤 무효화·실패 30초 재시도, 웹 순위 줄의 `extra.dans`, 오버레이 줄(DJ LEVEL·단위·날짜·내 줄 강조), 외부 스킨 순위 슬롯과 Rate 8 쓰기 | 2026-10-24 | 유효(질문 1~8 은 사용자 확인 2026-10-24. 메인 결정 5개는 미확인 19·20·25) |
| [2026-10-24-adr-notes-radar.md](2026-10-24-adr-notes-radar.md) | NOTES RADAR 6축: 공개 구간표(원문과 12칸씩 대조) + 가설 세 축의 임시 스케일(이 라이브러리 분포로 정함), 곡 DB `song_radar` 저장, 없으면 커서가 머물 때 작업자가 채움, 참조 이미지 `-21020`, 기본 스킨 6각형. IIDX 와 다를 수 있음 | 2026-10-24 | 유효(질문 1~6 은 사용자 확인 2026-10-24. 세 축의 스케일은 미확인 24) |
| [2026-10-24-adr-select-iidx-layout.md](2026-10-24-adr-select-iidx-layout.md) | 기본 스킨 선곡을 IIDX 식으로: 막대 등급 배지·썸네일(`songlist` 확장 키 `rank`·`thumb`), 스크롤 막대 램프 누적, 머리 칩·바닥 키 상자, 정보창(CHART DATA·NOTES RADAR·MY SCORE·SCORE TARGETS·CLEAR RATE·MY RECORDS), 일반어 문구, 강조색 넷(2026-10-12 모노톤 결정의 부분 변경) | 2026-10-24 | 일부 대체됨(메인 결정 3 의 BPM 문장 → [2026-10-29 선곡 정보창 ADR](2026-10-29-adr-select-info-overflow.md)). 나머지는 유효(질문 2~11 과 색은 사용자 확인 2026-10-24. 메인 결정 5개는 미확인 21). [Lua 스킨 호환 결정](2026-10-09-lua-skin-compat-decisions.md) D18 의 모노톤을 일부 바꿈. 2026-11-19 에 머리 칩 구성·경로 위치·바닥 두 줄이 [선곡 화면 개편 ADR](2026-11-19-adr-select-screen-refresh.md)로 대체됨 |
| [2026-10-24-adr-web-i18n.md](2026-10-24-adr-web-i18n.md) | 웹 다국어: next-intl 4.14.9(사용자 승인), 쿠키 방식(경로 접두사 없음), `NEXT_LOCALE` → `Accept-Language` → 기본 한국어, 메시지 네임스페이스 여섯, AI 결과 언어는 UI 언어, 루트가 쿠키를 읽어 전 페이지 동적 렌더(`instant = false`, 데이터 캐시는 유지) | 2026-10-24 | 유효(라이브러리·방식은 사용자 확인 2026-10-24. 전 페이지 동적 렌더는 메인 결정, 미확인 26) |
| [2026-10-24-adr-assisted-dan.md](2026-10-24-adr-assisted-dan.md) | 코스 어시스트 클리어를 A-단위(`A-十段`)로 따로 기록: `user_dan.assisted` 열과 기본 키 확장(마이그레이션 0013), 한 판은 정식·A-단위 중 하나만 줌, 어시스트만 빼면 ranked 였던 판(`rankedWithoutAssist`, 새 판은 서버가 `extra.ranked_without_assist` 에 저장)도 인정, `auto` 표시는 정식이 같거나 높으면 정식만·A-단위가 더 높으면 둘 다, 마이페이지에서 A-단위도 선택, `dan-recompute` 가 `eligibleAssisted`·`awardedAssisted`·`assistedLegacy` 를 더해 소급, 클라이언트는 `label` 의 `A-` 접두로 그대로 보임(변경 없음). 다섯 기능과 별개의 요청 | 2026-10-24 | 유효(결정 1~5 는 사용자 확인 2026-10-24 "전부 추천대로 그리고 workflow도 사용". 0013 이전 판의 플래그 추정과 넓힌 판정 코스의 A-단위는 메인 결정, 미확인 28·29). [단위 자동 인정](2026-10-23-adr-dan-auto-award.md)의 일부를 대체 |

## 2026-10-29 세션의 ADR

사용자 요청 다섯(배치 지정, 선곡 정보창 정돈, 선곡 밀도 표시, 선곡 음량, 플레이 배속)의 결정 묶음에 사용자가 답했다(D1~D6. 6번 D5·D6 은 "2번으로"를 NPS·배치 기억 두 질문 모두 2번 선택지로 읽었다). 결정의 정본은 [설계서](../plan/2026-10-29-feature-upgrade.md) 1절이다. 각 ADR 은 사용자가 정한 것(D)과 메인 추천 또는 구현 단위가 정한 세부(M, 세부)를 갈라 적었다. 사용자에게 따로 묻지 않은 결정은 아래 "사용자에게 아직 확인받지 않은 메인의 결정" 30~33번에 모았다. 구현은 웨이브 1(U1~U4)의 작업 트리에 있고 커밋 해시는 아직 없다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-10-29-adr-layout-pick.md](2026-10-29-adr-layout-pick.md) | 선곡에서 `Y` 로 여는 LAYOUT PICK: 배치를 쪽마다 숫자로 써 미리 보고(실제 노트를 그린 네 마디 미리보기와 레인 번호) 그 배치로 침. 기록은 RANDOM + 1 부터 역탐색한 시드(서버·웹·리플레이 형식 불변), DP 는 양쪽 지정, 10키 불가능 쌍과 24키는 거절, AUTOPLAY 면 미리보기만, 배치는 세션 동안 모드별 기억 | 2026-10-29 | 유효(D1·D4·D6 은 사용자 확인 2026-10-29. M1~M4 와 세부는 미확인 30). 2026-11-19 에 미리보기 항목(네 마디 정지 화면)이 [LAYOUT PICK 재생과 capture ADR](2026-11-19-adr-layout-pick-playback-and-capture.md)로 대체됨 |
| [2026-10-29-adr-playback-rate-unrecorded.md](2026-10-29-adr-playback-rate-unrecorded.md) | PLAYBACK RATE: 재생 속도 자체를 바꿔 피치도 변함(50~200%, 1%), 100% 가 아닌 판은 로컬·리플레이·서버·동기화에 아무것도 남기지 않음("사람이 친 판은 모두 저장"의 사용자 명시 예외), 코스와 리플레이는 100% 강제, 연습 경로의 결함 둘 수리, 결과 화면 표지, 확장 불린 21106·정수 21084 | 2026-10-29 | 유효(D2·D3 은 사용자 확인 2026-10-29. M5~M9 와 연습 표시의 동작 변화는 미확인 31). [사람이 친 판은 모두 저장 ADR](2026-10-14-adr-save-and-send-every-played-run.md)의 예외 하나를 더함 |
| [2026-10-29-adr-select-volume-master.md](2026-10-29-adr-select-volume-master.md) | 기본 스킨 선곡의 MASTER 슬라이더(rate 17, 숫자 57)가 `audio.master` 를 움직임(원본은 시스템 음량), 자동 재생 미리듣기의 키음은 Key 버스·BGM 은 Bg 버스, 선형 이득 유지 | 2026-10-29 | 유효(M11 은 메인 추천, 미확인 32) |
| [2026-10-29-adr-select-info-overflow.md](2026-10-29-adr-select-info-overflow.md) | 엔진의 새 텍스트 overflow 값 3(SHRINK_CUT: 하한 0.75 까지 축소 뒤 `…`), 선곡 정보창 재배치(곡 머리 오른쪽에 LEVEL·BPM), NPS 평균·최고는 beatoraja 밀도 id 364/365·360/361 그대로 | 2026-10-29 | 유효(D5 는 사용자 확인 2026-10-29. M10 과 재배치는 미확인 33). [선곡 IIDX 식 ADR](2026-10-24-adr-select-iidx-layout.md)의 메인 결정 3 중 BPM 문장을 되돌림. 4절 표의 곡 머리 LEVEL·BPM 위치와 크기, MY SCORE 칸 폭, SCORE TARGETS 머리, 레이더 중심은 2026-11-19 에 [선곡 화면 개편 ADR](2026-11-19-adr-select-screen-refresh.md)로 대체됨 |

## 2026-11-02 세션의 ADR

사용자 요청 셋(발광 표 PopCoRian -EX- 삭제, 플레이어 일별 플레이 시간, 홈 최근 활동의 어시스트)에 사용자가 범위를 답했다. 조사는 [reference/2026-11-02-web-three-requests/](../reference/2026-11-02-web-three-requests/README.md) 이다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-11-02-adr-popcorian-ex-removed.md](2026-11-02-adr-popcorian-ex-removed.md) | 발광 표 ★10 PopCoRian -EX- 를 표 사본(1,034 → 1,033곡, ★10 63곡)과 운영 기록에서 지운다. `ENTRY_MD5_REMOVED` 가 두 md5 를 빼고 `chart-purge` SQL 이 두 md5 를 대상으로 넓어졌다. 운영 삭제는 개수 확인 뒤 사용자 `!` 실행(실행 전) | 2026-11-02 | 유효(사용자 요청. 운영 삭제 실행 전) |
| [2026-11-02-adr-daily-play-time.md](2026-11-02-adr-daily-play-time.md) | 플레이어 페이지 통계 패널의 모드 전환으로 일별 플레이 시간(KST 30일 그래프와 표)을 보인다. 서버에 판 길이가 없어 판 끝 시각의 간격으로 추정(10분 이하면 그 간격, 아니면 2분), 모든 `score` 판, 새 공개 API `GET /api/fe/players/{id}/play-days`. 클라이언트 실측은 보류 | 2026-11-02 | 유효(사용자 결정. 추정 상수는 체감 검증 전) |
| [2026-11-02-adr-home-activity-scratch-auto.md](2026-11-02-adr-home-activity-scratch-auto.md) | 홈 최근 활동이 `ranked` 인 판을 SCRATCH AUTO 판까지 싣고 A-SCR 표지를 붙인다. `ranked=false` 판은 계속 숨김. [2026-10-19 웹 ADR](2026-10-19-adr-web-clear-and-play-history.md) 의 "홈은 SCRATCH AUTO 를 뺀다" 를 대체 | 2026-11-02 | 유효(사용자 결정) |

## 2026-11-04 세션의 ADR

사용자 요청 셋(약점을 단련하는 1분짜리 훈련곡 생성, AI 분석 고도화, 로그인 회원의 `/` 대시보드)에 사용자가 방식·산출물·전달·판 처리·재계산·보관을 답했다(결정 D1~D9). 그 위의 세부(M1~M33)는 메인이 추천으로 정했고 아래 ADR 마다 사용자가 정한 것과 갈라 적었다. 조사는 [reference/2026-11-04-ai-training-dashboard/](../reference/2026-11-04-ai-training-dashboard/01-current-ai-analysis.md) 01~03 이고 각 끝의 "구현 결과" 절이 설계에서 달라진 점이다. 설계는 [plan/2026-11-04-ai-training-dashboard.md](../plan/2026-11-04-ai-training-dashboard.md).

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-11-04-adr-weakness-profile-statistics.md](2026-11-04-adr-weakness-profile-statistics.md) | 약점 프로필: 합칠 수 있는 개수·합·제곱합 저장, 곡 군집 강건 t 검정 + Benjamini–Hochberg(q 0.10, 정확도·타이밍 두 가족), 밀도 한계는 등위회귀 곡선(EX 기준 −0.10, BP 8%), 90일·300판 창과 `play_profile` 지문 캐시, 약점 키 문법 하나를 전 기능이 공유, 훈련곡 판은 한 군집, SCRATCH AUTO 는 밀도·스크래치 셀에서 제외 | 2026-11-04 | 유효(메인 추천, 사용자 확인 전: 미확인 34번) |
| [2026-11-04-adr-analysis-v3-recompute.md](2026-11-04-adr-analysis-v3-recompute.md) | 분석 v3: 국소 밀도(중심 2초 창, 문맥 1초·8초 비, 창 끝은 마지막 판정 노트), `ANALYSIS_VERSION` 2·`PLAY_ANALYSIS_VERSION` 3 을 함께 올림, 운영 재계산은 `web-db` 의 `analysis-recompute-count`(읽기)·`analysis-recompute`(쓰기, 8분 상한·배치 100·숫자만 출력, 사용자 `!`), 버전을 올린 코드는 재계산 경로와 함께 푸시 | 2026-11-04 | 유효(D6 은 사용자 결정, 세부는 메인 추천: 미확인 35번. 운영 재계산 실행 전) |
| [2026-11-04-adr-training-chart-generation-delivery.md](2026-11-04-adr-training-chart-generation-delivery.md) | 훈련곡 생성·전달: LLM 이 구성안, 서버 결정론 합성기가 1분 BMS(BPM 4의 배수, 클릭 wav), 공개 제목은 고정 형식, 무작위 id 공개 zip(`no-store`), 사용자당 20곡(사용자 행 잠금), 내 폴더 "훈련곡"과 `download_url`(주인의 훈련곡만), 클라이언트는 폴더의 없는 곡을 흐린 줄로 보이고 받기 모달로 바로 받음 | 2026-11-04 | 유효(D1~D3·D5·D7·D8 은 사용자 결정, 세부는 메인 추천: 미확인 36번. 운영 반영 전) |
| [2026-11-04-adr-training-chart-plays.md](2026-11-04-adr-training-chart-plays.md) | 훈련곡 판: 랭킹·검색에 그대로 반영, 연결 키는 sha256, 서버가 `chart_pattern` 을 직접 저장하고 지운 뒤에도 남김, 판 분석에 구간 결과(`training_sections`), 전후 비교(스냅샷 대 지금 측정), 프로필에서는 한 군집, RANDOM 계열 안내, 삭제는 개수를 보인 뒤 확인 | 2026-11-04 | 유효(D4·D7 은 사용자 결정, 세부는 메인 추천: 미확인 37번) |
| [2026-11-04-adr-member-dashboard.md](2026-11-04-adr-member-dashboard.md) | 회원 `/` 대시보드 15패널: 서버 분기(A안), 첫 화면 5개만 서버 프리페치·나머지 지연 로딩·AI 계열은 뷰포트 진입 뒤, KST 날짜, 종합 순위는 공동 순위, 로그아웃 때 비우는 쿼리 키, 패널 폭 조합으로 3·4열 빈 칸 0 | 2026-11-04 | 유효(D9 는 사용자 결정, 세부는 메인 추천: 미확인 38번) |
| [2026-11-04-adr-training-difficulty.md](2026-11-04-adr-training-difficulty.md) | 훈련곡 난이도 강화: 강도 범위를 한계 L 기준(build 0.90~1.00, push 1.00~1.10, over 1.15~1.30, 본문 2초 밀도 p90), LLM 은 구성만·수치는 서버, 실제 곡 밀도 곡선 원형 4개와 봉우리, 쿨다운 제거·워밍업 8% 이하, 종류별 손실 보정, 단타 상한 초과분은 동시치기로 채움, 프로필 한계 보간·편한 밀도 자르기 | 2026-11-04 | 유효(범위는 사용자 결정, 세부는 메인 추천) |

## 2026-11-19 세션의 ADR

사용자 요구 12건(블루투스 오디오, 플레이 화면의 출발 폴더·옵션, 어시스트 등급 램프 색, 창 모드, 컨트롤러 Esc, 조합키, LAYOUT PICK 미리보기, capture, 판정 위치, NPS, 선곡 화면)과 추가 요청 하나(램프 반 쪼개기)를 구현했다. **이번 작업에서 사용자가 정한 것은 요구 원문과 진행 방식(계획·검토는 Fable, 구현은 Opus + workflow, 테스트는 Sonnet + Opus, subagent 는 쓰지 않음)뿐이다.** 요구가 정하지 않은 부분은 모두 메인이 정했고([계획서](../plan/2026-11-19-feature-upgrade-12.md) 1절의 M1~M20) 구현 단위가 구현 중에 정한 세부가 더해졌다. 사용자 확인 전이며 아래 "사용자에게 아직 확인받지 않은 메인의 결정" 39~47번에 모았다. 요구 원문의 요지는 [PROCESS](../PROCESS.md)의 "기능 고도화 12건" 체크리스트에 있고, 구현 단위 보고 원문은 [history/2026-11-19-feature-upgrade-unit-reports/](../history/2026-11-19-feature-upgrade-unit-reports/README.md), 조사는 [reference/2026-11-19-feature-upgrade-12/](../reference/2026-11-19-feature-upgrade-12/README.md)다.

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-11-19-adr-output-latency-compensation.md](2026-11-19-adr-output-latency-compensation.md) | 출력 장치가 보고하는 지연을 오디오 시계에 보정(macOS 자동, AUDIO 탭 OUTPUT LATENCY AUTO/OFF). 스냅샷을 읽을 때 더하고 판 기준점을 보정값만큼 늦춤(`run_anchor_us`), 스트림을 열 때와 판 시작 전에만 읽음, Windows·Linux 는 0 ms, `coreaudio-rs` 직접 의존(macOS 한정, `unsafe` 없음)이 새 의존성 금지의 유일한 예외, Game Mode 번들 키, 키음은 여전히 장치 지연만큼 늦음 | 2026-11-19 | 유효(사용자는 요구만, M1~M5 와 세부는 미확인 39). 실기 확인 전 |
| [2026-11-19-adr-exclusive-fullscreen.md](2026-11-19-adr-exclusive-fullscreen.md) | WINDOW MODE 에 독점 전체 화면 FULLSCREEN: RESOLUTION 에 가장 가까운 모니터 모드·가장 높은 주사율, 일반 창으로 열고 BORDERLESS → FULLSCREEN 도 일반 창을 거침(macOS 에서 창이 옛 틀에 남는 것을 실측), 못 얻으면 BORDERLESS 로 폴백하고 알림, 항상 비율을 지킴 | 2026-11-19 | 유효(M9 와 세부는 미확인 40). macOS 만 실행 확인 |
| [2026-11-19-adr-chord-bindings-and-escape.md](2026-11-19-adr-chord-bindings-and-escape.md) | 새 조작 ESC(키보드·패드 버튼을 Esc 키 입력으로 넘김, 모든 화면·ESCAPE 설정 동일)와 조작·단축키의 2키 조합(키 토큰 `A+B`, 패드 둘째 요소 표, 순서 무관, 조합이 완성된 누름은 단일 동작을 하지 않음, 레인은 PLAY 에서만 통과, 편집기가 한 키 눌렀다 뗌 / 첫 키를 누른 채 둘째 키로 구분, 같은 조합은 거절하고 단일 키와 겹치면 안내만) | 2026-11-19 | 유효(M10~M12 와 세부는 미확인 41). 컨트롤러 실기 확인 전 |
| [2026-11-19-adr-assist-grade-lamps-in-lists.md](2026-11-19-adr-assist-grade-lamps-in-lists.md) | 선곡 목록 막대·MY RECORDS 줄·랭킹 줄의 램프를 어시스트 등급 색으로: `songlist` 확장 키 `lamp_graded`, `SongBar.assist_grade`, 확장 숫자 21087~21092(기록 6줄)·21093~21102(랭킹 10칸), 새 색 없음, 폴더·스크롤 분포 11칸은 그대로 | 2026-11-19 | 유효(M8 과 세부는 미확인 42). [어시스트 등급 ADR](2026-10-22-adr-assist-lamp-grade.md)을 확장 |
| [2026-11-19-adr-split-clear-lamp.md](2026-11-19-adr-split-clear-lamp.md) | 어시스트 없는 클리어 램프와 어시스트 클리어가 함께 있으면 목록 막대 램프를 위아래 반으로 쪼개 둘 다 표시. 조건은 `램프 id 4 이상이고 최고 어시스트 등급 1~4`(처음에는 어시스트 쪽이 더 높은 게이지일 때만이었고, 사용자 보고로 넓힘), `score.best_assist_grade` 열과 `scorelog` 소급, 범위는 클라이언트(서버 마이그레이션 없음) | 2026-11-19 | 유효(구현 `4874930`, 조건 개정은 같은 날). M20 은 미확인 43. [등급 램프 목록 ADR](2026-11-19-adr-assist-grade-lamps-in-lists.md)을 이어받음 |
| [2026-11-19-adr-user-offsets-in-document-units.md](2026-11-19-adr-user-offsets-in-document-units.md) | 사용자 오프셋(JUDGE POSITION 등 스킨 오프셋과 엔진 Judge offset·Judge Detail offset)을 화면 화소가 아니라 스킨 문서 단위로 읽음. 해상도별 측정표(JUDGE POSITION 30 이 1280x720 에서 45, 2560x1440 에서 22.5 로 움직이던 것이 모두 30), 원인(`authored/target` 환산, 부원인은 글자 장치 화소 맞춤), 레퍼런스와 달라지는 점, **저장값의 뜻이 바뀜**(다른 해상도에서 맞춘 값은 한 번 다시 맞춰야 함) | 2026-11-19 | 유효(M16·M19 는 미확인 44) |
| [2026-11-19-adr-play-screen-run-facts.md](2026-11-19-adr-play-screen-run-facts.md) | 플레이 화면에 출발 폴더(선곡 경로의 마지막 두 마디), 그 판의 실제 게이지·배치·어시스트(`RunSetup`), 현재 NPS(직전 1초, 일반 노트·롱노트 시작). 확장 텍스트 21010~21014·숫자 21085, 스킨 옵션 `NPS Display` 916·917, 숫자 21086 은 만들지 않음 | 2026-11-19 | 유효(M6·M7·M17 과 세부는 미확인 45) |
| [2026-11-19-adr-layout-pick-playback-and-capture.md](2026-11-19-adr-layout-pick-playback-and-capture.md) | LAYOUT PICK 미리보기가 실시간(`PreviewClock`, 사용자 HI-SPEED·커버·리프트, Space·PageUp/Down·Home, 소리 없음, `PlaySample` 일반화는 버림)이고 결과 화면 `P`(처음 계획 `C` 는 5번째 레인 키라 정정)로 저장한 배치(`captured_layouts.ron`, RANDOM·R-RANDOM·MIRROR·ROTATE)를 CAPTURED 목록에서 골라 같은 시드로 플레이 | 2026-11-19 | 유효(M13~M15 와 세부는 미확인 46). [LAYOUT PICK ADR](2026-10-29-adr-layout-pick.md)의 미리보기 항목을 대체 |
| [2026-11-19-adr-select-screen-refresh.md](2026-11-19-adr-select-screen-refresh.md) | 기본 스킨 선곡 화면 개편(스킨만): 머리 한 띠(기준선 77, 칩과 칸), 제목 title 64 → heading 44·LEVEL·BPM 붙임, 바닥 한 줄(중심선 1040), 정보창 구획 머리 `kit.section` 통일, 이중선 원인은 칩 아랫변, 검색 강조는 `DIRECTORY` 형식으로 판단, LN MODE 칩은 약어 | 2026-11-19 | 유효(M18 과 세부는 미확인 47). [선곡 IIDX 식 ADR](2026-10-24-adr-select-iidx-layout.md)의 머리·바닥과 [선곡 정보창 ADR](2026-10-29-adr-select-info-overflow.md) 4절 일부를 대체 |

## 2026-11-24 세션의 ADR

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-11-24-adr-replay-user-quota-raised.md](2026-11-24-adr-replay-user-quota-raised.md) | 리플레이 사용자별 저장 한도를 2,000개·512MiB 에서 20,000개·4GiB 로 올림(개수 한도 도달로 업로드가 전부 413 이던 것의 수리, 서버 순환 삭제와 개수 한도만 제거는 기각) | 2026-11-24 | 유효(사용자 결정) |

## 2026-12-24 세션의 ADR

| 문서 | 결정 |
| --- | --- |
| [2026-12-24-adr-player-rating.md](2026-12-24-adr-player-rating.md) | 종합 실력 수치: 난이도표 상위 30곡의 합. 곡 점수는 레벨 + 점수 보정 + 램프 보정이고 저장하지 않고 계산한다. 올리기 좋은 곡을 게임의 폴더로도 준다 |
| [2026-12-24-adr-rival-note-by-note.md](2026-12-24-adr-rival-note-by-note.md) | RIVAL 목표의 진행 중 값은 라이벌의 리플레이를 받아 다시 판정한 노트별 판정을 따른다. 순위표의 판정 수와 다르면 비례로 물러난다 |
| [2026-12-24-adr-rival-overtake-notice.md](2026-12-24-adr-rival-overtake-notice.md) | 라이벌이 내 최고 점수를 넘기면 웹 홈에 목록으로, 게임 선곡 화면에 한 줄로 알린다. 서버는 저장하지 않고 판에서 계산한다 |
| [2026-12-24-adr-vsync-setting-and-display-clock.md](2026-12-24-adr-vsync-setting-and-display-clock.md) | 창 모드 끊김: 노트 필드를 프레임이 속한 주사 시각에 그리고, macOS 에 정밀 타이머를 요청한다. 수직동기는 설정 VSYNC(기본 OFF)로 되돌리고 FPS DISPLAY 를 더했다. 판정·소리는 그대로 |
| [2026-12-24-adr-judge-indicator.md](2026-12-24-adr-judge-indicator.md) | 판정 인디케이터: 판정 창을 같은 폭으로 편 눈금, 세 단계 확대, FAST-SLOW DISPLAY 옵션과 위치·투명도. FAST·SLOW 글자는 20% 줄이고 따로 뜬다. 판정은 그대로 |
| [2026-12-24-adr-play-and-skin-menu-rows.md](2026-12-24-adr-play-and-skin-menu-rows.md) | 치는 방법과 읽는 정보는 PLAY, 생김새는 SKIN. 한 행은 한 메뉴에만. 문서의 `play` 키가 묶음을 말한다 |
| [2026-12-24-adr-key-config-picture.md](2026-12-24-adr-key-config-picture.md) | 키 설정 화면에 레인과 키보드 그림. 색으로 잇고, 그림이나 키를 눌러 그 줄로 간다 |
| [2026-12-24-adr-lane-option-and-note-assists.md](2026-12-24-adr-lane-option-and-note-assists.md) | DP 옵션 FLIP·BATTLE 과 NO MINE·BPM GUIDE·JUDGE AREA. 어시스트가 붙은 판도 저장하고 보내되 최고 기록과 순위에서 뺀다 |
| [2026-12-24-adr-lr2-judge-rule.md](2026-12-24-adr-lr2-judge-rule.md) | JUDGE RULE 에 LR2. 기록은 따로 비교하고 서버 순위에는 넣지 않는다 |
| [2026-12-24-adr-quick-restart-and-screenshot.md](2026-12-24-adr-quick-restart-and-screenshot.md) | START+SELECT 1초 뒤 다시 시작, 스크린샷 F7. 중단한 판은 Escape 와 같은 규칙으로 남긴다 |
| [2026-12-24-adr-video-bga.md](2026-12-24-adr-video-bga.md) | 곡 배경 동영상. mp4(H.264)와 mpg(MPEG-1)는 앱이, wmv·avi 등은 설치된 `ffmpeg` 가 푼다 |
| [2026-12-24-adr-score-import.md](2026-12-24-adr-score-import.md) | LR2·beatoraja 의 최고 기록을 따로 보관하고 읽을 때만 합친다. LR2 점수는 LR2 판정하고만 비교하고, 이력과 서버에는 넣지 않는다 |
| [2026-12-24-adr-online-match.md](2026-12-24-adr-online-match.md) | 온라인 대전: 8명, 공개방, 랜덤 매칭, EX SCORE. 메시지 모양만 이 저장소에, 서버는 비공개 저장소에 | 2026-12-24 | 유효 |
| [2026-12-24-adr-bokutachi.md](2026-12-24-adr-bokutachi.md) | Bokutachi 로 전송. 그쪽이 순위에 넣는 판만(7·14키는 LR2 판정과 게이지, 9키는 원본대로), 키는 이 컴퓨터에만 두고 못 보낸 판은 보관한다 |
| [2026-12-24-adr-fast-slow-threshold.md](2026-12-24-adr-fast-slow-threshold.md) | PGREAT 도 정한 ms 이상 어긋나면 FAST·SLOW 를 띄운다. 건반과 스크래치가 따로이고 기본은 OFF. 기록의 수는 바꾸지 않는다 |
| [2026-12-24-adr-result-graphs.md](2026-12-24-adr-result-graphs.md) | 결과 그래프 두 번째 장: 목표와의 점수 차를 곡 진행에 따라, 노트마다 어긋난 정도를 점으로. 노트별 기록이 없는 목표는 고르게 나누고 화면에 그렇다고 적는다 |
| [2026-12-24-adr-practice-loop.md](2026-12-24-adr-practice-loop.md) | 구간 반복: 마디에 맞춘 구간을 한 차트로 이어 써서 멈추지 않고 되풀이. 돌아가는 순간의 소리는 장치의 시각에 예약하고, 표시는 앱이 레인이 비운 자리에 그린다 |
| [2026-12-24-adr-today.md](2026-12-24-adr-today.md) | 오늘 친 기록: 컴퓨터 시간대의 하루를 판 기록에서 세고, 그날이 시작될 때의 최고와 견주어 오른 램프와 점수를 보인다 |
| [2026-12-24-adr-grade-gauge.md](2026-12-24-adr-grade-gauge.md) | 단위 게이지로 한 곡: 코스 게이지로 치고 남은 게이지를 이어받을 수 있다. 램프와 점수를 부풀리지 않도록 아무것도 기록하지 않는다 |
| [2026-12-24-adr-chart-memory.md](2026-12-24-adr-chart-memory.md) | 차트별 배속과 오프셋: 플레이 중에 옮긴 값은 그 차트의 것이고 설정은 그대로다. 오프셋은 설정과의 차이로 기억한다 |
| [2026-12-24-adr-presets.md](2026-12-24-adr-presets.md) | 설정 프리셋: 사용 중인 묶음의 값이 곧 설정이고, 커서가 선 차트에 맞춰 바뀐다. 옛 버전과 동기화해도 프리셋을 잃지 않는다 |
| [2026-12-24-adr-setting-search.md](2026-12-24-adr-setting-search.md) | 설정 검색: SETTINGS, PLAY, SKIN 세 화면의 행을 한곳에서 찾고, 고른 행이 있는 화면을 그 행에 커서를 두고 연다 |
| [2026-12-24-adr-volume-match.md](2026-12-24-adr-volume-match.md) | 차트별 음량 맞추기: 처음 칠 때 소리를 읽는 스레드가 재고 저장한다. 섞지 않고 소리별 에너지를 더해 구하고, 차트의 소리에만 이득을 준다. 꺼진 채로 나간다 |

## 2026-12-02 세션의 ADR

| 문서 | 결정 |
| --- | --- |
| [2026-12-02-adr-no-vsync-frame-pacing.md](2026-12-02-adr-no-vsync-frame-pacing.md) | 수직동기 제거(`AutoNoVsync`)와 표시 스레드가 맞추는 프레임 간격(초당 480, 목표 360 에 여유). 원인은 이미지 3장이 수직동기에서 3~4주기씩 묶여 90fps 에 갇히는 것. macOS 는 서피스가 내주는 만큼(120Hz 에서 약 240fps 까지)만 그린다(사용자 확인 2026-12-02: 화면에 내지 않는 프레임은 그리지 않음). 계측 `RBMS_FRAME_LOG` |

## 2026-11-25 세션의 ADR

| 파일 | 한 줄 요약 | 결정일 | 상태 |
| --- | --- | --- | --- |
| [2026-11-25-adr-chart-blocklist.md](2026-11-25-adr-chart-blocklist.md) | 서버가 등록하지 않는 차트 목록(운영 DB `chart_blocklist`, 관리자 API·`bun run blocklist:add <폴더>` 로 배포 없이 등록, IIDX 18·19 의 744개부터. 첫 판의 저장소 파일 방식은 사용자 지적으로 DB 로 옮김): 점수·차트·리플레이·trace·패턴 쓰기를 `IR_CHART_BLOCKED`(422)로 거절, 기존 행은 `chart-blocklist-purge` 로 세고 지움 | 2026-11-25 | 유효(사용자 요구·DB 저장, 응답 코드는 메인) |

## 그 전의 결정 파일

| 파일 | 한 줄 요약 | 날짜 | 상태 |
| --- | --- | --- | --- |
| [2026-10-14-web-decisions.md](2026-10-14-web-decisions.md) | 웹 배포 준비: 사용자 결정 U1~U5, 메인 추천안 M1~M11, 질문 Q1~Q6 | 2026-10-14 | 일부 대체됨: Q5, Q6 의 실행 주체 → [운영 DB 작업](2026-10-14-adr-production-db-operations.md), M1·Q1 의 출처·삭제 요청 문구 → [표 페이지](2026-10-14-adr-table-page-no-source-notice.md) |
| [2026-10-09-lua-skin-compat-decisions.md](2026-10-09-lua-skin-compat-decisions.md) | Lua 스킨 호환 D1~D18(기본 스킨 자작, F=즐겨찾기만, Cargo.lock 추적, IIDX 식 판정, 정적 판정 글자, "GREAT 67", 앱 UI 무채색 등), 동영상 디코더 | 2026-10-09 ~ 10-12 | 일부 대체됨: "이전 결정과의 관계" 절의 사설 id 폐기와 원본 id 만 답한다는 규칙 → [확장 id](2026-10-22-adr-rbms-extension-ids.md). 옛 사설 id 20001~20316 의 폐기는 유효 |
| [2026-09-17-skin-system-decisions.md](2026-09-17-skin-system-decisions.md) | 스킨 시스템 완성 D1~D23 | 2026-09-17 | 대체됨(2026-10-09, Lua 스킨 호환 결정) |
| [2026-09-17-commit-language.md](2026-09-17-commit-language.md) | 커밋 설명 언어는 한국어 | 2026-09-17 | 유효 |
| [2026-09-09-enhancement-decisions.md](2026-09-09-enhancement-decisions.md) | 고도화 결정 1~12, 웹 W1~W8·OQ1~OQ6, Phase E E1~E13, 마무리 순서 | 2026-09-09 ~ 09-10 | 일부 대체됨: 결정 8(작업 규칙), 결정 12 → [SCRATCH AUTO 규칙](2026-10-14-adr-scratch-auto-rule.md)·[모든 판 저장·전송](2026-10-14-adr-save-and-send-every-played-run.md), 마무리 순서의 릴리스 → [릴리스 정책](2026-10-14-adr-release-policy.md) |
| [release-branch-strategy.md](release-branch-strategy.md) | prod 브랜치·보호·첫 버전의 옵션(결정 대기였음) | 2026-09-16 | 대체됨 → [릴리스 정책](2026-10-14-adr-release-policy.md) |
| [design.md](design.md) | 웹 디자인 정본(토큰, Surface, 화면 규칙) | 2026-09-09(최종 수정 2026-10-14) | 유효(웹 2026-10-14 디자인 기준과의 차이는 `docs/web/2026-10-14-design-direction.md` 3.1.1) |
| [empty-poor-local-scores.md](empty-poor-local-scores.md) | 空POOR 처리와 로컬 기록 스키마 | 2026-06-03(상태 갱신 2026-09-16, 대조 2026-10-15) | 일부 대체됨: 풀콤 조건 → [풀콤 조건](2026-10-15-adr-full-combo-condition.md), LightAssistEasy 흡수 → [SCRATCH AUTO 규칙](2026-10-14-adr-scratch-auto-rule.md). 파일 머리의 대조 결과 참고 |
| [reference-divergences.md](reference-divergences.md) | 레퍼런스 구현과의 의도적·보류 차이. 2026-10-14~15 절: Esc 포기 판, 플레이 수리, 롱노트 정리, 입력 시각 판정, 기록의 원본 정의, 연습과 #TOTAL. 2026-10-19 절: 기록 목표의 진행 중 값. 2026-10-22 절: 옵션 패널 키 표, 램프 등급, 확장 id, 스킨 맞춤 행·노트 색. 2026-10-23 절: 코스·선곡 트리·다운로드. 2026-10-24 절: 랭킹 키, 배치 플레이, 막대 확장, 레이더, 순위 슬롯 | 2026-09-09 ~ 2026-10-24 | 유효(Phase D 의 D-D6, Phase E 절은 이력. 파일 안 표시) |
| [decisions.md](decisions.md) | 포팅 착수 결정(그래픽 스택, 첫 범위, 모드 확장성) | 2026-05-31 | 대체됨(범위 제한은 Phase E~G 에서 해소) |

## 사용자에게 아직 확인받지 않은 메인의 결정

결정마다 지금 동작(메인이 정한 것)과 선택지를 적는다. 사용자가 답하면 해당 ADR 을 새로 쓰거나 고치고 이 목록에서 뺀다.

1. **순위 `lnmode` 필터의 뜻.** 지금은 "최고 기록이 그 LN 방식으로 친 판인 플레이어"만 남기고 그 안에서 순위를 센다(`chart_best` 키에 LN 방식이 없음). 선택지: (a) LN 방식별 최고 기록(키 확장 + 마이그레이션), (b) 파라미터 제거, (c) 지금대로. 문서 `docs/backend/api-spec.md` 4절, 테스트 부채 3.35.
2. **코스 램프의 서버 검사.** 0.1.0 클라이언트가 마지막 스테이지의 램프를 코스 램프로 보내므로 서버는 코스 램프를 판정 수와 대조하지 않는다(`course.service.ts` 의 `findCourseIntegrityFailure` 문서). 0.1.0 이 쓰이지 않게 되면 검사를 켤지. 테스트 부채 3.36.
3. **저장소에 남은 다른 사이트의 흔적(서빙하지 않음).** `web/data/tables/insane1/source.json`(원본 주소·HTTP 기록, 스냅샷 재현용), `web/scripts/snapshot-table.ts` 의 사용 예, `crates/rbms-config/src/tables.rs` 의 `same_as: ["darksabun.club/table/archive/insane1"]`(원본 주소를 이미 등록한 사용자에게 사본을 중복 등록하지 않기 위한 값)와 그 테스트, `docs` 의 조사 문서. 메인 판단: 기능에 쓰이는 `tables.rs` 는 유지, `source.json` 은 스냅샷 재현용으로 유지를 권한다. [표 페이지 ADR](2026-10-14-adr-table-page-no-source-notice.md) 의 현재 상태 절.
4. **기록 동기화의 거절 재전송 좁힘.** 저절로 시작한 동기화는 같은 빌드끼리 이미 거절된 판을 다시 보내지 않는다(수동과 빌드 변경 때는 보낸다). [거절 재전송 ADR](2026-10-15-adr-record-sync-refusal-resend.md).
5. **메뉴 입력의 PAD DEBOUNCE.** 컨트롤러 디바운스가 LR2 형이 되면서 메뉴에서도 뗌 뒤 2~16 ms 튀는 버튼이 두 번 눌린 것이 될 수 있다. 메뉴에만 옛 양방향 잠금을 둘지. [키보드 시각 ADR](2026-10-15-adr-keyboard-input-timing.md) 남은 한계 4, 테스트 부채 3.71.
6. **연습 판의 게이지 사망.** 지금은 게이지 잠금으로 구간 끝까지 판정한다(NONE 을 CONTINUE 로). 원본은 연습 패널로 돌아간다. A 원본대로 / B 지금대로 두고 ADR 로 남긴다. `reference-divergences.md` "연습과 #TOTAL" 절, `docs/play-options.md` 9절.
7. **기록 목표의 진행 중 값 여섯 질문(2026-10-19).** 지금 동작은 메인이 원본 의미로 정했다: 기준은 판정된 노트 수, 스킨 BEST 칸도 로컬 최고 판의 리플레이를 따름, RIVAL·다른 기기 IR BEST 는 비례, 비례로 물러날 때 화면 표시 없음, 같은 EX 가 여럿이면 처음 낸 판, 고스트가 늦으면 로딩이 기다림. 각 선택지는 [조사 문서](../reference/record-target-pace.md) 9절, [ADR](2026-10-19-adr-record-target-follows-its-run.md).
(8~12 는 2026-10-23 사용자가 추천안대로 확인했다: "1-11 추천대로". 8 은 결정이 바뀌어 "스킨 헤더의 확장 지원 표시가 있을 때만 재배정 키", 11 은 "코스 제출에 게이지 종류를 더해 등급을 채움"으로 정해졌고 [패널 키 opt-in](2026-10-23-adr-panel-keys-opt-in.md)·[코스 제출 게이지](2026-10-23-adr-course-submission-gauge.md) ADR 로 남겼다. 아래 "확인받은 것(2026-10-23)" 참고.)

(13~16·18 은 2026-10-24 사용자가 지금대로 확정했다("20 추천대로"). 13 코스 시작 게이지·9슬롯 이월·LN 제약([ADR](2026-10-23-adr-course-stage-start-and-ln.md)), 14 단위 인정의 게이지 모드와 조건 세부([ADR](2026-10-23-adr-dan-auto-award.md)), 15 레벨 폴더 제목 `★12`([ADR](2026-10-23-adr-select-folder-stack.md)), 16 각 설계서의 메인 결정 묶음(각 ADR 의 "메인 결정" 표), 18 Discord 상태 표시의 세부([ADR](2026-10-23-adr-discord-rich-presence.md)). 아래 "확인받은 것(2026-10-24)" 참고.)

**17. 곡 미러의 사용자 질문 8개.** 업로드는 하지 않았다. 질문: Q-R1 업로드 가능하다고 본 근거, Q-R2 올릴 범위, Q-R3 로그인한 사용자만 받게 할지, Q-R4 삭제 요청 창구, Q-R5 작자에게 미리 알릴지, Q-C1 R2 를 만들 Cloudflare 계정, Q-C2 버킷 이름, Q-C3 결과 폴더. 2026-10-24 사용자가 "19번은 그럼 보류"라고 했다. 보류가 풀리고 답을 받기 전에는 업로드·서버·클라이언트 버튼을 만들지 않는다. [ADR](2026-10-23-adr-song-mirror-prep.md), 설계서 3.3·11절, 테스트 부채 3.110.

**19. 순위 오프셋은 곡이 바뀌면 0 (2026-10-24, 원본과 다름).** 지금 동작(메인이 정함): 외부 스킨의 순위 목록 스크롤(Rate 8 쓰기) 위치를 곡이 바뀌면 0 으로 되돌린다. 원본은 슬라이더로만 바꾸므로 이전 곡의 위치가 남는다. 선택지: (a) 지금대로, (b) 원본처럼 유지. [랭킹 모드 ADR](2026-10-24-adr-ranking-mode.md) 6절.

**20. RANKING KEYS 를 끄면 무엇이 꺼지나 (2026-10-24).** 지금 동작: 키로 여닫는 것만 꺼지고 `I` 키·이벤트 21002·모드 안 조작은 그대로 작동한다. 선택지: (a) 지금대로, (b) 랭킹 모드 전체를 끔. [랭킹 모드 ADR](2026-10-24-adr-ranking-mode.md) 2절.

**21. 막대 등급과 내장 선곡 행의 DJ LEVEL 은 보조 판 제외 (2026-10-24, 지금 R-BMS 대비 바뀜).** 지금 동작: 정보창 RANK 와 같은 기준이라 보조 판으로만 최고를 낸 곡은 내장 행의 등급이 낮아지거나 사라진다. 판정·점수 의미는 그대로다. 선택지: (a) 지금대로, (b) 보조 판 포함(막대 등급이 정보창 RANK 와 달라진다). [선곡 IIDX 식 ADR](2026-10-24-adr-select-iidx-layout.md) 메인 결정 1.

**22. 외부 스킨 선곡에서 값이 나오는 id (2026-10-24, 원본과 같아짐, 지금 R-BMS 대비 바뀜).** 선곡에서 종류별 노트 수 350~353·주 BPM 92·`judgegraph`·`bpmgraph`·순위 슬롯 380~399·120~129·Rate 8 이 값을 낸다. 외부 스킨(ModernChic 등)으로 그려 본 확인은 없다. 선택지: (a) 지금대로, (b) 외부 스킨에는 끄는 설정을 둠. [확장 id 공간 ADR](2026-10-24-adr-rbms-extension-id-spaces.md) 영향 절.

**23. 코스 탭 F4 가 코스를 시작 (2026-10-24, 원본과 같아짐).** 코스 막대 위 PRACTICE 키가 코스 시작인 것은 사용자 결정 21 이고, 같은 분기 때문에 내장 브라우저의 코스 탭에서 F4 가 뒤에 숨은 곡 목록의 차트를 연습하던 동작이 코스 시작으로 바뀌었다(메인이 확인). 선택지: (a) 지금대로, (b) 코스 탭 F4 만 옛 동작. [play-options.md](../play-options.md) 9절(첫 문단 뒤).

**24. NOTES RADAR 세 축의 정의와 스케일 임시값 (2026-10-24).** SOF-LAN·CHARGE·CHORD 는 가설 정의이고 스케일 13.0·3.0·300.0 은 이 라이브러리 10,443개 차트의 분포로 정했다(IIDX 와 수십 % 다를 수 있음). 선택지: (a) 지금대로 두고 선곡 화면을 보며 조정, (b) 구간표가 공개된 세 축만 보임. [NOTES RADAR ADR](2026-10-24-adr-notes-radar.md) 2절, 테스트 부채 3.115·3.116.

**25. 랭킹 모드에서 앱 오버레이가 정보창을 덮음 (2026-10-24).** 앱이 그리는 IR 랭킹 오버레이가 선곡 왼쪽 정보창 자리(x 972 까지)에 떠서, 랭킹 모드(불린 21105)에서 기본 스킨이 MY RECORDS 자리에 그리는 IR RANKING 6줄은 대부분 가려진다(M8 이 기대한 "목록 오른쪽에서 곡을 넘기며 같이 보기"와 다름). 선택지: (a) 지금대로, (b) 오버레이 위치 상수를 조정, (c) 랭킹 모드에서는 오버레이를 그리지 않고 스킨의 6줄만. [랭킹 모드 ADR](2026-10-24-adr-ranking-mode.md), 테스트 부채 3.122.

**26. 웹 전 페이지 동적 렌더 (2026-10-24).** 쿠키 방식 다국어의 대가로 루트가 쿠키를 읽어 모든 페이지가 요청마다 렌더된다(`instant = false`, 정적 셸 없음, 데이터 캐시는 유지). 선택지: (a) 지금대로, (b) `app/[locale]` 로 라우트를 옮겨 언어별 정적 셸을 되찾음(`src/app/**` 전체를 옮기는 별도 단위). [웹 다국어 ADR](2026-10-24-adr-web-i18n.md) 4절, 테스트 부채 3.124.

**27. 번역 품질과 용어 표기 (2026-10-24).** 한국어는 사용자 검수 전, 일본어는 원어민 감수 전의 모델 초안이다. 코드 안에서 같은 말이 다르게 쓰인 곳(BEST, DENSITY, LOADING, 일본어 기본값, RELOAD DIFFICULTY TABLES, SORT ORDER, TARGET)을 정본으로 맞출지. [용어집](../reference/2026-10-24-i18n-glossary.md) 5·7절, 테스트 부채 3.113·3.114.

**28. A-단위의 범위와 0013 이전 판의 추정 (2026-10-24).** 지금 동작(메인이 정함): (a) 넓힌 판정·자기 TOTAL 로 깬 코스도 A-단위가 된다(코스 본문에 판정 폭·TOTAL 이 따로 없고 `CUSTOM_JUDGE` → `ASSIST` 플래그 → ASSIST 램프로 오기 때문). 사용자가 "어시스트"를 SCRATCH AUTO 와 램프만으로 생각했을 수 있다. (b) 마이그레이션 0013 배포 전에 저장된 판은 `ranked_without_assist` 를 모르므로 "빌드가 막지 않았다"고 추정한다. 운영 `REQUIRE_BUILD_HASH` 가 켜져 있거나 `client_build` 에 `trusted = false` 행이 있으면 빌드가 막았던 판이 A-단위를 받을 수 있다(둘 다 확인하지 못함). 소급 전에 `dan-recompute-count` 의 `assistedLegacy` 숫자(섞일 수 있는 판 수의 상한)를 사용자에게 보인다. 선택지: (a) 지금대로, (b) 넓힌 판정·TOTAL 판은 제외(램프·SCRATCH AUTO 만), (c) `assistedLegacy` 가 0 이 아니면 추정 판을 적용하지 않음. [A-단위 ADR](2026-10-24-adr-assisted-dan.md) 메인 결정 1·2번, 테스트 부채 3.127.

**29. A-단위 선택·플레이어 오버레이의 남는 차이 (2026-10-24).** (a) `label` 모드로 A-단위를 고른 뒤 같은 단위의 정식을 얻어도 선택은 A-단위로 남는다(서버가 사용자의 선택을 바꾸지 않음). 선택지: 지금대로 / 정식을 얻으면 자동으로 정식으로 바꿈. (b) 플레이어 순위 오버레이는 줄마다 배지를 2개까지만 그려서 한 체계의 정식 + A-단위에 다른 체계 단위가 더해지면 세 번째부터 잘리고 A-단위의 색 구분이 없다. 선택지: 지금대로 / 클라이언트가 `assisted` 를 읽어 색을 바꾸고 한도를 올림(후속 클라이언트 단위). [A-단위 ADR](2026-10-24-adr-assisted-dan.md) 3·5절과 메인 결정 3번, 테스트 부채 3.129.

**30. LAYOUT PICK 의 세부 (2026-10-29).** 지금 동작(메인 추천과 구현 단위가 정함): (a) 선곡 위의 내장 화면, 기본 키 `Y`, 차트 막대에서만 열림. (b) 문자열은 쪽마다 "왼쪽 i 번째에 오는 원래 레인 번호". `1234567`·`7654321` 도 RANDOM + 시드로 기록. (c) DP 는 양쪽 지정, 10키 불가능 쌍(14,400쌍 중 1,800쌍)·24키 거절. (d) AUTOPLAY 면 미리보기만. (e) 시드는 1 부터의 결정적 첫 시드. (f) 시작 알림이 '지정한 배치 3517246의 배치 (RANDOM)' 로 어색. 선택지: 지금대로 / OFF·MIRROR 모양은 OFF·MIRROR 로 기록 / 한쪽만 지정 허용 / 지정 배치 전용 알림 문구. [LAYOUT PICK ADR](2026-10-29-adr-layout-pick.md), 테스트 부채 3.130~3.132.

**31. 배속 판의 표시와 연습 FREQUENCY 의 동작 변화 (2026-10-29).** 지금 동작(메인 추천과 구현 단위가 정함): 설정 값은 PLAY 메뉴 CHART·F1 오버레이에서만 바꾸고 플레이 중 키는 없음, 코스·리플레이는 100% 강제(코스 시작 때 알림), 판정 창은 실시간 길이, BPM·녹색 숫자·KEEP GREEN NUMBER 기준은 실시간(BPM x 배율) 기준, 결과 화면은 보이되 NEW RECORD 없음. 그 계산이 연습 FREQUENCY 판에도 같은 시계로 적용되어 연습의 BPM·녹색 숫자 표시가 바뀌었고, 판정 그래프 커서의 이중 배율과 리듬 타이머가 배율을 모르던 결함을 고쳤다. 선택지: 지금대로 / 연습만 옛 표시(차트 BPM 기준)로 / 코스에서도 배속 허용 / 플레이 중 배속 키. [PLAYBACK RATE ADR](2026-10-29-adr-playback-rate-unrecorded.md), 테스트 부채 3.133~3.135.

**32. 선곡 MASTER 슬라이더가 마스터를 움직임 (2026-10-29, 원본과 다름).** 지금 동작(M11): rate 17·숫자 57 이 `audio.master` 를 움직이고 보인다. beatoraja 에서는 시스템 음량이다. 예전에 이 슬라이더를 내려 효과음을 줄이던 사용자는 슬라이더가 100% 로 보이고 효과음 음량은 SETTINGS 의 SYSTEM VOL 로 바꿔야 한다. 외부 스킨의 같은 id 도 마스터를 보인다. 선택지: 지금대로 / 미리듣기를 시스템 버스로 옮겨 원본 뜻 유지 / 라벨을 SYSTEM 으로 바꾸고 마스터용 슬라이더를 따로 둠. [선곡 음량 ADR](2026-10-29-adr-select-volume-master.md), 테스트 부채 3.139·3.140.

**33. 선곡 정보창 재배치와 overflow 3 (2026-10-29).** 지금 동작(M10과 구현 단위가 정함): 긴 글은 폭의 0.75 까지 줄이고 그 아래는 `…` 로 잘라, 아주 긴 제목의 뒷부분이 보이지 않는다. LEVEL·BPM 을 곡 머리 오른쪽으로 옮기고 CHART DATA 에서 뺐다(2026-10-24 ADR 메인 결정 3 을 되돌림). 한국어·일본어 모습은 실창 확인 전이다. 선택지: 지금대로 / 하한을 다른 값으로 / BPM 을 CHART DATA 로 되돌림. [선곡 정보창 ADR](2026-10-29-adr-select-info-overflow.md), 테스트 부채 3.136~3.138.

**34. 약점 프로필의 통계 값 (2026-11-04).** 지금 동작(메인 추천과 구현 단위가 정함): 곡 군집 강건 t 검정 + BH(q 0.10), 표본 조건 노트 300·곡 5·판 5, 90일·최대 300판 창, 밀도 한계는 기준 EX −0.10 과 BP 8%, 훈련곡 판은 한 군집, SCRATCH AUTO 는 밀도·스크래치 셀에서 제외. 심각도 척도(ms 0.01, 로그 lift 0.1)와 문맥 셀의 의사 개수 0.5 는 휴리스틱이고, 곡이 5~6곡인 가벼운 사용자는 약점 목록이 한동안 비어 있을 수 있다. 선택지: 지금대로 / 한계·q·표본 값을 실제 데이터를 본 뒤 조정 / 다변량 모형(태그·밀도 교락 분리, 후속). [약점 프로필 통계 ADR](2026-11-04-adr-weakness-profile-statistics.md), 테스트 부채 3.145·3.146·3.148.

**35. 분석 v3 재계산의 운영 세부 (2026-11-04).** 지금 동작(메인 추천): 곡 특징과 판 요약 버전을 함께 올리고(`ANALYSIS_VERSION` 2, `PLAY_ANALYSIS_VERSION` 3), 재계산은 `web-db` 의 읽기 `analysis-recompute-count` 와 쓰기 `analysis-recompute`(8분 상한, 배치 100)이며, 쓰기는 사용자 `!` 로 실행하고, 버전을 올린 코드는 재계산 경로와 함께 푸시한다. 재계산이 끝날 때까지 판 기능의 표본 부족 안내가 늘 수 있다. 선택지: 지금대로 / 곡 특징과 판 요약을 나눠 두 번 재계산 / 읽을 때 지연 재계산만. [분석 v3 ADR](2026-11-04-adr-analysis-v3-recompute.md), 테스트 부채 3.149.

**36. 훈련곡 생성·전달의 세부 (2026-11-04).** 지금 동작(메인 추천): 1분(카운트인 1마디 + 노트), BPM 은 4의 배수 100~220, 구간 3~12, 공개 제목은 `R-BMS Training · 만든 날 · 강도` 고정, `PLAYLEVEL` 은 실제 밀도, 같은 digest 면 구성안 캐시 재사용, 20곡 한도는 사용자 행 잠금, 일반 폴더도 라이브러리에 없는 곡을 흐린 줄로 보임(릴리스 노트에 적는다). 선택지: 지금대로 / 제목에 강도 외 정보 / 한도 변경 / 일반 폴더의 흐린 줄을 훈련곡 폴더에만. [훈련곡 생성·전달 ADR](2026-11-04-adr-training-chart-generation-delivery.md), 테스트 부채 3.150·3.151·3.152.

**37. 훈련곡 판 처리의 세부 (2026-11-04).** 지금 동작(메인 추천): 훈련곡 연결 키는 sha256, 지운 뒤에도 `chart_pattern` 은 남김, 프로필에서는 훈련곡 판 전부가 한 군집, RANDOM 계열 판은 구간 추이에서 흐리게 보이되 전후 비교에서는 빼지 않음. 선택지: 지금대로 / 훈련곡 판을 프로필 표본 등급에서 완전히 제외(D4 변경이라 사용자 결정 필요) / RANDOM 판을 전후 비교에서도 제외. [훈련곡 판 ADR](2026-11-04-adr-training-chart-plays.md), 테스트 부채 3.153.

**38. 대시보드의 세부 (2026-11-04).** 지금 동작(메인 추천): 서버 분기, 15패널과 폭 조합, 첫 화면 프리페치 다섯, AI 계열은 뷰포트 진입 뒤, 날짜는 KST(주간 요약 digest 는 UTC), 종합 순위는 공동 순위, 최근 플레이는 판 단위(DJ 등급 라벨은 생략), 영어·일본어는 모델 초안. 선택지: 지금대로 / 최근 플레이에 DJ 등급 라벨(활동 응답에 노트 수 추가) / 곡당 최신 보기 / 리포트 헤드라인 한 줄(저장된 해석을 GET 이 줄 때). [회원 대시보드 ADR](2026-11-04-adr-member-dashboard.md), 테스트 부채 3.147·3.155·3.159.

**39. 출력 지연 보정의 세부 (2026-11-19).** 지금 동작(메인 결정 M1~M5 와 구현 단위가 정함): AUDIO 탭 OUTPUT LATENCY 가 기본 AUTO 이고 macOS 에서만 장치가 보고하는 지연을 읽어 시계에 더한다(AirPods Pro 2 = 7,680 프레임, 160 ms). 스트림을 열 때와 판 시작 전에만 다시 읽고, 판 시작 기준점이 보정값만큼 늦어져 곡 위치가 그 시간 동안 0 에 머문다. 30 ms 이상이면 연 뒤 한 번 알린다. 이 장치용으로 JUDGE OFFSET 을 옮겨 둔 사용자는 이중 보정이 된다. `coreaudio-rs`(macOS 한정, `unsafe` 없음)를 새 의존성 금지의 예외로 직접 의존한다. 키음은 장치 지연만큼 늦게 들리는 채로 남는다. 선택지: 지금대로 / 기본을 OFF 로 두고 알림만 / ms 단위 수동 값 행을 더함 / 의존성 예외를 쓰지 않고 모든 OS 에서 0 ms. [출력 지연 ADR](2026-11-19-adr-output-latency-compensation.md), 테스트 부채 3.163~3.165.

**40. FULLSCREEN 의 세부 (2026-11-19).** 지금 동작(M9 와 구현 단위가 정함): 일반 창으로 열고 첫 동기화에서 독점 모드로 들어가며 BORDERLESS → FULLSCREEN 도 일반 창을 거친다(Windows·X11 에서 깜빡일 수 있음). 모드는 RESOLUTION 에 가장 가까운 것(크기 차이 합, 같으면 큰 면적, 높은 주사율, 깊은 색), 못 얻으면 BORDERLESS 로 폴백하고 알린다. 단축키(Alt+Enter)는 없다. macOS 만 실행해 보았다. 선택지: 지금대로 / 단축키 추가 / 폴백 대신 오류로 거절 / BORDERLESS 를 거쳐 열기(macOS 에서 창이 어긋나므로 비추천). [FULLSCREEN ADR](2026-11-19-adr-exclusive-fullscreen.md), 테스트 부채 3.166·3.167.

**41. 조합키와 ESC 의 규칙 (2026-11-19).** 지금 동작(M10~M12 와 구현 단위가 정함): ESC 는 기본 키가 없고 묶으면 Esc 키 입력이 된다. 조합이 완성된 누름은 그 키의 단일 조작·단축키를 실행하지 않고, 레인은 PLAY 화면에서만 조합 완성 누름도 판정으로 가며 그 밖의 화면에서는 조합의 것이다. 조합의 한 키가 다른 대상의 단일 키이면 거절하지 않고 안내만 한다. 같은 화면의 같은 조합은 거절한다. 옛 빌드는 새 키 설정 파일의 조합 토큰을 읽지 못한다. 선택지: 지금대로 / 단일 키와 겹치는 조합을 거절 / 레인도 모든 화면에서 판정(키 인덱스)으로 통과 / ESC 에 기본 패드 버튼을 줌. [조합과 ESC ADR](2026-11-19-adr-chord-bindings-and-escape.md), 테스트 부채 3.168~3.170.

**42. 목록 막대의 등급 색과 확장 숫자 id (2026-11-19).** 지금 동작(M8 과 구현 단위가 정함): LIGHT ASSIST 램프의 막대·MY RECORDS 줄·랭킹 줄이 등급 색 넷으로 보이고 폴더 분포·스크롤 분포는 11칸 그대로다. 확장 숫자 21087~21102 를 썼다(계획의 21087~21099 를 넘음). 랭킹 줄의 등급은 서버 응답에 기댄다. 선택지: 지금대로 / 폴더 분포도 등급 4칸을 더해 15칸으로 / 랭킹 칸을 7칸으로 줄여 21099 안에 둠. [등급 램프 목록 ADR](2026-11-19-adr-assist-grade-lamps-in-lists.md), 테스트 부채 3.171·3.172.

**43. 램프 반 쪼개기의 조건과 범위 (2026-11-19, 같은 날 개정).** 지금 동작: 어시스트 없는 클리어 램프(EASY 이상)와 등급이 있는 어시스트 클리어가 함께 있으면, 어느 쪽 게이지가 높든 위아래로 쪼개 위에 어시스트 없는 램프, 아래에 어시스트 등급 색을 그린다. 메인의 처음 결정(어시스트 쪽이 더 높을 때만)은 사용자 보고("나눠서 표시안되는느낌")로 넓혔다: 사용자 기록에서 68개 중 3개만 쪼개졌다. 범위는 클라이언트이며 서버·웹·IR·동기화는 바꾸지 않는다. 남은 선택지: 웹 순위까지 같은 표시(서버 마이그레이션 필요) / 좌우로 쪼갬 / EX HARD 이상의 램프는 쪼개지 않음. [램프 반 쪼개기 ADR](2026-11-19-adr-split-clear-lamp.md), 테스트 부채 3.182.

**44. 사용자 오프셋의 단위 변경 (2026-11-19, 원본과 다름, 저장값의 뜻이 바뀜).** 지금 동작(M16·M19 를 메인이 정함): 스킨의 모든 사용자 오프셋(JUDGE POSITION, Judge offset, Judge Detail offset 포함)이 스킨 문서 단위(기본 스킨은 1920x1080)이고 해상도·창 크기·Retina 배율과 무관하다. 전에는 화면 물리 화소 단위였다. 1920x1080 물리 화소로 맞춘 저장값은 그대로이고 다른 크기(1280x720 창, 4K, Retina)에서 맞춘 값은 한 번 다시 맞춰야 한다. 옛 값을 옮기는 코드는 없다. 레퍼런스에서 제작 해상도와 다른 크기로 맞춘 오프셋을 옮기면 결과가 다를 수 있다. 선택지: 지금대로 / 첫 실행에 "오프셋을 다시 맞추라"는 알림 / 옛 화소 단위로 되돌리고 문서만 고침 / 설정 행에 단위 선택. [오프셋 단위 ADR](2026-11-19-adr-user-offsets-in-document-units.md), 테스트 부채 3.173~3.175.

**45. 플레이 화면 표시의 세부 (2026-11-19).** 지금 동작(M6·M7·M17 과 구현 단위가 정함): 출발 폴더는 선곡 경로의 마지막 두 마디이고 코스·리플레이·명령줄 시작은 빈 값, 옵션 줄은 판의 실제 게이지·배치·어시스트(LN MODE 는 그 모드가 차트의 롱노트를 정할 때만), NPS 는 직전 1초의 이동 창이고 DP 는 첫 사이드에만 그리며 `NPS Display` 기본 On 이다. 좁은 머리(14키 넓은 레인)는 출발 폴더가 있으면 아티스트 칸이 크게 줄어든다. 선택지: 지금대로 / NPS 기본 Off / 출발 폴더를 머리가 아닌 필드 아래로 / DP 의 NPS 를 양쪽 사이드에 그림. [플레이 화면 ADR](2026-11-19-adr-play-screen-run-facts.md), 테스트 부채 3.176·3.177.

**46. LAYOUT PICK 미리보기와 capture 의 세부 (2026-11-19).** 지금 동작(M13~M15 와 구현 단위가 정함): 미리보기는 내장 플레이필드를 실시간으로 흘리고(소리 없음, 끝나면 처음부터) 판정 오프셋은 반영하지 않는다. 결과 화면 capture 기본 키는 `P`(계획의 `C` 는 5번째 레인 키라 결과 화면을 떠남)이고, 저장 대상은 RANDOM·R-RANDOM·MIRROR·ROTATE 이며 OFF·노트별 배치·AUTOPLAY·리플레이·코스·연습은 거절한다. 저장 파일은 `captured_layouts.ron`. 목록에 들어가면 입력하던 행이 저장분으로 바뀐다. 내장 결과 화면 안내 줄에는 `P` 가 없다. 선택지: 지금대로 / 키를 `C` 로(결과 화면의 5번째 키 동작을 바꿔야 함) / 미리보기에 소리 포함 / 저장분을 점수 DB 에 둠. [LAYOUT PICK 재생과 capture ADR](2026-11-19-adr-layout-pick-playback-and-capture.md), 테스트 부채 3.178·3.179.

**47. 선곡 화면 개편의 세부 (2026-11-19).** 지금 동작(M18 과 구현 단위가 정함): 머리를 한 띠로(경로를 머리로 올림, SP·FREE PLAY 칩을 없애고 문장으로), 제목을 heading 크기로 줄이고 LEVEL·BPM 을 붙임, 바닥은 한 줄(문장형 안내를 없앰), 정보창 구획 머리를 한 부품으로 통일했다. LN MODE 칩 값이 LN·CN·HCN 약어이고, 검색 강조는 `DIRECTORY` 가 `Search : '` 로 시작하는지로 판단하며 첫 글자를 치기 전에는 조용한 모양이다. 한국어·일본어와 실창은 확인 전이다. 선택지: 지금대로 / LN MODE 전체 이름(칩 폭을 넓힘) / 앱이 입력 중 값을 스킨에 줌 / 개편 전으로. [선곡 화면 개편 ADR](2026-11-19-adr-select-screen-refresh.md), 테스트 부채 3.180·3.181.

**48. 출력 지연 알림과 장치 따라가기 (2026-11-19).** 지금 동작(M21 과 사용자 답 "감지하는 로직을 짜야하나" 에 대한 메인 답): 상시 감지는 없고, 시스템 기본으로 연 스트림은 판을 시작할 때마다 지금의 기본 출력 장치에게 지연을 묻는다. 알림은 (지연을 읽은 장치, 보정 ms)가 마지막으로 알린 것과 다르고 30 ms 이상일 때만 뜬다. 이름으로 고른 장치가 그 순간 시스템 기본이었으면 기본을 따르는 것으로 본다(cpal 이 그렇게 연다). 선택지: 지금대로 / 장치가 바뀌면 판 도중에도 반영 / 알림을 스트림을 열 때마다. [출력 지연 ADR](2026-11-19-adr-output-latency-compensation.md), 테스트 부채 3.183.

**49. 판 기준점을 예약 축으로 (2026-11-19, 지금 R-BMS 대비 바뀜).** 지금 동작(수리 F1): 판이 시작할 때 곡 위치 0 을 가청 위치가 아니라 예약 위치(가청 + 예약 앞섬 + 폴링 간격)에 잡는다. 전에는 차트 첫 약 28 ms 안의 소리(차트 시간 0 의 긴 BGM 포함)가 판마다 0~28.7 ms 늦게 시작했고, 지금은 제자리에 온다. 대가는 판 시작 직후 정지가 약 38 ms(48 kHz·512·60 Hz) 길어지는 것이다. 제때 예약되던 소리와 판정·노트의 관계는 같다(시험으로 고정). 선택지: 지금대로 / 이전 기준점으로 되돌림. [출력 지연 ADR](2026-11-19-adr-output-latency-compensation.md) 후속 절, 테스트 부채 3.184.

**50. 조작 키가 레인에 양보 (2026-11-19, 지금 R-BMS 대비 바뀜).** 지금 동작(수리 F2): 레인 키와 같은 키에 묶인 조작 키는 그 모드에서 듣지 않고 레인이 친다. 전에는 START·SELECT·커버 전환만 레인에 양보하고 나머지 조작은 레인을 이겼다(레인이 죽음). 출하 키는 겹치지 않아 기본 동작은 같고, 손으로 고친 옛 키 설정이나 다른 모드 편집기에서 준 키만 달라진다. 선택지: 지금대로 / 옛 규칙 / 다른 모드의 레인 키를 조작에 주는 것을 편집기가 거절. [조합키·ESC ADR](2026-11-19-adr-chord-bindings-and-escape.md) 후속 절, 테스트 부채 3.187.

**51. 빌린 배치 재시도 기록의 옛 행 (2026-11-19).** 수리 전에 빌린 배치 판을 START 로 재시도해 사용자 배치 옵션 + 빌린 시드로 기록된 행은 고치지 않았다(가려낼 근거가 없음). 선택지: 그대로 둠 / 리플레이를 옵션 후보마다 다시 판정해 맞추는 도구를 만들어 고침. [버그 기록](../bug/2026-11-19-borrowed-layout-retry-recorded-with-own-option.md), 테스트 부채 3.185.

확인받은 것(2026-10-24, 사용자 원문 "18번까지 전부 추천안대로 19번은 그럼 보류 20,21도 추천대로"): 위 13·14·15·16·18 은 지금대로 확정했고 각 ADR 의 상태 문구를 "사용자 확인 2026-10-24" 로 고쳤다. 17 곡 미러는 보류(업로드·서버·버튼을 만들지 않는다). 표 코스 막대 위 PRACTICE 키는 원본처럼 코스를 시작하게 했다(구현 `5014bb6`, HANDOFF 6절 5번 해결). 같은 날 새 기능 다섯의 결정 1~18 은 추천안대로이고(웹 다국어와 next-intl 추가 포함) 결과는 "2026-10-24 세션의 ADR" 일곱과 [다섯 기능 계획](../plan/2026-10-24-five-features-plan.md) 1절에 있다. 그 구현에서 메인이 사용자에게 따로 묻지 않고 정한 것은 위 19~27번이다. 같은 날 별도 요청 "어시스트 단위(A-단위)"의 결정 5개는 사용자가 "전부 추천대로 그리고 workflow도 사용"으로 확인했고([A-단위 ADR](2026-10-24-adr-assisted-dan.md)), 그 구현에서 메인이 정한 것은 위 28·29번이다.

확인받은 것(2026-10-14): SCRATCH AUTO 램프 LIGHT ASSIST 유지, 넓힌 판정 판은 저장·전송하되 최고 기록·순위 제외(추천안 A), `v0.1.0` draft 는 둔다, `v0.1.3` draft 도 두고 다음은 `v0.1.4`. 확인받은 것(2026-10-15): Esc 포기 판의 두 예외 거부([Esc 판은 모두 저장](2026-10-15-adr-escape-keeps-every-run.md)), 키 디바운스 기본 16 ms·컨트롤러 LR2 형·PAD DEBOUNCE 설정·턴테이블 원본 잠금([키보드 시각](2026-10-15-adr-keyboard-input-timing.md)), 코스 램프 원본 규칙([코스 곡별 콤보](2026-10-15-adr-course-stage-combo.md)), BGA 상주 256 MiB([BGA 상주 상한](2026-10-15-adr-bga-resident-texture-cap.md)), THR2-1 구조 유지([wgpu Metal 메인 스레드](2026-10-15-adr-wgpu-metal-main-thread.md)), 사고 49개 유지([사고 기록 유지](2026-10-15-adr-accidental-sync-records-kept.md)). 확인받은 것(2026-10-19): 노트를 하나도 치지 않은 판은 Esc·앱 종료에서 저장·전송하지 않음([Esc 판 ADR](2026-10-15-adr-escape-keeps-every-run.md) 결정 7. 10-15 에 거부한 "판정 없는 판 제외"와 달리 사용자 본인의 지시), 웹의 클리어 기준·SCRATCH AUTO 포함 화면 기본 켬·플레이 기록 페이지([웹 ADR](2026-10-19-adr-web-clear-and-play-history.md)), 기록 목표를 기록 판의 노트별 판정으로 따라가되 못 얻으면 비례([목표 ADR](2026-10-19-adr-record-target-follows-its-run.md)). 확인받은 것(2026-10-22): 운영 DB 마이그레이션 0011 의 적용([어시스트 등급 ADR](2026-10-22-adr-assist-lamp-grade.md) 7절). 다섯 요구를 끝까지 구현하라는 지시는 범위 승인이고 개별 설계 확인이 아니다(위 8~12번).

사용자 실기 확인으로 남은 것(결정이 아님): v0.1.4 의 IR: RANK·SYNC RECORDS NOW·키 입력 체감·JUDGE OFFSET 재조정·PAD DEBOUNCE 확인(게시는 2026-10-15 07:27 UTC 에 끝남), 사고 때 개발 빌드가 다시 쓴 설정이 의도대로인지. 2026-10-22 작업: 옵션 패널과 F1 홀드 키 충돌, 5키·10키 흐림, 색 행 메뉴와 실시간 반영, 내장 글자(Retina·Windows 125/150%·전체 화면), 어시스트 등급 색, 패널 INFORMATION 영어 문구는 실제 창에서 본 적이 없다(헤드리스 캡처와 테스트로만 확인). 오래된 질문(웹 rate limit 지속형 저장소, `user.rank_points` 처리)은 `docs/HANDOFF.md` 와 웹 문서에 있다.

확인받은 것(2026-10-23): 2026-10-22 고도화 결정 다섯(패널 키 배치, 확장 id 대역, 색 행 목록과 9키 이름 공유, 등급 이름·색·ASSIST EASY 게이지 등급 0·웹 순위 키, Inter Bold) 모두 추천안대로. 바뀐 결정 둘: 외부 스킨 위의 패널 키 재배정은 스킨 헤더의 확장 지원 표시가 있을 때만(옛 미확인 8번), `course_best.assist_grade` 는 코스 제출에 게이지 종류를 더해 채움(옛 미확인 11번). v0.1.5 draft 는 그대로 둔다. 같은 날 새 요구 8개(Stella·Satellite 표, 재귀 폴더, 곡 다운로드, 표 매일 갱신, 곡 미러 준비, 코스·단위·코스 게이지)의 결정은 `docs/PROCESS.md` 의 "Stella·코스·단위" 체크리스트에 원문으로 있고, 결정마다 ADR 이 위 "2026-10-23 세션의 ADR" 절에 있다. 사용자가 정한 것과 메인이 정한 세부는 ADR 마다 갈라 적었고, 사용자가 확인하지 않은 것은 미확인 목록 13~17번이었고 13~16·18 은 2026-10-24 에 확정됐다(17 은 보류).
