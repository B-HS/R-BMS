# 선곡 목록의 COMMAND 라벨이 이름에 붙어 보임 (2026-12-25)

상태: 고침(브랜치 `fix/overlapping-labels`). 1.0.4(`4e4631f`) 점검에서 발견.

## 증상

기본 스킨의 선곡 목록에서 `COMMAND` 와 `STELLA (0)` 이 한 단어처럼 붙어 보인다. `FOLDER`, `TABLE` 막대는 떨어져 보인다.

## 원인

라벨은 막대 그림(`image/select.png`)에 x 72 부터 구워져 있고 이름은 `lua/select/list.lua` 의 `TITLE.plain_x` 에서 시작한다. 가장 긴 `COMMAND` 는 x 173 에서 끝나는데 이름이 176 에서 시작해 간격이 3 이었다(1920x1080 기준). 다음으로 긴 `MISSING` 은 147 에서 끝난다.

## 해결

`TITLE.plain_x` 를 176 에서 192 로 옮겼다. 이름과 그 아래 램프 분포 띠가 함께 옮겨진다. 폴더, 난이도표, 코스, 검색 막대에 모두 적용되고 곡 막대(`title_x` 144)는 그대로다. 그림은 다시 만들지 않았다.

시험: `the_titles_of_the_default_browser_start_clear_of_the_words_on_its_bars`. 막대마다 그림에서 라벨의 끝을 읽어 이름과 16 이상 떨어져 있는지 본다. 고치기 전 코드에서 실패하는 것을 확인했다.
