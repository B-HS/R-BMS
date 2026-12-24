# ADR: PLAY 메뉴와 SKIN 메뉴의 행 나누기

> 최종 갱신 2026-12-24
> 상태: 유효 · 결정일 2026-12-24 · 결정자 사용자(요청, 배치 시안 승인), Claude(나누는 기준, `play` 키)

## 배경

- 사용자 요청(2026-12-24 원문): "setting 페이지쪽 (tab으로 들어가는곳) 의 play setting, skin setting에서 skin에있을게 play에, play에 있어야할게 skin에 있는경우도 있떤데 그것도 잘 해결하고".
- 그때까지 플레이 스킨의 옵션은 전부 두 메뉴에 함께 나왔다. PLAY 메뉴 LANE 묶음의 끝에 Lane Width 부터 색 행, 부위별 불투명도, 엔진 오프셋까지 60행 가까이 이어졌고, 판정 표시 방식처럼 치면서 고치는 값은 SKIN 메뉴의 색 행 사이에 있었다.

## 결정

1. **치는 방법과 치면서 읽는 정보는 PLAY, 생김새는 SKIN.** 한 행은 한 메뉴에만 나온다.

   | 메뉴·묶음 | 행 |
   | --- | --- |
   | PLAY > LANE | (기존 행들) + LANE WIDTH, FIELD SIDE, SCRATCH SIDE |
   | PLAY > JUDGE | JUDGE OFFSET, AUTO ADJUST, FAST-SLOW DISPLAY, JUDGE DETAIL, JUDGE DISPLAY, JUDGE POSITION Y, INDICATOR POSITION Y, INDICATOR OPACITY |
   | PLAY > INFO(새 묶음) | SCORE DIFFERENCE, NPS DISPLAY, SCORE GRAPH |
   | SKIN | THEME, ACCENT, NOTE COLORS, BOMB COLOR, 색 행, 부위별 불투명도, 엔진 오프셋, 파일 행 |

2. **어느 메뉴인지는 스킨 문서가 말한다.** 옵션과 오프셋 항목의 새 키 `play`(`lane` / `judge` / `info`)가 있으면 PLAY 의 그 묶음, 없으면 SKIN 이다. 앱에 기본 스킨의 옵션 이름을 적어 두지 않는다. 다른 스킨 팩의 옵션은 이 키가 없으므로 전부 SKIN 에 남는다.
3. **저장 위치는 그대로다**(그 문서의 `skin.custom`). 저장한 값은 옮길 것이 없고 뜻도 같다.
4. PLAY 메뉴 LANE 묶음의 접이 두 개(COLOR, OPACITY)는 그 안의 행이 SKIN 으로 갔으므로 없앴다. SCRATCH AUTO COLOR 의 색 채널 접이는 PLAY 의 값이라 남는다.

## 기각한 것

- 두 메뉴에 계속 함께 두고 순서만 바꾸기: 같은 값이 두 곳에 보여 어느 쪽이 진짜인지 묻게 된다. 사용자가 지적한 것이 이 상태다.
- 앱 안에 옵션 이름 목록 두기: 기본 스킨이 옵션을 더할 때마다 앱도 고쳐야 하고, 이름이 같은 다른 팩의 옵션을 잘못 옮긴다.
