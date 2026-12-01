# ADR: 게임 자산 개인 스킨은 저장소 밖에 둔다

2026-12-01 · 사용자 요청: LDJ(IIDX 33) 덤프 asset으로 R-BMS 스킨 제작, "나만 쓸거야 인터넷에 안올릴거고"

## 결정

1. beatmania IIDX LDJ에서 추출한 이미지·폰트·SE를 포함하는 스킨 팩은 R-BMS 저장소에 커밋하지 않는다. R-BMS 원격(`B-HS/R-BMS`)은 **PUBLIC**이고 릴리스를 게시하는 저장소라, 커밋 시점 재배포가 된다. 이력 재작성은 금지 정책에 따라 되돌리기 어렵다.
2. 개인 스킨 팩은 런타임 스킨 루트 `~/.config/rbms/skin/<팩명>/`에 둔다. 선행 사례 `rbms-infinitas`와 같은 규칙(README에 출처·비재배포 명시).
3. 저장소에는 자산 없이 재현 가능한 것만 남긴다: 포맷 참고([../reference/2026-12-01-iidx-ifs-format.md](../reference/2026-12-01-iidx-ifs-format.md)), PROCESS 기록, 추출·검증 절차.

## 근거

- `gh repo view` visibility=PUBLIC (2026-12-01 확인)
- 선행 팩 README가 "deliberately kept outside the R-BMS repository and is not committed" 명시
- 사용자 의사표시: 비공개 개인 사용 한정

## 기각한 대안

- 저장소 커밋 + 자산 폴더 gitignore: 코드만 커밋해도 실수 유출 여지가 있고, 스킨 코드 자체는 rbms-default 파생이라 저장소 가치가 낮다.
- 별도 비공개 저장소: 현재로선 불필요. 필요해지면 이 결정을 갱신한다.
